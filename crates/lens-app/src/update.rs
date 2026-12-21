use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

// [APP-243]
pub const REPO: &str = "D-Goth/Black-Lab-LENS";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const PROGRESS: &str = "lens://update-progress";

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    name: Option<String>,
    html_url: String,
    body: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: Option<String>,
    pub newer: bool,
    pub name: String,
    pub url: String,
    pub notes: String,
    pub published: Option<String>,
    pub installable: bool,
}

impl UpdateInfo {
    fn none() -> Self {
        Self {
            current: CURRENT.into(),
            latest: None,
            newer: false,
            name: String::new(),
            url: releases_page(),
            notes: String::new(),
            published: None,
            installable: false,
        }
    }
}

pub fn releases_page() -> String {
    format!("https://github.com/{REPO}/releases")
}

// [APP-244]
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| semver::Version::parse(v.trim().trim_start_matches(['v', 'V'])).ok();
    match (parse(candidate), parse(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

fn evaluate(release: Release) -> UpdateInfo {
    if release.draft || release.prerelease {
        return UpdateInfo::none();
    }
    let latest = release.tag_name.trim_start_matches(['v', 'V']).to_owned();
    let newer = is_newer(&latest, CURRENT);
    UpdateInfo {
        current: CURRENT.into(),
        newer,
        installable: newer && installer().is_some(),
        name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| release.tag_name.clone()),
        latest: Some(latest),
        url: release.html_url,
        notes: release
            .body
            .unwrap_or_default()
            .chars()
            .take(20_000)
            .collect(),
        published: release.published_at,
    }
}

// [APP-245]
pub fn installer() -> Option<&'static str> {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    match bundle_type()? {
        BundleType::Nsis => Some("nsis"),
        BundleType::Msi => Some("msi"),
        BundleType::AppImage => Some("appimage"),
        BundleType::Deb => Some("deb"),
        BundleType::Rpm => Some("rpm"),
        _ => None,
    }
}

// [APP-246]
pub async fn check() -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("Black-Lab-LENS/{CURRENT}"))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub injoignable : {e}"))?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Ok(UpdateInfo::none()),
        403 | 429 => return Err("GitHub limite les requêtes : réessayez dans une heure.".into()),
        s => return Err(format!("réponse inattendue de GitHub (HTTP {s})")),
    }
    let release: Release = resp
        .json()
        .await
        .map_err(|e| format!("réponse GitHub illisible : {e}"))?;
    Ok(evaluate(release))
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    version: &'static str,
    repository: String,
    releases: String,
    platform: &'static str,
    installer: Option<&'static str>,
    check_on_start: bool,
    skipped: Option<String>,
}

fn settings(app: &AppHandle) -> lens_core::UpdatesConfig {
    app.try_state::<Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|s| s.updates_config()))
        .unwrap_or_default()
}

// [APP-247]
#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    let u = settings(&app);
    AppInfo {
        version: CURRENT,
        repository: format!("https://github.com/{REPO}"),
        releases: releases_page(),
        platform: std::env::consts::OS,
        installer: installer(),
        check_on_start: u.check_on_start,
        skipped: u.skipped,
    }
}

#[tauri::command]
pub async fn check_update(app: AppHandle, automatic: bool) -> Result<Option<UpdateInfo>, String> {
    let skipped = settings(&app).skipped;
    match check().await {
        Ok(info) => {
            let hidden = automatic && (!info.newer || info.latest == skipped);
            Ok((!hidden).then_some(info))
        }
        Err(_) if automatic => Ok(None),
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub fn save_updates(
    app: AppHandle,
    check_on_start: Option<bool>,
    skip: Option<String>,
) -> Result<AppInfo, String> {
    {
        let state = app.state::<Mutex<AppState>>();
        let mut s = state
            .lock()
            .map_err(|_| "état interne indisponible".to_owned())?;
        let mut u = s.updates_config();
        if let Some(v) = check_on_start {
            u.check_on_start = v;
        }
        if let Some(v) = skip {
            u.skipped = (!v.is_empty()).then_some(v);
        }
        s.set_updates_config(u)?;
    }
    Ok(app_info(app))
}

// [APP-248]
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    if installer().is_none() {
        return Err("Cette copie de LENS a été compilée depuis les sources : mettez-la à jour avec git pull puis cargo build.".into());
    }
    let busy = |app: &AppHandle| -> Result<(), String> {
        let (stream, record, replay) = crate::output::live_state(app);
        if stream || record || replay {
            return Err("Mise à jour refusée pendant un stream, un enregistrement ou un replay : réessayez hors antenne.".into());
        }
        Ok(())
    };
    busy(&app)?;
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| format!("Vérification impossible : {e}"))?
        .ok_or("LENS est déjà à jour.")?;
    let mut done = 0usize;
    let mut shown = 0usize;
    let progress = app.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                done += chunk;
                if done - shown >= 256 * 1024 || total.is_some_and(|t| done as u64 >= t) {
                    shown = done;
                    let _ = progress.emit(PROGRESS, (done as u64, total));
                }
            },
            || {},
        )
        .await
        .map_err(|e| format!("Téléchargement interrompu : {e}"))?;
    busy(&app)?;
    update
        .install(bytes)
        .map_err(|e| format!("Installation impossible : {e}"))?;
    app.restart()
}

// [APP-249]
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    let allowed = format!("https://github.com/{REPO}");
    if url != allowed && !url.starts_with(&format!("{allowed}/")) {
        return Err("Lien non autorisé.".into());
    }
    open::that_detached(&url).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparaison_des_versions() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.1.0", "0.1.0-rc.1"));
        assert!(!is_newer("0.1.0-rc.2", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
    }

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            name: None,
            html_url: "https://github.com/D-Goth/Black-Lab-LENS/releases/tag/x".into(),
            body: Some("notes".into()),
            published_at: None,
            draft: false,
            prerelease: false,
        }
    }

    #[test]
    fn lecture_des_versions_publiees() {
        let info = evaluate(release("v99.0.0"));
        assert!(info.newer);
        assert_eq!(info.latest.as_deref(), Some("99.0.0"));
        assert!(!evaluate(release("v0.0.1")).newer);
        let mut pre = release("v99.0.0");
        pre.prerelease = true;
        assert!(!evaluate(pre).newer);
        assert!(open_link("https://exemple.com".into()).is_err());
        assert!(open_link("https://github.com/D-Goth/Black-Lab-LENSX".into()).is_err());
    }
}
