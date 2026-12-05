use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const WEBSOCKET_VERSION: &str = "5.5.0";
pub const RPC_VERSION: u64 = 1;

// [AUR-01]
pub mod intent {
    pub const GENERAL: u32 = 1 << 0;
    pub const CONFIG: u32 = 1 << 1;
    pub const SCENES: u32 = 1 << 2;
    pub const INPUTS: u32 = 1 << 3;
    pub const TRANSITIONS: u32 = 1 << 4;
    pub const FILTERS: u32 = 1 << 5;
    pub const OUTPUTS: u32 = 1 << 6;
    pub const SCENE_ITEMS: u32 = 1 << 7;
    pub const MEDIA_INPUTS: u32 = 1 << 8;
    pub const VENDORS: u32 = 1 << 9;
    pub const UI: u32 = 1 << 10;
    pub const ALL: u32 = (1 << 11) - 1;
}

// [AUR-02]
pub mod close {
    pub const MESSAGE_DECODE_ERROR: u16 = 4002;
    pub const MISSING_DATA_FIELD: u16 = 4003;
    pub const UNKNOWN_OP_CODE: u16 = 4004;
    pub const NOT_IDENTIFIED: u16 = 4007;
    pub const ALREADY_IDENTIFIED: u16 = 4008;
    pub const AUTHENTICATION_FAILED: u16 = 4009;
    pub const UNSUPPORTED_RPC_VERSION: u16 = 4010;
    pub const SESSION_INVALIDATED: u16 = 4011;
}

// [AUR-03]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Success = 100,
    UnknownRequestType = 204,
    NotReady = 207,
    MissingRequestField = 300,
    InvalidRequestField = 400,
    OutputRunning = 500,
    OutputNotRunning = 501,
    OutputPaused = 502,
    OutputNotPaused = 503,
    ResourceNotFound = 600,
    InvalidResourceState = 604,
    RequestProcessingFailed = 702,
}

pub type Reply = Result<Value, (Status, String)>;

// [AUR-04]
pub fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

// [AUR-05]
pub fn auth_response(password: &str, salt: &str, challenge: &str) -> String {
    let secret = base64(&Sha256::digest(format!("{password}{salt}").as_bytes()));
    base64(&Sha256::digest(format!("{secret}{challenge}").as_bytes()))
}

pub(crate) fn random_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(base64(&bytes))
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// [AUR-06]
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Identify {
        rpc_version: u64,
        authentication: Option<String>,
        subscriptions: u32,
    },
    Reidentify {
        subscriptions: Option<u32>,
    },
    Request {
        id: String,
        kind: String,
        data: Value,
    },
    Batch {
        id: String,
        halt_on_failure: bool,
        requests: Vec<(String, Value)>,
    },
}

pub fn parse(text: &str) -> Result<Incoming, u16> {
    let msg: Value = serde_json::from_str(text).map_err(|_| close::MESSAGE_DECODE_ERROR)?;
    let op = msg["op"].as_u64().ok_or(close::MESSAGE_DECODE_ERROR)?;
    let d = msg
        .get("d")
        .filter(|d| d.is_object())
        .ok_or(close::MISSING_DATA_FIELD)?;
    let subs = |d: &Value| {
        d.get("eventSubscriptions")
            .and_then(Value::as_u64)
            .map(|v| (v as u32) & intent::ALL)
    };
    match op {
        1 => Ok(Incoming::Identify {
            rpc_version: d["rpcVersion"].as_u64().ok_or(close::MISSING_DATA_FIELD)?,
            authentication: d["authentication"].as_str().map(str::to_owned),
            subscriptions: subs(d).unwrap_or(intent::ALL),
        }),
        3 => Ok(Incoming::Reidentify {
            subscriptions: subs(d),
        }),
        6 => Ok(Incoming::Request {
            id: d["requestId"]
                .as_str()
                .ok_or(close::MISSING_DATA_FIELD)?
                .to_owned(),
            kind: d["requestType"]
                .as_str()
                .ok_or(close::MISSING_DATA_FIELD)?
                .to_owned(),
            data: d.get("requestData").cloned().unwrap_or(Value::Null),
        }),
        8 => Ok(Incoming::Batch {
            id: d["requestId"]
                .as_str()
                .ok_or(close::MISSING_DATA_FIELD)?
                .to_owned(),
            halt_on_failure: d["haltOnFailure"].as_bool().unwrap_or(false),
            requests: d["requests"]
                .as_array()
                .ok_or(close::MISSING_DATA_FIELD)?
                .iter()
                .take(64)
                .map(|r| {
                    (
                        r["requestType"].as_str().unwrap_or_default().to_owned(),
                        r.get("requestData").cloned().unwrap_or(Value::Null),
                    )
                })
                .collect(),
        }),
        _ => Err(close::UNKNOWN_OP_CODE),
    }
}

