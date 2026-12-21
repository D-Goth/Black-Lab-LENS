use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use lens_platforms::PlatformEvent;
use lens_render::{ChatLine, OverlayData, parse_hex_color};

const MAX_CHAT: usize = 30;
const MAX_ACTIVITY: usize = 10;
const DAYS: [&str; 7] = ["jeu.", "ven.", "sam.", "dim.", "lun.", "mar.", "mer."];
const MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];

// [APP-156]
#[derive(Default)]
struct OverlayState {
    live: bool,
    viewers: Option<u64>,
    followers: Option<u64>,
    activity: VecDeque<String>,
    chat: VecDeque<ChatLine>,
    version: u64,
    offset_min: i32,
    started_at: Option<i64>,
}

static STATE: Mutex<Option<OverlayState>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut OverlayState) -> T) -> Option<T> {
    let mut guard = STATE.lock().ok()?;
    Some(f(guard.get_or_insert_with(OverlayState::default)))
}

fn push<T>(list: &mut VecDeque<T>, item: T, max: usize) {
    list.push_front(item);
    list.truncate(max);
}

// [APP-157]
pub fn record(event: &PlatformEvent) {
    with(|s| {
        match event {
            PlatformEvent::Chat {
                user, text, color, ..
            } => {
                let rgb = color
                    .as_deref()
                    .and_then(parse_hex_color)
                    .unwrap_or([180, 190, 255]);
                let line = chat_line(s, user.as_str(), rgb, text.as_str());
                push(&mut s.chat, line, MAX_CHAT);
            }
            PlatformEvent::Follow { user, .. } => push(
                &mut s.activity,
                format!("Nouveau follower : {}", user.as_str()),
                MAX_ACTIVITY,
            ),
            PlatformEvent::Subscribe { user, .. } => push(
                &mut s.activity,
                format!("Abonnement : {}", user.as_str()),
                MAX_ACTIVITY,
            ),
            PlatformEvent::Raid { from, viewers, .. } => push(
                &mut s.activity,
                format!("Raid de {} ({viewers})", from.as_str()),
                MAX_ACTIVITY,
            ),
            PlatformEvent::Resub { user, months, .. } => push(
                &mut s.activity,
                format!("Réabonnement : {} ({months} mois)", user.as_str()),
                MAX_ACTIVITY,
            ),
            PlatformEvent::GiftSubs { user, count, .. } => push(
                &mut s.activity,
                format!("{} offre {count} abonnement{}", who(user), plural(*count)),
                MAX_ACTIVITY,
            ),
            PlatformEvent::Cheer { user, bits, .. } => push(
                &mut s.activity,
                format!("{} : {bits} bit{}", who(user), plural(*bits)),
                MAX_ACTIVITY,
            ),
            PlatformEvent::Live { live, .. } => {
                s.live = *live;
                if !*live {
                    s.started_at = None;
                }
            }
            PlatformEvent::Stats {
                live,
                viewers,
                followers,
                started_at,
                ..
            } => {
                s.live = *live;
                s.viewers = *viewers;
                s.followers = *followers;
                s.started_at = started_at.as_deref().and_then(parse_rfc3339);
            }
            PlatformEvent::Status { .. } => return,
        }
        s.version += 1;
    });
}

fn who(user: &Option<lens_core::ExternalText>) -> &str {
    user.as_ref().map_or("Anonyme", |u| u.as_str())
}

fn plural(n: u64) -> &'static str {
    if n > 1 { "s" } else { "" }
}

// [APP-286]
fn parse_rfc3339(raw: &str) -> Option<i64> {
    let b = raw.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || !raw.ends_with('Z') {
        return None;
    }
    let num = |a: usize, z: usize| raw.get(a..z)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn chat_line(s: &OverlayState, user: &str, color: [u8; 3], text: &str) -> ChatLine {
    let at_ms = now_ms();
    let (_, clock) = local_clock((at_ms / 1000) as i64, s.offset_min);
    ChatLine {
        user: user.to_owned(),
        color,
        text: text.to_owned(),
        at_ms,
        clock,
    }
}

// [APP-283]
#[tauri::command]
pub fn overlay_simulate(kind: String) -> Result<(), String> {
    with(|s| {
        match kind.as_str() {
            "chat" => {
                let line = chat_line(
                    s,
                    "LENS",
                    [255, 22, 84],
                    "Message de test : voici à quoi ressemble votre chat.",
                );
                push(&mut s.chat, line, MAX_CHAT);
            }
            "event" => push(
                &mut s.activity,
                "Nouveau follower : LENS".to_owned(),
                MAX_ACTIVITY,
            ),
            _ => return Err("simulation inconnue".to_owned()),
        }
        s.version += 1;
        Ok(())
    })
    .unwrap_or_else(|| Err("overlay indisponible".to_owned()))
}

// [APP-158]
#[tauri::command]
pub fn set_utc_offset(minutes: i32) -> Result<(), String> {
    if !(-840..=840).contains(&minutes) {
        return Err("décalage horaire invalide".to_owned());
    }
    with(|s| s.offset_min = minutes);
    Ok(())
}

// [APP-159]
pub fn local_clock(unix_s: i64, offset_min: i32) -> (String, String) {
    let t = unix_s + i64::from(offset_min) * 60;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let weekday = DAYS[days.rem_euclid(7) as usize];
    let date = format!("{weekday} {day} {}", MONTHS[(month - 1) as usize]);
    let time = format!("{:02}:{:02}", secs / 3600, (secs / 60) % 60);
    (date, time)
}

// [APP-160]
pub fn snapshot(uptime_s: Option<u64>) -> (u64, OverlayData) {
    let now_ms = now_ms();
    with(|s| {
        let (date, time) = local_clock((now_ms / 1000) as i64, s.offset_min);
        (
            s.version,
            OverlayData {
                live: s.live || uptime_s.is_some(),
                uptime_s: uptime_s.or_else(|| {
                    s.started_at
                        .filter(|_| s.live)
                        .map(|t| ((now_ms / 1000) as i64 - t).max(0) as u64)
                }),
                viewers: s.viewers,
                followers: s.followers,
                activity: s.activity.iter().cloned().collect(),
                chat: s.chat.iter().cloned().collect(),
                date,
                time,
                now_ms,
            },
        )
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horloge_locale_en_francais() {
        let (date, time) = local_clock(1_795_927_500, 60);
        assert_eq!(date, "dim. 29 nov.");
        assert_eq!(time, "05:45");
        let (date, _) = local_clock(0, 0);
        assert_eq!(date, "jeu. 1 janv.");
    }

    #[test]
    fn debut_du_live_twitch() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_rfc3339("2026-11-29T04:45:00Z"), Some(1_795_927_500));
        assert_eq!(parse_rfc3339("2024-02-29T12:00:00Z"), Some(1_709_208_000));
        assert_eq!(parse_rfc3339("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_rfc3339("pas une date"), None);
        assert_eq!(parse_rfc3339("2026-11-29T04:45:00+01:00"), None);
    }

    #[test]
    fn decalage_borne() {
        assert!(set_utc_offset(900).is_err());
        assert!(set_utc_offset(60).is_ok());
    }
}
