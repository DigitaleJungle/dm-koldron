//! Addon updates (Settings → Addons): an addon's manifest may name its GitHub repository (`github`). When that
//! repository's latest release (drafts and pre-releases don't count) is tagged with a newer version than the installed
//! one and has a .zip, it's offered with its release notes; the zip is staged like a picked one (`commands/addons.rs`), the
//! review installs it, and a restart loads it. A version the user skipped isn't offered again (a newer one is).

use crate::addons::{github_repo, load_dir, version_of, Manifest};
use crate::commands::addons::{edit_list, read_list, stage_zip, staging_dir, StagedAddon};
use crate::commands::rules_update::get;
use crate::storage::{blocking, data_dir, StorageError};
use serde::{Deserialize, Serialize};
use std::fs;
use tauri::AppHandle;

/// A release's JSON is a few KB; the zip is limited like a picked one is unzipped.
const MAX_RELEASE: u64 = 1024 * 1024;
const MAX_ZIP: u64 = 200 * 1024 * 1024;
/// The updates the user skipped (Skip version): "<id>@<version>", in the data folder.
const SKIPPED_FILE: &str = "skipped-addon-updates.json";

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// A newer version an addon's repository offers.
#[derive(Debug, Serialize, PartialEq)]
pub struct AddonUpdate {
    pub id: String,
    pub version: String,
    /// The release's notes as GitHub has them (Markdown), "" when there are none.
    pub notes: String,
}

/// The release's version and the address of its .zip, when it's an update for an addon at `installed`.
fn offered(release: &Release, installed: &str) -> Option<(String, String)> {
    let new = version_of(&release.tag_name)?;
    let zip = release.assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".zip") && a.browser_download_url.starts_with("https://"))?;
    (new > version_of(installed)?).then(|| (new.map(|n| n.to_string()).join("."), zip.browser_download_url.clone()))
}

/// The update `manifest`'s repository offers now: its version, the .zip's address and the release notes.
fn update_of(manifest: &Manifest) -> Result<Option<(String, String, String)>, StorageError> {
    let Some(repo) = manifest.github.as_deref().and_then(github_repo) else { return Ok(None) };
    let release: Release = serde_json::from_slice(&get(&format!("https://api.github.com/repos/{repo}/releases/latest"), MAX_RELEASE)?)
        .map_err(|e| StorageError::Io(format!("GitHub's answer for {repo} can't be read: {e}")))?;
    Ok(offered(&release, &manifest.version).map(|(version, zip)| (version, zip, release.body.clone().unwrap_or_default())))
}

fn installed(app: &AppHandle) -> Result<Vec<Manifest>, StorageError> {
    Ok(load_dir(&data_dir(app)?.join("addons"))?.0.into_iter().map(|a| a.manifest).collect())
}

/// The installed addons with a newer release. One that can't be asked (offline, GitHub's limit for an hour) is left
/// out: the check runs when Settings → Addons opens and stays quiet, like the app's own update check.
#[tauri::command]
pub async fn check_addon_updates(app: AppHandle) -> Result<Vec<AddonUpdate>, StorageError> {
    blocking(move || {
        // A list that can't be read skips nothing.
        let skipped = read_list(&data_dir(&app)?.join(SKIPPED_FILE)).unwrap_or_default();
        Ok(installed(&app)?
            .into_iter()
            .filter_map(|m| match update_of(&m) {
                Ok(Some((version, _, notes))) if !skipped.contains(&format!("{}@{version}", m.id)) => Some(AddonUpdate { id: m.id, version, notes }),
                _ => None,
            })
            .collect())
    })
    .await
}

/// Downloads an addon's update and stages it, waiting for `install_staged_addon` like a picked .zip. Asks GitHub again,
/// so only what the installed addon's repository offers now is downloaded.
#[tauri::command]
pub async fn stage_addon_update(app: AppHandle, id: String) -> Result<StagedAddon, StorageError> {
    blocking(move || {
        let manifest = installed(&app)?.into_iter().find(|m| m.id == id).ok_or_else(|| StorageError::NotFound(format!("No addon \"{id}\" is installed.")))?;
        let Some((_, url, _)) = update_of(&manifest)? else { return Err(StorageError::Invalid(format!("There's no update for {} now.", manifest.name))) };
        let staging = staging_dir(&app)?;
        fs::create_dir_all(&staging)?;
        let zip = staging.join(format!("update-{id}.zip"));
        fs::write(&zip, get(&url, MAX_ZIP)?)?;
        let staged = stage_zip(&app, &zip, Some(&id));
        let _ = fs::remove_file(&zip);
        staged
    })
    .await
}

/// Skip version: `version` of the addon `id` isn't offered again.
#[tauri::command]
pub async fn skip_addon_update(app: AppHandle, id: String, version: String) -> Result<(), StorageError> {
    blocking(move || edit_list(&data_dir(&app)?.join(SKIPPED_FILE), &format!("{id}@{version}"), true)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, assets: &[&str]) -> Release {
        let assets = assets.iter().map(|name| Asset { name: name.to_string(), browser_download_url: format!("https://github.com/o/r/releases/download/{tag}/{name}") }).collect();
        Release { tag_name: tag.into(), body: None, assets }
    }

    #[test]
    fn only_a_newer_release_with_a_zip_is_offered() {
        let (version, url) = offered(&release("v1.10.0", &["notes.txt", "addon-1.10.0.zip"]), "1.9.3").unwrap();
        assert_eq!((version.as_str(), url.as_str()), ("1.10.0", "https://github.com/o/r/releases/download/v1.10.0/addon-1.10.0.zip"));
        assert!(offered(&release("1.2.0", &["a.zip"]), "1.2.0").is_none(), "the same version");
        assert!(offered(&release("v1.1.9", &["a.zip"]), "1.2.0").is_none(), "an older one");
        assert!(offered(&release("v2.0.0", &["latest.json"]), "1.0.0").is_none(), "no zip");
        assert!(offered(&release("v2.0.0-beta", &["a.zip"]), "1.0.0").is_none(), "a pre-release tag");
        assert!(offered(&release("v2.0.0", &["a.zip"]), "unknown").is_none(), "an installed version that isn't one");
    }
}
