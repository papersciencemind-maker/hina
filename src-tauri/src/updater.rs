//! Updates from GitHub Releases: a check soon after launch and once a day, a bubble when a new
//! version is out, and download + install + restart when the user says so (Settings → General).
//!
//! The releases are pre-releases (betas), which GitHub's "latest release" link skips, so the
//! manifest (`latest.json`, made by the release workflow) is looked up in the release list.

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const REPO: &str = "papersciencemind-maker/hina";
/// First check after launch, then every day while Hina runs.
const FIRST_CHECK: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const RETRY: Duration = Duration::from_secs(15 * 60);

/// The update found by the last check, ready to install.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

#[derive(Deserialize)]
struct Release {
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// `latest.json` of the newest published release (betas included); `None` when no release has one.
async fn manifest_url() -> Result<Option<url::Url>, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Hina/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let releases: Vec<Release> = client
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=10"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    // Newest first; drafts aren't public. A release without a manifest (built before the
    // updater existed) has nothing to offer.
    releases
        .iter()
        .filter(|r| !r.draft)
        .find_map(|r| r.assets.iter().find(|a| a.name == "latest.json"))
        .map(|a| a.browser_download_url.parse().map_err(|e: url::ParseError| e.to_string()))
        .transpose()
}

/// Look for a newer version. `Ok(None)` = up to date.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let Some(endpoint) = manifest_url().await? else { return Ok(None) };
    let update = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
        date: u.date.map(|d| d.to_string()),
    });
    *app.state::<Pending>().0.lock().unwrap() = update;
    Ok(info)
}

/// Download and install the update found by the last check, then restart Hina.
/// On Linux (.deb) the system asks for the admin password to install.
pub async fn install(app: AppHandle) -> Result<(), String> {
    let update = app.state::<Pending>().0.lock().unwrap().take();
    let update = match update {
        Some(u) => u,
        None => match check(&app).await? {
            Some(_) => app.state::<Pending>().0.lock().unwrap().take().ok_or("no update")?,
            None => return Err("Hina is up to date".into()),
        },
    };
    let mut downloaded = 0u64;
    let h = app.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = h.emit("update://progress", Progress { downloaded, total });
            },
            || {},
        )
        .await;
    if let Err(e) = result {
        // Keep it so "Update" can be tried again (e.g. after cancelling the password prompt).
        *app.state::<Pending>().0.lock().unwrap() = Some(update);
        return Err(e.to_string());
    }
    // Save anything pending before the new version starts.
    app.state::<AppState>().flush_settings();
    app.restart();
}

/// Background checks: tell the pet window about a new version, once per version.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            let st = app.state::<AppState>();
            let mut wait = EVERY;
            if st.settings().auto_update {
                match check(&app).await {
                    Ok(Some(info)) if st.settings().update_notified.as_deref() != Some(&info.version) => {
                        // No bubble while hiding or chatting: ask again a little later.
                        if st.peeking.load(Ordering::SeqCst) || st.chat_open.load(Ordering::SeqCst) {
                            wait = RETRY;
                        } else {
                            let v = info.version.clone();
                            let _ = st.update_settings(&app, |s| {
                                s.update_notified = Some(v);
                                Ok(())
                            });
                            let _ = app.emit("pet://update", info);
                        }
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("[update] check failed: {e}"),
                }
            }
            tokio::time::sleep(wait).await;
        }
    });
}

/// After an update: the version Hina was updated from, if this is the first run of a new one.
pub fn just_updated(app: &AppHandle) -> Option<String> {
    let st = app.state::<AppState>();
    let current = app.package_info().version.to_string();
    let last = st.settings().last_version;
    if last.as_deref() == Some(current.as_str()) {
        return None;
    }
    let _ = st.update_settings(app, |s| {
        s.last_version = Some(current.clone());
        Ok(())
    });
    // No last version = first install (or a version from before this was saved): nothing to say.
    last
}