// [AUR-07]
pub(crate) fn hello(auth: Option<(&str, &str)>) -> Value {
    let mut d = json!({
        "obsWebSocketVersion": WEBSOCKET_VERSION,
        "rpcVersion": RPC_VERSION,
    });
    if let Some((challenge, salt)) = auth {
        d["authentication"] = json!({"challenge": challenge, "salt": salt});
    }
    json!({"op": 0, "d": d})
}

pub(crate) fn identified() -> Value {
    json!({"op": 2, "d": {"negotiatedRpcVersion": RPC_VERSION}})
}

pub fn response(kind: &str, id: &str, result: &Reply) -> Value {
    let mut d = json!({"requestType": kind, "requestId": id});
    d["requestStatus"] = status_json(result);
    if let Ok(data) = result
        && !data.is_null()
    {
        d["responseData"] = data.clone();
    }
    json!({"op": 7, "d": d})
}

fn status_json(result: &Reply) -> Value {
    match result {
        Ok(_) => json!({"result": true, "code": Status::Success as u16}),
        Err((code, comment)) => {
            json!({"result": false, "code": *code as u16, "comment": comment})
        }
    }
}

pub(crate) fn batch_response(id: &str, results: &[(String, Reply)]) -> Value {
    let results: Vec<Value> = results
        .iter()
        .map(|(kind, r)| {
            let mut v = json!({"requestType": kind, "requestStatus": status_json(r)});
            if let Ok(data) = r
                && !data.is_null()
            {
                v["responseData"] = data.clone();
            }
            v
        })
        .collect();
    json!({"op": 9, "d": {"requestId": id, "results": results}})
}

pub fn event(kind: &str, intent: u32, data: Value) -> Value {
    let mut d = json!({"eventType": kind, "eventIntent": intent});
    if !data.is_null() {
        d["eventData"] = data;
    }
    json!({"op": 5, "d": d})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentification_obs_v5() {
        let expected = {
            let secret = base64(&Sha256::digest(b"motdepassesel"));
            base64(&Sha256::digest(format!("{secret}defi").as_bytes()))
        };
        assert_eq!(auth_response("motdepasse", "sel", "defi"), expected);
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("abc", "abcd"));
        assert_eq!(random_token().unwrap().len(), 44);
    }

    #[test]
    fn lecture_des_messages() {
        assert_eq!(
            parse(r#"{"op":1,"d":{"rpcVersion":1,"authentication":"x","eventSubscriptions":4}}"#),
            Ok(Incoming::Identify {
                rpc_version: 1,
                authentication: Some("x".into()),
                subscriptions: intent::SCENES,
            })
        );
        assert_eq!(
            parse(r#"{"op":1,"d":{"rpcVersion":1}}"#),
            Ok(Incoming::Identify {
                rpc_version: 1,
                authentication: None,
                subscriptions: intent::ALL,
            })
        );
        let req = parse(r#"{"op":6,"d":{"requestType":"GetVersion","requestId":"a"}}"#);
        assert!(matches!(req, Ok(Incoming::Request { ref kind, .. }) if kind == "GetVersion"));
        assert_eq!(parse("pas du json"), Err(close::MESSAGE_DECODE_ERROR));
        assert_eq!(parse(r#"{"op":42,"d":{}}"#), Err(close::UNKNOWN_OP_CODE));
        assert_eq!(parse(r#"{"op":6}"#), Err(close::MISSING_DATA_FIELD));
        assert_eq!(
            parse(r#"{"op":6,"d":{"requestId":"a"}}"#),
            Err(close::MISSING_DATA_FIELD)
        );
    }

    #[test]
    fn reponses_et_evenements() {
        let ok = response("GetVersion", "1", &Ok(json!({"a": 1})));
        assert_eq!(ok["op"], 7);
        assert_eq!(ok["d"]["requestStatus"]["code"], 100);
        assert_eq!(ok["d"]["responseData"]["a"], 1);
        let ko = response(
            "X",
            "2",
            &Err((Status::UnknownRequestType, "inconnu".into())),
        );
        assert_eq!(ko["d"]["requestStatus"]["result"], false);
        assert_eq!(ko["d"]["requestStatus"]["code"], 204);
        assert!(ko["d"].get("responseData").is_none());
        let ev = event("SceneListChanged", intent::SCENES, json!({"scenes": []}));
        assert_eq!(ev["op"], 5);
        assert_eq!(ev["d"]["eventIntent"], 4);
        let h = hello(Some(("c", "s")));
        assert_eq!(h["d"]["authentication"]["salt"], "s");
        assert!(hello(None)["d"].get("authentication").is_none());
    }
}
