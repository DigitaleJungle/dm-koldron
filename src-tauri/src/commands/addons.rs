//! The addon runtime: the addons in the data folder, the `koldron-addon` scheme that serves their pages, and the calls
//! their sandboxed frames make through the window's bridge. Every call names the addon and is checked here against the
//! permissions its manifest declares; the window is not trusted to have checked.

use crate::addons::{https_host, load_dir, read_new, Addon, Manifest, MANIFEST};
use crate::commands::about::license_in;
use crate::commands::campaigns::{active_dir, dirs, now_ms};
use crate::commands::catalog;
use crate::commands::characters::{self, Character, Editor};
use crate::commands::encounters;
use crate::commands::images;
use crate::commands::search;
use crate::commands::sessions;
use crate::commands::world;
use crate::commands::packs::{capped, disabled, enabled, installed_dir, loaded, lock_pack_change, reload, remove_installed, summaries, PackSummary};
use crate::packs::{self, safe_path, Invalid, NewPack};
use crate::storage::{blocking, check_id, data_dir, lock_update, write_atomic, write_atomic_bytes, StorageError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};
use tauri::http::{header, Request, Response, StatusCode};
use tauri::ipc;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

pub const SCHEME: &str = "koldron-addon";
/// The most `net.fetch` reads, and the largest file `files.pickFile` hands over.
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// `files.pickFolder`: at most this many files, together at most `MAX_BYTES`.
const MAX_FILES: usize = 10_000;
/// The most `storage.set` keeps.
const MAX_STORAGE: usize = 10 * 1024 * 1024;

type Loaded = (Vec<Addon>, Vec<Invalid>);

// shortcut: addons are read once per run, so installing, enabling, disabling or uninstalling one needs a restart
// (Settings → Addons offers one). Reload here if that gets in the way.
static ADDONS: OnceLock<Loaded> = OnceLock::new();

/// The addons running this session: the valid, enabled ones as they were at start (and the invalid ones). Blocking:
/// call it inside `blocking`.
fn addons(app: &AppHandle) -> Result<&'static Loaded, StorageError> {
    if let Some(loaded) = ADDONS.get() {
        return Ok(loaded);
    }
    let data = data_dir(app)?;
    let (mut valid, invalid) = load_dir(&data.join("addons"))?;
    let off = disabled_addons(&data);
    valid.retain(|a| !off.contains(&a.manifest.id));
    Ok(ADDONS.get_or_init(|| (valid, invalid)))
}

/// The user's disabled addons (Settings → Addons): ids, in the data folder. They aren't loaded.
const DISABLED_FILE: &str = "disabled-addons.json";

/// For loading: a list that can't be read disables nothing (changing it is refused, see `edit_list`).
fn disabled_addons(data: &Path) -> Vec<String> {
    read_list(&data.join(DISABLED_FILE)).unwrap_or_default()
}

fn set_disabled(data: &Path, id: &str, off: bool) -> Result<(), StorageError> {
    edit_list(&data.join(DISABLED_FILE), id, off)
}

/// A JSON list of names: empty when there's no file, `Corrupt` when it can't be read.
pub(crate) fn read_list(path: &Path) -> Result<Vec<String>, StorageError> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| StorageError::Corrupt(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

/// Adds `item` to the list in `path` (`keep`) or takes it out. A list that can't be read is never saved over.
pub(crate) fn edit_list(path: &Path, item: &str, keep: bool) -> Result<(), StorageError> {
    let _guard = lock_update();
    let mut items = read_list(path)?;
    if items.iter().any(|i| i == item) == keep {
        return Ok(());
    }
    items.retain(|i| i != item);
    if keep {
        items.push(item.to_string());
    }
    write_atomic(path, &serde_json::to_string(&items).map_err(|e| StorageError::Io(e.to_string()))?)
}

/// Each loaded addon's id with the character fields it owns (a character linked to an addon that isn't loaded is an
/// ordinary one). Blocking.
pub fn owned_fields(app: &AppHandle) -> Result<Vec<(String, Vec<String>)>, StorageError> {
    Ok(addons(app)?.0.iter().map(|a| (a.manifest.id.clone(), owns(a).to_vec())).collect())
}

fn owns(addon: &Addon) -> &[String] {
    addon.manifest.characters.as_ref().map_or(&[], |c| c.owns.as_slice())
}

/// A running addon. One uninstalled since start (its folder gone) is refused, so it can't write back data the
/// uninstall deleted.
fn addon(app: &AppHandle, id: &str) -> Result<&'static Addon, StorageError> {
    addons(app)?.0.iter().find(|a| a.manifest.id == id && a.folder.is_dir()).ok_or_else(|| StorageError::NotFound(format!("No addon \"{id}\" is loaded.")))
}

fn require(addon: &Addon, permission: &str) -> Result<(), StorageError> {
    if addon.allows(permission) {
        Ok(())
    } else {
        Err(StorageError::Invalid(format!("{} has no permission \"{permission}\".", addon.manifest.name)))
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonSummary {
    /// The manifest id, or the folder name of an invalid addon.
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub settings: Vec<crate::addons::Panel>,
    pub characters: Option<crate::addons::MenuPage>,
    pub background: Option<String>,
    pub start: Option<String>,
    pub preview: Option<String>,
    pub library: Option<crate::addons::Tab>,
    pub home: Option<crate::addons::Widget>,
    pub campaign: Option<crate::addons::CampaignScreen>,
    /// The text of the `campaign` screen's icon when it's an SVG file in the addon folder.
    pub campaign_icon_svg: Option<String>,
    pub world: Option<crate::addons::WorldTab>,
    /// The text of the `world` tab's icon when it's an SVG file in the addon folder.
    pub world_icon_svg: Option<String>,
    pub search: Option<crate::addons::SearchMode>,
    /// The text of the `search` button's icon when it's an SVG file in the addon folder.
    pub search_icon_svg: Option<String>,
    /// Whether that button also shows in a campaign's own lists, whose texts its addon then gets (`search:campaign`).
    pub search_campaign: bool,
    pub header: Vec<crate::addons::HeaderButton>,
    /// The text of its `style` file.
    pub style_css: Option<String>,
    /// The campaigns the addon showed (true) or hid (false) its `campaign` screen in; others follow the manifest's
    /// `visible`.
    pub campaign_visibility: BTreeMap<String, bool>,
    /// Whether the `library` tab is shown (`library.setVisible`); true for an addon without one.
    pub library_visible: bool,
    /// The license file in its folder, if it has one.
    pub license_text: Option<String>,
    /// Empty for a valid addon. An addon with errors isn't loaded.
    pub errors: Vec<String>,
    /// Whether the user has it enabled; a disabled one isn't loaded on the next start.
    pub enabled: bool,
    /// The version running this session; `None` when it isn't running (disabled, invalid, or installed since start).
    pub loaded_version: Option<String>,
    /// Uninstalled since start: its pages and calls stop at once, the rest goes on the restart.
    pub removed: bool,
}

fn summary(addon: &Addon, data: &Path) -> AddonSummary {
    let m = &addon.manifest;
    AddonSummary {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        license: m.license.clone(),
        settings: m.settings.clone(),
        characters: m.characters.clone(),
        background: m.background.clone(),
        start: m.start.clone(),
        preview: m.preview.clone(),
        library: m.library.clone(),
        home: m.home.clone(),
        campaign: m.campaign.clone(),
        campaign_icon_svg: m.campaign.as_ref().and_then(|c| crate::addons::svg_icon(&addon.folder, &c.icon)),
        world_icon_svg: m.world.as_ref().and_then(|w| crate::addons::svg_icon(&addon.folder, &w.icon)),
        world: m.world.clone(),
        search_icon_svg: m.search.as_ref().and_then(|s| crate::addons::svg_icon(&addon.folder, &s.icon)),
        search: m.search.clone(),
        search_campaign: addon.allows("search:campaign"),
        header: m.header.clone(),
        style_css: m.style.as_ref().and_then(|s| crate::addons::style_css(&addon.folder, s)),
        campaign_visibility: campaign_visibility(data, &m.id),
        library_visible: library_visible(data, &m.id),
        license_text: license_in(&addon.folder),
        errors: Vec::new(),
        enabled: true,
        loaded_version: None,
        removed: false,
    }
}

/// The addons folder as it is now (`on_disk`), next to the addons running since start. `data`: the data folder.
fn summaries_of(on_disk: &Loaded, running: &[Addon], data: &Path) -> Vec<AddonSummary> {
    let (addons, invalid) = on_disk;
    let dir = data.join("addons");
    let off = disabled_addons(data);
    let loaded_version = |id: &str| running.iter().find(|r| r.manifest.id == id).map(|r| r.manifest.version.clone());
    let valid = addons.iter().map(|a| AddonSummary {
        enabled: !off.contains(&a.manifest.id),
        loaded_version: loaded_version(&a.manifest.id),
        ..summary(a, data)
    });
    let invalid_rows = invalid.iter().map(|i| AddonSummary {
        name: i.name.clone().unwrap_or_else(|| i.folder.clone()),
        license_text: license_in(&dir.join(&i.folder)),
        id: i.folder.clone(),
        version: String::new(),
        license: String::new(),
        settings: Vec::new(),
        characters: None,
        background: None,
        start: None,
        preview: None,
        library: None,
        home: None,
        campaign: None,
        campaign_icon_svg: None,
        world: None,
        world_icon_svg: None,
        search: None,
        search_icon_svg: None,
        search_campaign: false,
        header: Vec::new(),
        style_css: None,
        campaign_visibility: BTreeMap::new(),
        library_visible: true,
        errors: capped(&i.errors),
        enabled: !off.contains(&i.folder),
        loaded_version: loaded_version(&i.folder),
        removed: false,
    });
    let present = |id: &str| addons.iter().any(|a| a.manifest.id == id) || invalid.iter().any(|i| i.folder == id);
    let removed = running.iter().filter(|r| !present(&r.manifest.id)).map(|r| AddonSummary {
        loaded_version: Some(r.manifest.version.clone()),
        removed: true,
        ..summary(r, data)
    });
    valid.chain(invalid_rows).chain(removed).collect()
}

#[tauri::command]
pub async fn list_addons(app: AppHandle) -> Result<Vec<AddonSummary>, StorageError> {
    blocking(move || {
        let data = data_dir(&app)?;
        Ok(summaries_of(&load_dir(&data.join("addons"))?, &addons(&app)?.0, &data))
    })
    .await
}

/// `packs.list`: every pack, valid or not.
#[tauri::command]
pub async fn addon_packs(app: AppHandle, addon: String) -> Result<Vec<PackSummary>, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "packs:read")?;
        Ok(summaries(&*loaded(&app)?, &disabled(&app)?))
    })
    .await
}

/// `packs.install`: validated completely, then swapped in; the installed pack with that id is replaced.
#[tauri::command]
pub async fn addon_install_pack(app: AppHandle, addon: String, pack: NewPack) -> Result<PackSummary, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "packs:write")?;
        let id = {
            let _guard = lock_pack_change();
            let id = pack.manifest.get("id").and_then(Value::as_str).unwrap_or_default();
            if loaded(&app)?.0.iter().any(|p| p.homebrew && p.manifest.id == id) {
                return Err(StorageError::Invalid(format!("A homebrew book already has the id \"{id}\".")));
            }
            let installed = installed_dir(&app)?;
            if foreign_pack(&installed, id, &addon) {
                return Err(StorageError::Invalid(format!("\"{id}\" is a pack another addon installed.")));
            }
            let staging = data_dir(&app)?.join("packs-staging").join(&addon);
            let id = packs::install(&installed, &staging, &pack)?.manifest.id;
            reload();
            // Which addon installed it, for `packs.putImages`; it goes with the folder when the pack is replaced or removed.
            write_atomic(&installed.join(&id).join(PACK_OWNER), &addon)?;
            id
        };
        let summary = summaries(&*loaded(&app)?, &disabled(&app)?).into_iter().find(|p| p.id == id);
        summary.ok_or_else(|| StorageError::Io(format!("The pack \"{id}\" was installed but didn't load.")))
    })
    .await
}

/// `packs.remove`: a pack this addon installed only; a bundled one with the same id comes back.
#[tauri::command]
pub async fn addon_remove_pack(app: AppHandle, addon: String, pack: String) -> Result<(), StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "packs:write")?;
        if !installed_by(&installed_dir(&app)?, &pack, &addon) {
            return Err(StorageError::Invalid(format!("\"{pack}\" isn't a pack this addon installed.")));
        }
        remove_installed(&app, &pack)
    })
    .await
}

/// In an installed pack's folder: the id of the addon that installed it.
const PACK_OWNER: &str = ".installed-by";
/// `packs.putImages`: at most this many images per call, each at most this large.
const MAX_IMAGES: usize = 100;
const MAX_IMAGE: u64 = 20 * 1024 * 1024;
/// `packs.putImages`: at most this many bytes per call, all images together.
const MAX_BATCH: u64 = 100 * 1024 * 1024;
/// The image types the window shows from a pack's kept images (the asset scope in tauri.conf.json).
const IMAGE_TYPES: [&str; 4] = [".png", ".jpg", ".jpeg", ".webp"];

fn installed_by(installed: &Path, pack: &str, addon: &str) -> bool {
    check_id(pack, "pack").is_ok() && fs::read_to_string(installed.join(pack).join(PACK_OWNER)).is_ok_and(|owner| owner == addon)
}

/// `packs.install` can't replace `pack`: it's installed, by another addon or by Update rules. An invalid id isn't
/// foreign: the pack's validation reports it.
fn foreign_pack(installed: &Path, pack: &str, addon: &str) -> bool {
    check_id(pack, "pack").is_ok() && installed.join(pack).exists() && !installed_by(installed, pack, addon)
}

/// `packs.setProgress` may show progress on `pack`: one this addon installed, or one not installed yet (its first import).
fn may_show_progress(installed: &Path, pack: &str, addon: &str) -> bool {
    check_id(pack, "pack").is_ok() && (!installed.join(pack).exists() || installed_by(installed, pack, addon))
}

/// Checks a `packs.setProgress` call; the window shows the progress only when this succeeds.
#[tauri::command]
pub async fn addon_check_pack_progress(app: AppHandle, addon: String, pack: String) -> Result<(), StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "packs:write")?;
        if may_show_progress(&installed_dir(&app)?, &pack, &addon) {
            Ok(())
        } else {
            Err(StorageError::Invalid(format!("\"{pack}\" isn't a pack this addon installed.")))
        }
    })
    .await
}

/// A kept image's path: relative, inside its folder, plain printable ASCII, and one of `IMAGE_TYPES` (lowercase).
fn image_path_ok(path: &str) -> bool {
    path.len() <= 500
        && path.bytes().all(|b| (0x20..0x7f).contains(&b) && b != b'\\')
        && safe_path(path)
        && IMAGE_TYPES.iter().any(|ext| path.ends_with(ext))
}

#[derive(Debug, Deserialize)]
struct ImageFile {
    path: String,
    size: u64,
}

/// Checks the list of images a call sends against the body's length; each image's bytes follow the one before.
fn check_images(files: &[ImageFile], body_len: usize) -> Result<(), StorageError> {
    if files.len() > MAX_IMAGES {
        return Err(StorageError::Invalid(format!("At most {MAX_IMAGES} images at once.")));
    }
    if let Some(bad) = files.iter().find(|f| !image_path_ok(&f.path)) {
        return Err(StorageError::Invalid(format!("\"{}\" isn't a plain relative .png, .jpg, .jpeg or .webp path.", bad.path)));
    }
    if files.iter().any(|f| f.size > MAX_IMAGE) {
        return Err(StorageError::Invalid(format!("An image can be at most {} MB.", MAX_IMAGE / 1024 / 1024)));
    }
    if body_len as u64 > MAX_BATCH {
        return Err(StorageError::Invalid(format!("At most {} MB of images at once.", MAX_BATCH / 1024 / 1024)));
    }
    if files.iter().map(|f| f.size).sum::<u64>() != body_len as u64 {
        return Err(StorageError::Invalid("The images' sizes don't add up to the bytes sent.".into()));
    }
    Ok(())
}

/// `packs.putImages`: keeps images for a pack this addon installed, where the window shows a pack's images from
/// (`images/<pack>/`). The bytes come as the raw request body, one image after another; the addon, pack and the list
/// of `{ path, size }` in headers.
#[tauri::command]
pub async fn addon_put_images(app: AppHandle, request: ipc::Request<'_>) -> Result<(), StorageError> {
    let header = |key: &str| request.headers().get(key).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (Some(addon), Some(pack), Some(list)) = (header("addon"), header("pack"), header("files")) else {
        return Err(StorageError::Invalid("packs.putImages needs the addon, the pack and the list of images.".into()));
    };
    let ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(StorageError::Invalid("packs.putImages needs the images as raw bytes.".into()));
    };
    let bytes = bytes.clone();
    blocking(move || {
        require(self::addon(&app, &addon)?, "packs:write")?;
        let files: Vec<ImageFile> = serde_json::from_str(&list).map_err(|e| StorageError::Invalid(format!("The list of images: {e}")))?;
        check_images(&files, bytes.len())?;
        if !installed_by(&installed_dir(&app)?, &pack, &addon) {
            return Err(StorageError::Invalid(format!("\"{pack}\" isn't a pack this addon installed.")));
        }
        let dir = data_dir(&app)?.join(images::DIR).join(&pack);
        fs::create_dir_all(&dir)?;
        let mut at = 0;
        for f in &files {
            let end = at + f.size as usize;
            write_atomic_bytes(&images::file_for(&dir, &f.path), &bytes[at..end])?;
            at = end;
        }
        Ok(())
    })
    .await
}

/// `net.fetch` may send at most this many request headers, each at most this long.
const MAX_HEADERS: usize = 20;
const MAX_HEADER_LEN: usize = 8 * 1024;

/// The address without its query, for messages: a query can hold a key.
fn shown_url(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// Checks that the addon may reach `url` (`net:<host>`).
fn require_net(addon: &Addon, url: &str) -> Result<(), StorageError> {
    let host = https_host(url).ok_or_else(|| StorageError::Invalid(format!("\"{}\" isn't a plain https:// address.", shown_url(url))))?;
    require(addon, &format!("net:{host}"))
}

/// Redirects an addon request follows, each one checked against the addon's `net:` hosts.
const MAX_REDIRECTS: usize = 5;

/// Sends an addon request, following redirects by hand so every address it reaches is a `net:<host>` the addon names
/// (the agent must be built with `max_redirects(0)`). `send` gets the address and whether to keep the request's method
/// (the first request, or after a 307/308); other redirects are followed with a GET.
fn follow(addon: &Addon, url: &str, mut send: impl FnMut(&str, bool) -> Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<ureq::http::Response<ureq::Body>, StorageError> {
    let (mut url, mut keep_method) = (url.to_string(), true);
    for _ in 0..=MAX_REDIRECTS {
        require_net(addon, &url)?;
        let response = send(&url, keep_method).map_err(|e| StorageError::Io(format!("{}: {e}", shown_url(&url))))?;
        let location = response.headers().get(header::LOCATION).and_then(|v| v.to_str().ok());
        let (true, Some(location)) = (response.status().is_redirection(), location) else { return Ok(response) };
        keep_method = keep_method && matches!(response.status().as_u16(), 307 | 308);
        url = redirect_target(&url, location);
    }
    Err(StorageError::Io(format!("{}: too many redirects.", shown_url(&url))))
}

/// The address a redirect from `from` (an https address) leads to: its `Location`, resolved against `from`.
fn redirect_target(from: &str, location: &str) -> String {
    if location.split_once("://").is_some_and(|(scheme, _)| !scheme.is_empty() && scheme.bytes().all(|b| b.is_ascii_alphanumeric())) {
        return location.to_string();
    }
    if let Some(rest) = location.strip_prefix("//") {
        return format!("https://{rest}");
    }
    let origin = from.find("://").map_or(0, |i| i + 3);
    let origin = from[origin..].find(['/', '?', '#']).map_or(from.len(), |i| origin + i);
    if location.starts_with('/') {
        return format!("{}{location}", &from[..origin]);
    }
    let path = from[origin..].find(['?', '#']).map_or(from.len(), |i| origin + i);
    let dir = from[origin..path].rfind('/').map_or(origin, |i| origin + i);
    format!("{}/{location}", &from[..dir])
}

/// Request headers an addon may send: plain names, values without line breaks. The connection's own headers are the
/// app's.
fn check_headers(headers: &[(String, String)]) -> Result<(), StorageError> {
    const RESERVED: [&str; 6] = ["host", "content-length", "transfer-encoding", "connection", "cookie", "upgrade"];
    if headers.len() > MAX_HEADERS {
        return Err(StorageError::Invalid(format!("net.fetch sends at most {MAX_HEADERS} headers.")));
    }
    for (name, value) in headers {
        let plain_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
        let plain_value = value.len() <= MAX_HEADER_LEN && value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b));
        if !plain_name || !plain_value || RESERVED.contains(&name.to_ascii_lowercase().as_str()) {
            return Err(StorageError::Invalid(format!("net.fetch can't send the header \"{name}\".")));
        }
    }
    Ok(())
}

/// The largest body `net.fetch` sends.
const MAX_SEND: usize = 50 * 1024 * 1024;

/// `net.fetch`'s options, URL-encoded JSON in the request's `options` header (the body is the raw request body).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FetchOptions {
    url: String,
    method: Option<String>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    /// `errors: "return"`: every status is an answer (its status before the body), not an error for 4xx/5xx.
    #[serde(default)]
    keep_errors: bool,
}

/// Whether the request is a POST: `method` is GET (the default) or POST, and only a POST has a body.
fn fetch_is_post(method: Option<&str>, body_len: usize) -> Result<bool, StorageError> {
    let post = match method.unwrap_or("GET") {
        "GET" => false,
        "POST" => true,
        other => return Err(StorageError::Invalid(format!("net.fetch can't send a {other} request."))),
    };
    if body_len > MAX_SEND {
        return Err(StorageError::Invalid(format!("net.fetch sends a body of at most {} MB.", MAX_SEND / 1024 / 1024)));
    }
    if body_len > 0 && !post {
        return Err(StorageError::Invalid("net.fetch sends a body only with POST.".into()));
    }
    Ok(post)
}

/// `net.fetch`: a GET or a POST (with an optional body) over https to a host the addon's manifest names
/// (`net:<host>`), with the headers it gives. The body comes back as bytes; an error status is an error that names
/// it, or with `keepErrors` an answer: then the status comes first, as two big-endian bytes.
#[tauri::command]
pub async fn addon_fetch(app: AppHandle, request: ipc::Request<'_>) -> Result<ipc::Response, StorageError> {
    let header = |key: &str| request.headers().get(key).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (Some(addon), Some(options)) = (header("addon"), header("options")) else {
        return Err(StorageError::Invalid("net.fetch needs the addon and its options.".into()));
    };
    let options: FetchOptions = serde_json::from_str(&percent_decode(&options, false)).map_err(|e| StorageError::Invalid(format!("net.fetch's options: {e}")))?;
    let body = match request.body() {
        ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        ipc::InvokeBody::Json(_) => Vec::new(),
    };
    blocking(move || {
        let FetchOptions { url, method, headers, keep_errors } = options;
        let found = self::addon(&app, &addon)?;
        require_net(found, &url)?;
        check_headers(&headers)?;
        let post = fetch_is_post(method.as_deref(), body.len())?;
        static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
        // https_only: a redirect can't take the request to plain http. Redirects are followed by `follow`; error
        // statuses are read here, so `keepErrors` can hand them over.
        let agent = AGENT.get_or_init(|| {
            ureq::Agent::config_builder().https_only(true).max_redirects(0).http_status_as_error(false).timeout_global(Some(Duration::from_secs(300))).build().into()
        });
        let mut response = follow(found, &url, |url, keep_method| match post && keep_method {
            true => headers.iter().fold(agent.post(url), |r, (k, v)| r.header(k, v)).send(&body[..]),
            false => headers.iter().fold(agent.get(url), |r, (k, v)| r.header(k, v)).call(),
        })?;
        let status = response.status().as_u16();
        if status >= 400 && !keep_errors {
            return Err(StorageError::Io(format!("{}: http status: {status}", shown_url(&url))));
        }
        let read = response.body_mut().with_config().limit(MAX_BYTES).read_to_vec().map_err(|e| StorageError::Io(format!("{}: {e}", shown_url(&url))))?;
        Ok(ipc::Response::new(if keep_errors { [status.to_be_bytes().as_slice(), &read].concat() } else { read }))
    })
    .await
}

/// Decodes `%XX` escapes (and `+` as a space with `plus`, as in a query); invalid escapes stay as they are.
fn percent_decode(text: &str, plus: bool) -> String {
    let (bytes, mut out, mut i) = (text.as_bytes(), Vec::with_capacity(text.len()), 0);
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(if plus && bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// --- Search ----------------------------------------------------------------------------------------------------------

/// `search.setEntries`: at most this many entries per addon, together at most this much text.
const MAX_SEARCH_ENTRIES: usize = 50_000;
const MAX_SEARCH_BYTES: usize = 50 * 1024 * 1024;

/// Something an addon makes findable in global search (`search`): found by its name, then its tags, then its summary
/// and text; opening it opens the addon's Library tab at `state`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub state: Option<String>,
    /// The campaign it belongs to: found like that campaign's characters, and opened in the addon's campaign screen
    /// there. Left out of search while that campaign isn't active (deleted or archived).
    #[serde(default)]
    pub campaign: Option<String>,
}

fn check_search_entries(entries: &[SearchEntry]) -> Result<(), StorageError> {
    if entries.len() > MAX_SEARCH_ENTRIES {
        return Err(StorageError::Invalid(format!("search.setEntries takes at most {MAX_SEARCH_ENTRIES} entries.")));
    }
    let size: usize = entries.iter().map(|e| e.id.len() + e.name.len() + e.tags.iter().map(String::len).sum::<usize>() + e.summary.len() + e.text.len() + e.state.as_ref().map_or(0, String::len)).sum();
    if size > MAX_SEARCH_BYTES {
        return Err(StorageError::Invalid(format!("search.setEntries takes at most {} MB of text.", MAX_SEARCH_BYTES / 1024 / 1024)));
    }
    for e in entries {
        // In characters, as documented (and as an addon's JavaScript counts them), not bytes.
        let chars = |s: &str| s.chars().count();
        let fits = (1..=200).contains(&chars(&e.id))
            && !e.name.trim().is_empty()
            && chars(&e.name) <= 500
            && e.tags.len() <= 50
            && e.tags.iter().all(|t| chars(t) <= 100)
            && chars(&e.summary) <= 2_000
            && chars(&e.text) <= 20_000
            && e.state.as_ref().is_none_or(|s| chars(s) <= 2_000)
            && e.campaign.as_deref().is_none_or(|c| crate::storage::check_id(c, "campaign").is_ok());
        if !fits {
            return Err(StorageError::Invalid(format!("Search entry \"{}\" is too long or has no id or name.", e.id.chars().take(40).collect::<String>())));
        }
    }
    Ok(())
}

fn search_file(app: &AppHandle, addon: &str) -> Result<PathBuf, StorageError> {
    Ok(data_dir(app)?.join("addon-data").join(addon).join("search.json"))
}

fn read_search_entries(file: &Path) -> Vec<SearchEntry> {
    // shortcut: an unreadable file just leaves the addon out of search until it sends its entries again.
    fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Every loaded addon with `search`, with its name and its entries: for the search index.
pub fn search_entries(app: &AppHandle) -> Result<Vec<(String, String, Vec<SearchEntry>)>, StorageError> {
    let mut all = Vec::new();
    // Not one uninstalled since start: its entries go at once, like its pages.
    for a in addons(app)?.0.iter().filter(|a| a.allows("search") && a.folder.is_dir()) {
        all.push((a.manifest.id.clone(), a.manifest.name.clone(), read_search_entries(&search_file(app, &a.manifest.id)?)));
    }
    Ok(all)
}

/// `search.setEntries`: replaces what the addon makes findable; the next search uses it.
#[tauri::command]
pub async fn addon_set_search(app: AppHandle, addon: String, entries: Vec<SearchEntry>) -> Result<(), StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "search")?;
        check_search_entries(&entries)?;
        let file = search_file(&app, &addon)?;
        let json = serde_json::to_string(&entries).expect("entries serialize");
        // The same list again (a page that loaded) changes nothing: no rebuild of the index before the next search.
        if fs::read_to_string(&file).is_ok_and(|saved| saved == json) {
            return Ok(());
        }
        fs::create_dir_all(file.parent().expect("has a folder"))?;
        write_atomic(&file, &json)?;
        search::changed();
        Ok(())
    })
    .await
}

/// `search.query`: the most results one call gives, and the longest text it takes, in characters.
const MAX_QUERY_HITS: u32 = 300;
const MAX_QUERY: usize = 2_000;

/// `search.query`: the pack content (rules, Catalog, homebrew) that matches any word of `query`, best first.
#[tauri::command]
pub async fn addon_query_search(app: AppHandle, addon: String, query: String, limit: u32, kinds: Option<Vec<String>>) -> Result<Vec<search::QueryHit>, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "search:read")?;
        if query.chars().count() > MAX_QUERY {
            return Err(StorageError::Invalid(format!("search.query takes at most {MAX_QUERY} characters.")));
        }
        search::with_index(&app, |db| search::search_any(db, &query, limit.min(MAX_QUERY_HITS), kinds.as_deref()))
    })
    .await
}

/// `packs.readEntry`: one entry `search.query` finds, whole, as its pack has it.
#[derive(Debug, Serialize)]
pub struct PackEntryRead {
    pub pack: String,
    pub source: String,
    pub entry: Value,
    /// Entries that belong to it: a class's levels and features, a species' traits.
    pub related: Vec<Value>,
}

fn read_entry(packs: &[&packs::Pack], kind: &str, pack: &str, index: &str) -> Result<PackEntryRead, StorageError> {
    if kind == "rule-sections" {
        let found = packs.iter().find(|p| p.manifest.id == pack);
        let section = found.and_then(|p| p.entries.get(kind)?.iter().find(|s| s.get("index").and_then(Value::as_str) == Some(index)));
        let (Some(p), Some(s)) = (found, section) else {
            return Err(StorageError::NotFound(format!("No rule section \"{index}\" in the switched-on packs.")));
        };
        return Ok(PackEntryRead { pack: pack.into(), source: p.manifest.name.clone(), entry: Value::Object(s.clone()), related: Vec::new() });
    }
    let found = catalog::entry(packs, kind, pack, index)?;
    Ok(PackEntryRead { pack: found.pack, source: found.source, entry: Value::Object(found.entry), related: found.related.into_iter().map(|r| Value::Object(r.entry)).collect() })
}

#[tauri::command]
pub async fn addon_read_entry(app: AppHandle, addon: String, kind: String, pack: String, index: String) -> Result<PackEntryRead, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "search:read")?;
        read_entry(&enabled(&loaded(&app)?.0, &disabled(&app)?), &kind, &pack, &index)
    })
    .await
}

/// Takes the pictures out: an addon never gets a path on the computer.
fn without_pictures(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.retain(|name, _| !["picture", "pictures", "portrait", "map", "images"].contains(&name.as_str()));
            fields.values_mut().for_each(without_pictures);
        }
        Value::Array(items) => items.iter_mut().for_each(without_pictures),
        _ => {}
    }
}

/// What the DM keeps in the campaign in `dir`, as saved, without its pictures.
fn read_campaign(dir: &Path, what: &str) -> Result<Value, StorageError> {
    let mut value = match what {
        "characters" => serde_json::to_value(characters::list(dir)?.characters),
        "encounters" => serde_json::to_value(encounters::list(dir)?.encounters),
        "sessions" => serde_json::to_value(sessions::read_all(dir)?),
        // Not as the editor loads it (`get_world`): that removes pictures nothing saved refers to, and the DM may be
        // editing. An older campaign's world is brought up to date first, as there.
        "world" => {
            world::migrate(dir, now_ms())?;
            serde_json::to_value(world::read(dir)?)
        }
        _ => return Err(StorageError::Invalid("campaign.read reads \"characters\", \"encounters\", \"sessions\" or \"world\".".into())),
    }
    .map_err(|e| StorageError::Io(e.to_string()))?;
    without_pictures(&mut value);
    Ok(value)
}

/// The permission to read a campaign: the one the DM works in (`open`), or any other.
fn campaign_permission(open: bool) -> &'static str {
    if open { "campaign:read" } else { "campaigns:content" }
}

/// `campaign.read`. `open`: the window says it's the campaign the DM works in; the addon's page can't say so itself.
#[tauri::command]
pub async fn addon_read_campaign(app: AppHandle, addon: String, campaign: String, what: String, open: bool) -> Result<Value, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, campaign_permission(open))?;
        read_campaign(&active_dir(&dirs(&app)?, &campaign)?, &what)
    })
    .await
}

// --- Secrets ---------------------------------------------------------------------------------------------------------

/// The longest secret an addon can keep, in bytes: within what Windows' Credential Manager stores (2,560).
const MAX_SECRET: usize = 2048;

/// The addon's secret `name` in the OS keychain, apart from every other addon's (`secrets`).
fn secret(app: &AppHandle, addon: &str, name: &str) -> Result<keyring::Entry, StorageError> {
    require(self::addon(app, addon)?, "secrets")?;
    let plain = (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if !plain {
        return Err(StorageError::Invalid("A secret's name is 1–64 letters, digits, '-', '_' or '.'.".into()));
    }
    keychain_entry(app, addon, name)
}

fn keychain_entry(app: &AppHandle, addon: &str, name: &str) -> Result<keyring::Entry, StorageError> {
    keyring::Entry::new(&app.config().identifier, &format!("addon:{addon}:{name}")).map_err(|e| keychain_error(&e))
}

/// The names of an addon's secrets, so deleting its data can delete them too: the keychain can't list them.
// shortcut: secrets set before names were recorded (before v0.7) aren't listed, so they stay in the keychain; record
// them some other way if that matters.
fn secret_names_file(data: &Path, addon: &str) -> PathBuf {
    data.join("addon-data").join(addon).join("secrets.json")
}

fn note_secret(data: &Path, addon: &str, name: &str, kept: bool) -> Result<(), StorageError> {
    edit_list(&secret_names_file(data, addon), name, kept)
}

fn keychain_error(e: &keyring::Error) -> StorageError {
    StorageError::Io(format!("The system keychain refused: {e}"))
}

/// `secrets.get`: the secret, or null when there's none.
#[tauri::command]
pub async fn addon_secret_get(app: AppHandle, addon: String, name: String) -> Result<Option<String>, StorageError> {
    blocking(move || match secret(&app, &addon, &name)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(keychain_error(&e)),
    })
    .await
}

/// `secrets.set`
#[tauri::command]
pub async fn addon_secret_set(app: AppHandle, addon: String, name: String, value: String) -> Result<(), StorageError> {
    blocking(move || put_secret(&app, &addon, &name, Some(&value))).await
}

/// `secrets.delete`: also when there's none.
#[tauri::command]
pub async fn addon_secret_delete(app: AppHandle, addon: String, name: String) -> Result<(), StorageError> {
    blocking(move || put_secret(&app, &addon, &name, None)).await
}

/// Keeps (or with `None` deletes, also when there's none) the addon's secret `name`.
fn put_secret(app: &AppHandle, addon: &str, name: &str, value: Option<&str>) -> Result<(), StorageError> {
    let entry = secret(app, addon, name)?;
    match value {
        Some(v) if v.is_empty() || v.len() > MAX_SECRET => return Err(StorageError::Invalid(format!("A secret is 1–{MAX_SECRET} bytes."))),
        Some(v) => entry.set_password(v).map_err(|e| keychain_error(&e))?,
        None => match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(keychain_error(&e)),
        },
    }
    note_secret(&data_dir(app)?, addon, name, value.is_some())
}

// --- Declared settings (a Settings panel's `groups` with `fields`) ----------------------------------------------------

fn settings_file(data: &Path, addon: &str) -> PathBuf {
    data.join("addon-data").join(addon).join("settings.json")
}

/// The saved values of the addon's declared fields, as stored (fields since removed or changed included).
fn saved_settings(data: &Path, addon: &str) -> Result<serde_json::Map<String, Value>, StorageError> {
    match fs::read_to_string(settings_file(data, addon)) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err(StorageError::Corrupt("settings.json isn't an object.".into())),
            Err(e) => Err(StorageError::Corrupt(e.to_string())),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(serde_json::Map::new()),
        Err(e) => Err(e.into()),
    }
}

/// Every declared field's value (not secrets' or buttons'): as saved, else its default. A saved value the field no
/// longer takes (the addon changed it) counts as not saved.
fn settings_values(data: &Path, m: &Manifest) -> Result<serde_json::Map<String, Value>, StorageError> {
    let saved = saved_settings(data, &m.id)?;
    Ok(m.fields().filter_map(|f| Some((f.id.clone(), saved.get(&f.id).filter(|v| f.accepts(v)).cloned().or_else(|| f.initial())?))).collect())
}

/// Saves changed values of declared fields over what's saved, atomically. Checked first, all of them: a value no
/// field of the addon takes saves nothing.
fn save_settings(data: &Path, m: &Manifest, values: serde_json::Map<String, Value>) -> Result<(), StorageError> {
    for (id, value) in &values {
        if !m.fields().any(|f| &f.id == id && f.accepts(value)) {
            return Err(StorageError::Invalid(format!("{} has no setting \"{id}\" that takes {value}.", m.name)));
        }
    }
    let _guard = lock_update();
    let mut saved = match saved_settings(data, &m.id) {
        Err(StorageError::Corrupt(_)) => serde_json::Map::new(), // replaced
        other => other?,
    };
    saved.extend(values);
    let file = settings_file(data, &m.id);
    fs::create_dir_all(file.parent().expect("has a folder"))?;
    write_atomic(&file, &Value::Object(saved).to_string())
}

/// `settings.get`: the addon's declared settings, defaults filled in; secrets left out (`secrets.get`).
#[tauri::command]
pub async fn addon_settings_get(app: AppHandle, addon: String) -> Result<serde_json::Map<String, Value>, StorageError> {
    blocking(move || settings_values(&data_dir(&app)?, &self::addon(&app, &addon)?.manifest)).await
}

/// For Settings: the ids of the addon's declared secret fields that have a secret saved. Never the secrets.
#[tauri::command]
pub async fn addon_settings_secrets(app: AppHandle, addon: String) -> Result<Vec<String>, StorageError> {
    blocking(move || {
        let fields = self::addon(&app, &addon)?.manifest.fields().filter(|f| f.kind == "secret");
        let mut saved = Vec::new();
        for f in fields {
            match secret(&app, &addon, &f.id)?.get_password() {
                Ok(_) => saved.push(f.id.clone()),
                Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(keychain_error(&e)),
            }
        }
        Ok(saved)
    })
    .await
}

/// Settings' Save for an addon's declared fields: `values` for the changed ones, `secrets` for its changed secret
/// fields (a new secret, or null to remove it). Secrets first, then the values.
#[tauri::command]
pub async fn addon_settings_save(app: AppHandle, addon: String, values: serde_json::Map<String, Value>, secrets: BTreeMap<String, Option<String>>) -> Result<(), StorageError> {
    blocking(move || {
        let m = &self::addon(&app, &addon)?.manifest;
        if let Some(id) = secrets.keys().find(|id| !m.fields().any(|f| &f.id == *id && f.kind == "secret")) {
            return Err(StorageError::Invalid(format!("{} has no secret setting \"{id}\".", m.name)));
        }
        for (id, value) in &secrets {
            put_secret(&app, &addon, id, value.as_deref())?;
        }
        if values.is_empty() { Ok(()) } else { save_settings(&data_dir(&app)?, m, values) }
    })
    .await
}

pub(crate) fn dialog(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let builder = app.dialog().file();
    match app.get_webview_window("main") {
        Some(main) => builder.set_parent(&main),
        None => builder,
    }
}

pub(crate) fn picked_path(path: Option<tauri_plugin_dialog::FilePath>) -> Result<Option<PathBuf>, StorageError> {
    path.map(|p| p.into_path().map_err(|e| StorageError::Io(e.to_string()))).transpose()
}

/// `files.pickFile`: the user picks a file (of `extensions`, when given); its bytes come back, never its path.
// shortcut: cancelling hands back no bytes, the same as an empty file; neither is anything an addon can use.
#[tauri::command]
pub async fn addon_pick_file(app: AppHandle, addon: String, extensions: Vec<String>) -> Result<ipc::Response, StorageError> {
    blocking(move || {
        self::addon(&app, &addon)?;
        let mut builder = dialog(&app);
        if !extensions.is_empty() {
            builder = builder.add_filter(extensions.join(", "), &extensions.iter().map(String::as_str).collect::<Vec<_>>());
        }
        let Some(path) = picked_path(builder.blocking_pick_file())? else { return Ok(ipc::Response::new(Vec::new())) };
        if fs::metadata(&path)?.len() > MAX_BYTES {
            return Err(StorageError::Invalid(format!("The file is larger than {} MB.", MAX_BYTES / 1024 / 1024)));
        }
        Ok(ipc::Response::new(fs::read(path)?))
    })
    .await
}

/// A file of a picked folder: its path inside the folder (with `/`), and its text when it's UTF-8 text.
#[derive(Debug, Serialize, PartialEq)]
pub struct PickedFile {
    pub path: String,
    pub text: Option<String>,
}

/// `files.pickFolder`: the user picks a folder; every file in it (and its subfolders) comes back, never its path.
#[tauri::command]
pub async fn addon_pick_folder(app: AppHandle, addon: String) -> Result<Option<Vec<PickedFile>>, StorageError> {
    blocking(move || {
        self::addon(&app, &addon)?;
        let Some(root) = picked_path(dialog(&app).blocking_pick_folder())? else { return Ok(None) };
        read_folder(&root).map(Some)
    })
    .await
}

fn read_folder(root: &Path) -> Result<Vec<PickedFile>, StorageError> {
    let (mut files, mut total) = (Vec::new(), 0u64);
    walk(root, |path, entry| {
        total += entry.metadata()?.len();
        if files.len() == MAX_FILES || total > MAX_BYTES {
            return Err(StorageError::Invalid(format!("The folder has more than {MAX_FILES} files or {} MB.", MAX_BYTES / 1024 / 1024)));
        }
        files.push(PickedFile { path, text: String::from_utf8(fs::read(entry.path())?).ok() });
        Ok(())
    })?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// Calls `visit` with every file under `root`, with its path inside `root` (with `/`). Links are skipped: they could
/// lead out of the folder the user picked.
fn walk(root: &Path, mut visit: impl FnMut(String, &fs::DirEntry) -> Result<(), StorageError>) -> Result<(), StorageError> {
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                todo.push(entry.path());
            } else if kind.is_file() {
                let relative = entry.path().strip_prefix(root).expect("found under root").to_owned();
                visit(relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"), &entry)?;
            }
        }
    }
    Ok(())
}

/// `characters.list`: the campaign's characters linked to this addon.
#[tauri::command]
pub async fn addon_characters(app: AppHandle, addon: String, campaign: String) -> Result<Vec<Character>, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "characters:write")?;
        let list = characters::list(&active_dir(&dirs(&app)?, &campaign)?)?;
        Ok(list.characters.into_iter().filter(|c| c.linked.as_deref() == Some(addon.as_str())).collect())
    })
    .await
}

/// `characters.save`: creates a character linked to this addon (empty id) or updates one linked to it.
#[tauri::command]
pub async fn addon_save_character(app: AppHandle, addon: String, campaign: String, character: Character) -> Result<Character, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "characters:write")?;
        let found = self::addon(&app, &addon)?;
        let saved = characters::save(&active_dir(&dirs(&app)?, &campaign)?, character, now_ms(), Editor::Addon(&addon, owns(found)))?;
        search::changed();
        Ok(saved)
    })
    .await
}

/// `characters.setPicture`: the picture of a character linked to this addon, from an image file's bytes.
#[tauri::command]
pub async fn addon_set_character_picture(app: AppHandle, addon: String, campaign: String, id: String, bytes: Vec<u8>) -> Result<Character, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "characters:write")?;
        characters::set_picture(&active_dir(&dirs(&app)?, &campaign)?, &id, Some(&bytes), Editor::Addon(&addon, &[]))
    })
    .await
}

fn storage_file(app: &AppHandle, addon: &str) -> Result<PathBuf, StorageError> {
    Ok(data_dir(app)?.join("addon-data").join(addon).join("storage.json"))
}

/// `storage.get`: what the addon saved last, or null.
#[tauri::command]
pub async fn addon_storage_get(app: AppHandle, addon: String) -> Result<Value, StorageError> {
    blocking(move || {
        self::addon(&app, &addon)?;
        match fs::read_to_string(storage_file(&app, &addon)?) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| StorageError::Corrupt(e.to_string())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Value::Null),
            Err(e) => Err(e.into()),
        }
    })
    .await
}

/// `storage.set`: replaces what the addon saved, atomically.
#[tauri::command]
pub async fn addon_storage_set(app: AppHandle, addon: String, value: Value) -> Result<(), StorageError> {
    blocking(move || {
        self::addon(&app, &addon)?;
        let text = serde_json::to_string(&value).expect("a JSON value serializes");
        if text.len() > MAX_STORAGE {
            return Err(StorageError::Invalid(format!("An addon can save at most {} MB.", MAX_STORAGE / 1024 / 1024)));
        }
        let file = storage_file(&app, &addon)?;
        fs::create_dir_all(file.parent().expect("has a folder"))?;
        write_atomic(&file, &text)
    })
    .await
}

/// `storage.putFile`: the largest file an addon can keep.
const MAX_STORED_FILE: usize = 50 * 1024 * 1024;

/// A name `storage.*File` accepts: 1–200 ASCII letters, digits, `.`, `_`, `-`, not starting with `.`. Also refused,
/// so a name always means one plain file in the addon's folder: a trailing `.` (Windows drops it), `.tmp` (the
/// temp file of an atomic write) and Windows device names (`CON`, `nul.txt`…).
fn stored_name_ok(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    (1..=200).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.to_ascii_lowercase().ends_with(".tmp")
        && !device
}

fn files_dir(app: &AppHandle, addon: &str) -> Result<PathBuf, StorageError> {
    Ok(data_dir(app)?.join("addon-data").join(addon).join("files"))
}

/// The addon's stored file called `name`, once the addon and the name are checked.
fn stored_file(app: &AppHandle, addon: &str, name: &str) -> Result<PathBuf, StorageError> {
    self::addon(app, addon)?;
    if !stored_name_ok(name) {
        return Err(StorageError::Invalid(format!("\"{name}\" isn't a valid file name: 1–200 letters, digits, '.', '_' or '-', not starting with '.'.")));
    }
    Ok(files_dir(app, addon)?.join(name))
}

/// `storage.putFile`: keeps the bytes as the addon's file `name`, atomically. The bytes come as the raw request body
/// (the addon and name in headers), not as JSON: covers and cached pages are saved while reading.
#[tauri::command]
pub async fn addon_put_file(app: AppHandle, request: ipc::Request<'_>) -> Result<(), StorageError> {
    let header = |key: &str| request.headers().get(key).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (Some(addon), Some(name)) = (header("addon"), header("name")) else {
        return Err(StorageError::Invalid("storage.putFile needs the addon and file name.".into()));
    };
    let ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(StorageError::Invalid("storage.putFile needs the file as raw bytes.".into()));
    };
    let bytes = bytes.clone();
    blocking(move || {
        let file = stored_file(&app, &addon, &name)?;
        if bytes.len() > MAX_STORED_FILE {
            return Err(StorageError::Invalid(format!("A stored file can be at most {} MB.", MAX_STORED_FILE / 1024 / 1024)));
        }
        write_atomic_bytes(&file, &bytes)
    })
    .await
}

/// `storage.getFile`: the file's bytes after a leading 1, or nothing at all when there's no such file (so an empty
/// file and a missing one differ; the bridge strips the 1).
#[tauri::command]
pub async fn addon_get_file(app: AppHandle, addon: String, name: String) -> Result<ipc::Response, StorageError> {
    blocking(move || match fs::read(stored_file(&app, &addon, &name)?) {
        Ok(bytes) => Ok(ipc::Response::new([&[1u8][..], &bytes].concat())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(ipc::Response::new(Vec::new())),
        Err(e) => Err(e.into()),
    })
    .await
}

/// `storage.deleteFile`: a missing file is fine.
#[tauri::command]
pub async fn addon_delete_file(app: AppHandle, addon: String, name: String) -> Result<(), StorageError> {
    blocking(move || match fs::remove_file(stored_file(&app, &addon, &name)?) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    })
    .await
}

/// A file `storage.listFiles` found: its name, size, and last change in ms.
#[derive(Debug, Serialize, PartialEq)]
pub struct StoredFile {
    name: String,
    size: u64,
    modified: u64,
}

/// `storage.listFiles`: the addon's stored files, sorted by name.
#[tauri::command]
pub async fn addon_list_files(app: AppHandle, addon: String) -> Result<Vec<StoredFile>, StorageError> {
    blocking(move || {
        self::addon(&app, &addon)?;
        list_stored(&files_dir(&app, &addon)?)
    })
    .await
}

/// The valid-named files in `dir` (a temp file of an interrupted write isn't one); none when it doesn't exist.
fn list_stored(dir: &Path) -> Result<Vec<StoredFile>, StorageError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_file() || !stored_name_ok(&name) {
            continue;
        }
        let meta = entry.metadata()?;
        files.push(StoredFile { name, size: meta.len(), modified: modified_ms(&meta) });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

fn modified_ms(meta: &fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

/// Whether the addon's `library` tab is shown. Missing or unreadable means shown: that's the default, and
/// `library.setVisible` writes the file again.
fn library_visible(data: &Path, addon: &str) -> bool {
    #[derive(Deserialize)]
    struct Saved {
        visible: bool,
    }
    let file = data.join("addon-data").join(addon).join("library.json");
    fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Saved>(&t).ok()).is_none_or(|s| s.visible)
}

/// `library.setVisible`: shows or hides the addon's `library` tab, kept across restarts.
#[tauri::command]
pub async fn addon_set_library_visible(app: AppHandle, addon: String, visible: bool) -> Result<(), StorageError> {
    blocking(move || {
        let found = self::addon(&app, &addon)?;
        if found.manifest.library.is_none() {
            return Err(StorageError::Invalid(format!("{} has no Library tab.", found.manifest.name)));
        }
        let file = data_dir(&app)?.join("addon-data").join(&addon).join("library.json");
        write_atomic(&file, &serde_json::json!({ "visible": visible }).to_string())
    })
    .await
}

/// The campaigns an addon showed or hid its `campaign` screen in. Missing or unreadable means none: then every
/// campaign follows the manifest's `visible`, and `campaign.setVisible` writes the file again.
fn campaign_visibility(data: &Path, addon: &str) -> BTreeMap<String, bool> {
    let file = data.join("addon-data").join(addon).join("campaign.json");
    fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// `campaign.setVisible`: shows or hides the addon's `campaign` screen in one campaign, kept across restarts.
#[tauri::command]
pub async fn addon_set_campaign_visible(app: AppHandle, addon: String, campaign: String, visible: bool) -> Result<(), StorageError> {
    static WRITING: Mutex<()> = Mutex::new(());
    blocking(move || {
        let found = self::addon(&app, &addon)?;
        if found.manifest.campaign.is_none() {
            return Err(StorageError::Invalid(format!("{} has no campaign screen.", found.manifest.name)));
        }
        crate::storage::check_id(&campaign, "campaign")?;
        let data = data_dir(&app)?;
        let _one_at_a_time = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let mut shown = campaign_visibility(&data, &addon);
        shown.insert(campaign, visible);
        write_atomic(&data.join("addon-data").join(&addon).join("campaign.json"), &serde_json::to_string(&shown).expect("a map serializes"))
    })
    .await
}

/// `folders.read`: the most bytes one call reads.
const MAX_READ: u64 = 16 * 1024 * 1024;
/// `folders.scan`: at most this many files per folder.
const MAX_SCAN: usize = 50_000;

/// A folder the user gave an addon (`folders:read`). Its path stays in the app; the addon only gets `id` and `name`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Granted {
    id: String,
    name: String,
    path: PathBuf,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct FolderSummary {
    id: String,
    name: String,
}

/// A file `folders.scan` found: its path inside the folder (with `/`), its size, and its last change in ms.
#[derive(Debug, Serialize, PartialEq)]
pub struct ScannedFile {
    path: String,
    size: u64,
    modified: u64,
}

/// The addon's folders file and the folders in it, once the addon is checked for `folders:read`. Kept apart from
/// `storage.*`, which the addon writes itself.
fn granted(app: &AppHandle, addon: &str) -> Result<(PathBuf, Vec<Granted>), StorageError> {
    require(self::addon(app, addon)?, "folders:read")?;
    let file = data_dir(app)?.join("addon-data").join(addon).join("folders.json");
    let list = match fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| StorageError::Corrupt(e.to_string()))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    Ok((file, list))
}

fn save_granted(file: &Path, list: &[Granted]) -> Result<(), StorageError> {
    fs::create_dir_all(file.parent().expect("has a folder"))?;
    write_atomic(file, &serde_json::to_string_pretty(list).expect("folders serialize"))
}

fn folder_summary(g: &Granted) -> FolderSummary {
    FolderSummary { id: g.id.clone(), name: g.name.clone() }
}

fn find_folder<'a>(list: &'a [Granted], id: &str) -> Result<&'a Granted, StorageError> {
    list.iter().find(|g| g.id == id).ok_or_else(|| StorageError::NotFound(format!("No folder \"{id}\".")))
}

/// Every file under `root`, sorted by path.
fn scan(root: &Path) -> Result<Vec<ScannedFile>, StorageError> {
    let mut files = Vec::new();
    walk(root, |path, entry| {
        if files.len() == MAX_SCAN {
            return Err(StorageError::Invalid(format!("The folder has more than {MAX_SCAN} files.")));
        }
        let meta = entry.metadata()?;
        files.push(ScannedFile { path, size: meta.len(), modified: modified_ms(&meta) });
        Ok(())
    })?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// `folders.list`
#[tauri::command]
pub async fn addon_folders(app: AppHandle, addon: String) -> Result<Vec<FolderSummary>, StorageError> {
    blocking(move || Ok(granted(&app, &addon)?.1.iter().map(folder_summary).collect())).await
}

/// `folders.add`: the user picks a folder, which the addon may read from then on. Null when cancelled; a folder
/// given before comes back as it was.
#[tauri::command]
pub async fn addon_add_folder(app: AppHandle, addon: String) -> Result<Option<FolderSummary>, StorageError> {
    blocking(move || {
        granted(&app, &addon)?; // may it have folders at all, before asking
        let Some(path) = picked_path(dialog(&app).blocking_pick_folder())? else { return Ok(None) };
        let _guard = lock_update();
        let (file, mut list) = granted(&app, &addon)?;
        if let Some(known) = list.iter().find(|g| g.path == path) {
            return Ok(Some(folder_summary(known)));
        }
        let name = path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
        let added = Granted { id: now_ms().to_string(), name, path };
        let result = folder_summary(&added);
        list.push(added);
        save_granted(&file, &list)?;
        Ok(Some(result))
    })
    .await
}

/// `folders.remove`: the addon can't read the folder any more. Its files are never touched.
#[tauri::command]
pub async fn addon_remove_folder(app: AppHandle, addon: String, folder: String) -> Result<(), StorageError> {
    blocking(move || {
        let _guard = lock_update();
        let (file, mut list) = granted(&app, &addon)?;
        list.retain(|g| g.id != folder);
        save_granted(&file, &list)
    })
    .await
}

/// `folders.scan`
#[tauri::command]
pub async fn addon_scan_folder(app: AppHandle, addon: String, folder: String) -> Result<Vec<ScannedFile>, StorageError> {
    blocking(move || scan(&find_folder(&granted(&app, &addon)?.1, &folder)?.path)).await
}

/// `folders.read`: at most `length` bytes of a file in the folder, from `offset` (fewer at its end).
#[tauri::command]
pub async fn addon_read_file(app: AppHandle, addon: String, folder: String, path: String, offset: u64, length: u64) -> Result<ipc::Response, StorageError> {
    blocking(move || {
        let root = find_folder(&granted(&app, &addon)?.1, &folder)?.path.clone();
        let full = file_inside(&root, &path).ok_or_else(|| StorageError::NotFound(format!("\"{path}\" isn't a file in the folder.")))?;
        read_range(&full, offset, length).map(ipc::Response::new)
    })
    .await
}

/// At most `length` bytes of `path` from `offset` (fewer at its end), at most `MAX_READ`.
fn read_range(path: &Path, offset: u64, length: u64) -> Result<Vec<u8>, StorageError> {
    if length > MAX_READ {
        return Err(StorageError::Invalid(format!("At most {} MB can be read at once.", MAX_READ / 1024 / 1024)));
    }
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.take(length).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A file the user picked with `files.open`: the addon knows it only by `id`. Kept for this run of the app, never saved.
struct Opened {
    addon: String,
    id: String,
    path: PathBuf,
}

/// `files.open`: the most files kept per addon; the oldest are forgotten first.
const MAX_OPENED: usize = 1000;
static OPENED: Mutex<Vec<Opened>> = Mutex::new(Vec::new());
static NEXT_OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn opened() -> std::sync::MutexGuard<'static, Vec<Opened>> {
    OPENED.lock().unwrap_or_else(|p| p.into_inner())
}

/// The path of a file this addon opened; another addon's id, or an unknown one, is refused.
fn opened_path(list: &[Opened], addon: &str, id: &str) -> Result<PathBuf, StorageError> {
    list.iter().find(|o| o.addon == addon && o.id == id).map(|o| o.path.clone()).ok_or_else(|| StorageError::NotFound(format!("No opened file \"{id}\".")))
}

/// Keeps `path` for `addon` and returns its new id, forgetting the addon's oldest when it has `MAX_OPENED`.
fn remember_opened(list: &mut Vec<Opened>, addon: &str, path: PathBuf) -> String {
    if list.iter().filter(|o| o.addon == addon).count() >= MAX_OPENED {
        let oldest = list.iter().position(|o| o.addon == addon).expect("has one");
        list.remove(oldest);
    }
    let id = NEXT_OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string();
    list.push(Opened { addon: addon.to_string(), id: id.clone(), path });
    id
}

#[derive(Debug, Serialize, PartialEq)]
pub struct OpenedFile {
    id: String,
    name: String,
    size: u64,
}

/// `files.open`: the user picks one or more files (of `extensions`, when given); the addon gets an id, name and size
/// for each, never a path, and reads them with `files.read`. Null when cancelled.
#[tauri::command]
pub async fn addon_open_files(app: AppHandle, addon: String, extensions: Vec<String>) -> Result<Option<Vec<OpenedFile>>, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "files:read")?;
        let mut builder = dialog(&app);
        if !extensions.is_empty() {
            builder = builder.add_filter(extensions.join(", "), &extensions.iter().map(String::as_str).collect::<Vec<_>>());
        }
        let Some(picked) = builder.blocking_pick_files() else { return Ok(None) };
        let mut files = Vec::new();
        for path in picked.into_iter().filter_map(|p| picked_path(Some(p)).transpose()) {
            let path = path?;
            let size = fs::metadata(&path)?.len();
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            files.push(OpenedFile { id: remember_opened(&mut opened(), &addon, path), name, size });
        }
        Ok(Some(files))
    })
    .await
}

/// `files.read`: at most `length` bytes (at most 16 MB) of a file the addon opened, from `offset` (fewer at its end).
#[tauri::command]
pub async fn addon_read_opened(app: AppHandle, addon: String, id: String, offset: u64, length: u64) -> Result<ipc::Response, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "files:read")?;
        let path = opened_path(&opened(), &addon, &id)?;
        read_range(&path, offset, length).map(ipc::Response::new)
    })
    .await
}

/// The MD5 checksum of a file, as lowercase hex.
fn md5_of(path: &Path) -> io::Result<String> {
    use md5::{Digest, Md5};
    let mut file = fs::File::open(path)?;
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(format!("{:x}", hasher.finalize()));
        }
        hasher.update(&buf[..n]);
    }
}

/// `folders.hash`: the MD5 checksum of a file in the folder.
#[tauri::command]
pub async fn addon_hash_file(app: AppHandle, addon: String, folder: String, path: String) -> Result<String, StorageError> {
    blocking(move || {
        let root = find_folder(&granted(&app, &addon)?.1, &folder)?.path.clone();
        let full = file_inside(&root, &path).ok_or_else(|| StorageError::NotFound(format!("\"{path}\" isn't a file in the folder.")))?;
        Ok(md5_of(&full)?)
    })
    .await
}

/// `folders.download`: one file, at most this big.
const MAX_DOWNLOAD: u64 = 8 * 1024 * 1024 * 1024;
/// The end of a file still downloading, beside its place.
const PARTIAL: &str = ".download";
/// A partial file not written to for this long is left over (a crash), not another download still running.
const PARTIAL_STALE: Duration = Duration::from_secs(60);

/// The partial file, new. One already there that's still being written (another download of the same file, which goes
/// on in the app when the page that asked for it closes) refuses; one left over from a crash is started again.
fn open_partial(partial: &Path) -> Result<fs::File, StorageError> {
    match fs::OpenOptions::new().write(true).create_new(true).open(partial) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            // Asked through the file, not its folder: Windows updates a file's time in its folder only once it's closed.
            let age = fs::File::open(partial)?.metadata()?.modified()?.elapsed().unwrap_or_default();
            if age < PARTIAL_STALE {
                return Err(StorageError::Invalid("This file is already being downloaded.".into()));
            }
            Ok(fs::File::create(partial)?)
        }
        opened => Ok(opened?),
    }
}

/// Where `path` goes inside `root`, its folders made: never outside it (no `..`, no link leading out), never onto a
/// folder.
fn download_target(root: &Path, path: &str) -> Result<PathBuf, StorageError> {
    let outside = || StorageError::Invalid(format!("\"{path}\" isn't a place in the folder."));
    if !safe_path(path) || path.ends_with(PARTIAL) {
        return Err(outside());
    }
    let root = root.canonicalize()?;
    let target = root.join(path);
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else { return Err(outside()) };
    // The deepest folder already there must be inside too, so a link can't make folders elsewhere.
    let existing = parent.ancestors().find(|dir| dir.exists()).ok_or_else(outside)?.canonicalize()?;
    if !existing.starts_with(&root) {
        return Err(outside());
    }
    fs::create_dir_all(parent)?;
    let parent = parent.canonicalize()?;
    if !parent.starts_with(&root) || parent.join(name).is_dir() {
        return Err(outside());
    }
    Ok(parent.join(name))
}

/// Streams `response` into `target` through a file beside it, which only replaces `target` once it is complete. Returns
/// the file's MD5.
fn save_download(mut response: ureq::http::Response<ureq::Body>, target: &Path) -> Result<String, StorageError> {
    use md5::{Digest, Md5};
    let mut partial = target.as_os_str().to_owned();
    partial.push(PARTIAL);
    let partial = PathBuf::from(partial);
    // Before the cleanup below: a partial file another download is writing isn't this one's to remove.
    let mut out = open_partial(&partial)?;
    let result = (|| {
        let mut reader = response.body_mut().with_config().limit(MAX_DOWNLOAD).reader();
        let (mut hasher, mut buf) = (Md5::new(), vec![0u8; 1 << 16]);
        loop {
            let n = reader.read(&mut buf).map_err(|e| StorageError::Io(format!("The download broke off: {e}")))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            io::Write::write_all(&mut out, &buf[..n])?;
        }
        out.sync_all()?;
        drop(out);
        fs::rename(&partial, target)?;
        Ok(format!("{:x}", hasher.finalize()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial); // only a leftover partial file otherwise
    }
    result
}

/// `folders.download`: downloads an https file (from a `net:<host>` the addon names) to `path` in the folder
/// (`folders:write`), making its folders; a file already there is replaced only by a complete download.
#[tauri::command]
pub async fn addon_download_file(app: AppHandle, addon: String, folder: String, path: String, url: String) -> Result<String, StorageError> {
    blocking(move || {
        let found = self::addon(&app, &addon)?;
        require(found, "folders:write")?;
        require_net(found, &url)?;
        let root = find_folder(&granted(&app, &addon)?.1, &folder)?.path.clone();
        let target = download_target(&root, &path)?;
        static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
        // A big book may take a while, but one file 30 minutes at most.
        let agent = AGENT.get_or_init(|| {
            ureq::Agent::config_builder()
                .https_only(true) // a redirect can't take the download to plain http
                .max_redirects(0) // `follow` checks each redirect against the addon's hosts
                .timeout_connect(Some(Duration::from_secs(20)))
                .timeout_recv_response(Some(Duration::from_secs(60)))
                .timeout_recv_body(Some(Duration::from_secs(30 * 60)))
                .build()
                .into()
        });
        save_download(follow(found, &url, |url, _| agent.get(url).call())?, &target)
    })
    .await
}

/// `folders.reveal`: shows the file in the system file manager, selected.
#[tauri::command]
pub async fn addon_reveal_file(app: AppHandle, addon: String, folder: String, path: String) -> Result<(), StorageError> {
    blocking(move || {
        let root = find_folder(&granted(&app, &addon)?.1, &folder)?.path.clone();
        reveal(&revealable(&root, &path)?)
    })
    .await
}

/// The file to reveal: inside the folder only, as a path the file manager reads (without Windows' `\\?\` prefix,
/// which `canonicalize` adds and Explorer doesn't understand).
fn revealable(root: &Path, path: &str) -> Result<PathBuf, StorageError> {
    let full = file_inside(root, path).ok_or_else(|| StorageError::NotFound(format!("\"{path}\" isn't a file in the folder.")))?;
    let text = full.to_string_lossy();
    Ok(match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => PathBuf::from(format!(r"\\{share}")),
        None => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text)),
    })
}

#[cfg(target_os = "windows")]
fn reveal(file: &Path) -> Result<(), StorageError> {
    use std::os::windows::process::CommandExt;
    // Raw, because Explorer wants `/select,"<path>"` as is; a Windows path can't hold a `"`. Its exit code means
    // nothing (1 on success), so only failing to start counts.
    std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", file.display())).status()?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn reveal(file: &Path) -> Result<(), StorageError> {
    std::process::Command::new("open").arg("-R").arg(file).status()?;
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn reveal(_file: &Path) -> Result<(), StorageError> {
    Err(StorageError::Invalid("Showing a file in the file manager isn't supported on this system.".into()))
}

/// `files.saveFile`: the user picks where the bytes go (`name` suggested). False when cancelled.
#[tauri::command]
pub async fn addon_save_file(app: AppHandle, addon: String, name: String, bytes: Vec<u8>) -> Result<bool, StorageError> {
    blocking(move || {
        self::addon(&app, &addon)?;
        let Some(path) = picked_path(dialog(&app).set_file_name(&name).blocking_save_file())? else { return Ok(false) };
        write_atomic_bytes(&path, &bytes)?;
        Ok(true)
    })
    .await
}

// --- Campaigns and links ---------------------------------------------------------------------------------------------

/// One active campaign as an addon sees it.
#[derive(Debug, Serialize)]
pub struct CampaignSummary {
    pub id: String,
    pub name: String,
}

/// `campaigns.list`: the active campaigns, most recently opened first.
#[tauri::command]
pub async fn addon_campaigns(app: AppHandle, addon: String) -> Result<Vec<CampaignSummary>, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "campaigns:read")?;
        let list = crate::commands::campaigns::list(&dirs(&app)?)?;
        Ok(list.campaigns.into_iter().map(|c| CampaignSummary { id: c.id, name: c.name }).collect())
    })
    .await
}

/// What `homebrew.openDraft` opens: a chapter (`rules`) or an entry of a type the Homebrew tab edits.
const DRAFT_KINDS: [&str; 11] = ["rules", "spells", "monsters", "classes", "subclasses", "species", "magic-items", "equipment", "feats", "backgrounds", "conditions"];
/// The largest draft, as JSON.
const MAX_DRAFT: usize = 1024 * 1024;

fn check_draft(kind: &str, draft: &Value) -> Result<(), StorageError> {
    if !DRAFT_KINDS.contains(&kind) {
        return Err(StorageError::Invalid(format!("Homebrew can't open a draft of \"{kind}\".")));
    }
    if !draft.is_object() {
        return Err(StorageError::Invalid("A homebrew draft must be an object.".into()));
    }
    if draft.to_string().len() > MAX_DRAFT {
        return Err(StorageError::Invalid(format!("A homebrew draft can be at most {} MB.", MAX_DRAFT / 1024 / 1024)));
    }
    Ok(())
}

/// `homebrew.openDraft` (and `homebrew.fill`), the app's side: the addon may, and the draft can be opened. The window
/// then opens it in the Homebrew tab's form, where the user picks the book; nothing is saved until they save it there.
#[tauri::command]
pub async fn addon_homebrew_draft(app: AppHandle, addon: String, kind: String, draft: Value) -> Result<(), StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "homebrew")?;
        check_draft(&kind, &draft)
    })
    .await
}

/// `homebrew.setPicture`, the app's side: the addon may, and the picture (the raw body; its book in a header) is kept
/// for that homebrew book as the form's own Picture keeps one. Returns the name to put in the entry's `image`.
#[tauri::command]
pub async fn addon_homebrew_picture(app: AppHandle, request: ipc::Request<'_>) -> Result<String, StorageError> {
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (Some(addon), Some(book)) = (header("addon"), header("book")) else {
        return Err(StorageError::Invalid("A homebrew picture needs its addon and book.".into()));
    };
    let ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(StorageError::Invalid("A homebrew picture needs its bytes as the raw body.".into()));
    };
    let bytes = bytes.clone();
    blocking(move || {
        require(self::addon(&app, &addon)?, "homebrew")?;
        crate::commands::homebrew::keep_picture(&app, &book, &bytes)
    })
    .await
}

/// `world.setPicture`, the app's side: the addon may (`world:write`), and the picture (the raw body; the campaign,
/// `kind`, entry id and `slot` in headers) becomes an NPC's portrait, or is added to a location's images or becomes its
/// map, as one the DM picks. The window adds an image's `name` to the location.
#[tauri::command]
pub async fn addon_set_world_picture(app: AppHandle, request: ipc::Request<'_>) -> Result<crate::commands::world::StoredImage, StorageError> {
    use crate::commands::campaigns::Picture;
    use crate::commands::world::{add_image, set_map, set_portrait, Source, StoredImage};
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (Some(addon), Some(campaign), Some(kind), Some(id), Some(slot)) = (header("addon"), header("campaign"), header("kind"), header("id"), header("slot")) else {
        return Err(StorageError::Invalid("A world picture needs its addon, campaign, kind, id and slot.".into()));
    };
    let ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(StorageError::Invalid("A world picture needs its bytes as the raw body.".into()));
    };
    let bytes = bytes.clone();
    blocking(move || {
        require(self::addon(&app, &addon)?, "world:write")?;
        let dir = active_dir(&dirs(&app)?, &campaign)?;
        let source = Source::Bytes(&bytes);
        let stored = |file: &str, picture: Option<Picture>| {
            picture.map(|picture| StoredImage { name: file.into(), picture }).ok_or_else(|| StorageError::Io("The picture wasn't stored.".into()))
        };
        match (kind.as_str(), slot.as_str()) {
            ("npc", "portrait") => stored("portrait.jpg", set_portrait(&dir, &id, Some(source))?),
            ("location", "map") => stored("map.jpg", set_map(&dir, &id, Some(source))?),
            ("location", "image") => add_image(&dir, &id, source, now_ms()),
            _ => Err(StorageError::Invalid(format!("A {kind} has no \"{slot}\" picture."))),
        }
    })
    .await
}

/// The longest address `ui.openExternal` opens.
const MAX_LINK: usize = 2000;

/// An address `ui.openExternal` may hand to the system: plain `https://`, at most `MAX_LINK` long, and only URL
/// characters (no spaces, quotes or shell characters), so the system's opener reads it as one address. Its host.
fn link_host(url: &str) -> Option<String> {
    const OK: &[u8] = b"-._~:/?#[]@!$&'()*+,;=%";
    let plain = url.len() <= MAX_LINK && url.bytes().all(|b| b.is_ascii_alphanumeric() || OK.contains(&b));
    if plain { https_host(url) } else { None }
}

/// `ui.openExternal`: opens an https address in the system's browser, to a host the manifest names (`links:<host>`).
#[tauri::command]
pub async fn addon_open_external(app: AppHandle, addon: String, url: String) -> Result<(), StorageError> {
    blocking(move || {
        let host = link_host(&url).ok_or_else(|| StorageError::Invalid(format!("\"{}\" isn't a plain https:// address.", shown_url(&url))))?;
        require(self::addon(&app, &addon)?, &format!("links:{host}"))?;
        open_in_browser(&url)
    })
    .await
}

#[cfg(target_os = "windows")]
fn open_in_browser(url: &str) -> Result<(), StorageError> {
    // The URL handler, not `cmd /c start`, so nothing in the address is read by a shell.
    std::process::Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(url).status()?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn open_in_browser(url: &str) -> Result<(), StorageError> {
    std::process::Command::new("open").arg(url).status()?;
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn open_in_browser(_url: &str) -> Result<(), StorageError> {
    Err(StorageError::Invalid("Opening a link isn't supported on this system.".into()))
}

// --- Sign-in (OAuth for desktop apps, RFC 8252) -----------------------------------------------------------------------

/// How long `auth.signIn` waits for the browser to come back.
const SIGN_IN_WAIT: Duration = Duration::from_secs(5 * 60);
/// Where the browser comes back to, on the port the listener got.
const CALLBACK_PATH: &str = "/auth/callback";
const CALLBACK_PAGE: &str = "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>DM's Koldron</title></head>\
    <body style=\"font-family: system-ui, sans-serif; margin: 3rem;\"><p>You can close this tab and go back to DM's Koldron.</p></body></html>";

/// Each addon's waiting sign-in, by number: a newer one or `auth.cancel` takes its place, which stops it.
fn sign_ins() -> std::sync::MutexGuard<'static, BTreeMap<String, u64>> {
    static WAITING: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedIn {
    /// The address the browser came back to, as put in the sign-in URL (the token exchange needs it again).
    redirect_uri: String,
    /// The callback's query.
    params: BTreeMap<String, String>,
}

/// Encodes everything but unreserved characters, for a value in a URL.
fn percent_encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The query of a request for the callback (`GET /auth/callback?… HTTP/1.1`); `None` for any other request.
fn callback_query(head: &str) -> Option<BTreeMap<String, String>> {
    let mut parts = head.lines().next()?.split(' ');
    let (method, target) = (parts.next()?, parts.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if method != "GET" || path != CALLBACK_PATH {
        return None;
    }
    let pairs = query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, "")));
    Some(pairs.map(|(k, v)| (percent_decode(k, true), percent_decode(v, true))).collect())
}

/// Reads a request's head from the browser and answers it: the closing page for the callback, else 404.
fn answer_browser(mut stream: std::net::TcpStream) -> Option<BTreeMap<String, String>> {
    use std::io::Write;
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let (mut head, mut buffer) = (Vec::new(), [0u8; 4096]);
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 16 * 1024 {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&buffer[..n]),
        }
    }
    let query = callback_query(&String::from_utf8_lossy(&head));
    let (status, page) = if query.is_some() { ("200 OK", CALLBACK_PAGE) } else { ("404 Not Found", "") };
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
    query
}

/// `auth.signIn` (`auth`, plus `links:<host>` for the URL's host): listens on a free port of 127.0.0.1, puts the
/// callback's address where the URL says `{redirect_uri}` (URL-encoded), opens the URL in the system's browser and
/// waits for the browser to come back (at most 5 minutes). Checking what comes back is the addon's job.
#[tauri::command]
pub async fn addon_auth_sign_in(app: AppHandle, addon: String, url: String) -> Result<SignedIn, StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "auth")?;
        if !url.contains("{redirect_uri}") {
            return Err(StorageError::Invalid("auth.signIn needs {redirect_uri} in the address.".into()));
        }
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let redirect_uri = format!("http://127.0.0.1:{}{CALLBACK_PATH}", listener.local_addr()?.port());
        let url = url.replace("{redirect_uri}", &percent_encode(&redirect_uri));
        let host = link_host(&url).ok_or_else(|| StorageError::Invalid(format!("\"{}\" isn't a plain https:// address.", shown_url(&url))))?;
        require(self::addon(&app, &addon)?, &format!("links:{host}"))?;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let mine = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        sign_ins().insert(addon.clone(), mine);
        let result = (|| {
            open_in_browser(&url)?;
            let until = std::time::Instant::now() + SIGN_IN_WAIT;
            loop {
                if sign_ins().get(&addon) != Some(&mine) {
                    return Err(StorageError::Invalid("Sign-in was cancelled.".into()));
                }
                if std::time::Instant::now() > until {
                    return Err(StorageError::Invalid("Sign-in took too long. Try again.".into()));
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        if let Some(params) = answer_browser(stream) {
                            return Ok(SignedIn { redirect_uri: redirect_uri.clone(), params });
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                    Err(e) => return Err(e.into()),
                }
            }
        })();
        let mut waiting = sign_ins();
        if waiting.get(&addon) == Some(&mine) {
            waiting.remove(&addon);
        }
        result
    })
    .await
}

/// `auth.cancel` (`auth`): stops the addon's waiting `auth.signIn`, if any.
#[tauri::command]
pub async fn addon_auth_cancel(app: AppHandle, addon: String) -> Result<(), StorageError> {
    blocking(move || {
        require(self::addon(&app, &addon)?, "auth")?;
        sign_ins().remove(&addon);
        Ok(())
    })
    .await
}

// --- Requests between addons -----------------------------------------------------------------------------------------

/// An addon may ask itself, and another addon with `addons:<id>`.
fn require_request(from: &Addon, target: &str) -> Result<(), StorageError> {
    if from.manifest.id == target { Ok(()) } else { require(from, &format!("addons:{target}")) }
}

/// `addons.request`: whether `addon` may send a request to `target`, and whether that one can answer it (it's loaded
/// and has a background page). The window then hands the message over.
#[tauri::command]
pub async fn addon_check_request(app: AppHandle, addon: String, target: String) -> Result<(), StorageError> {
    blocking(move || {
        require_request(self::addon(&app, &addon)?, &target)?;
        let to = self::addon(&app, &target).map_err(|_| StorageError::NotFound(format!("\"{target}\" is not installed.")))?;
        if to.manifest.background.is_none() {
            return Err(StorageError::Invalid(format!("{} has no background page.", to.manifest.name)));
        }
        Ok(())
    })
    .await
}

/// The addon pages' own policy: scripts, styles and images from the addon scheme only; no network (`net.fetch` is the
/// way out), no frames, no forms.
const ADDON_CSP: &str = "default-src 'none'; \
    script-src koldron-addon: http://koldron-addon.localhost 'wasm-unsafe-eval'; \
    style-src koldron-addon: http://koldron-addon.localhost 'unsafe-inline'; \
    img-src koldron-addon: http://koldron-addon.localhost data: blob:; \
    font-src koldron-addon: http://koldron-addon.localhost data:; \
    connect-src koldron-addon: http://koldron-addon.localhost; \
    worker-src koldron-addon: http://koldron-addon.localhost blob:; \
    frame-src 'none'; form-action 'none'; base-uri 'none'";

/// The app's tokens and element styles, for addon pages to share the app's look (`/_koldron/koldron.css`).
// settings.css is shared with the app, so it is wrapped in the same layer here.
const KOLDRON_CSS: &str = concat!(
    include_str!("../../../src/lib/styles/tokens.css"),
    "\n",
    include_str!("../../../src/lib/styles/addon.css"),
    "\n@layer koldron {\n",
    include_str!("../../../src/lib/styles/settings.css"),
    "}\n"
);

/// Answers `koldron-addon://localhost/<addon id>/<file>` with that file from the addon's folder, and
/// `/_koldron/koldron.css` with the app's stylesheet for addons (`_` is in no addon id).
pub fn serve(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let answer = || -> Result<(Vec<u8>, &'static str), StatusCode> {
        if request.method() != "GET" {
            return Err(StatusCode::METHOD_NOT_ALLOWED);
        }
        if request.uri().path() == "/_koldron/koldron.css" {
            return Ok((KOLDRON_CSS.as_bytes().to_vec(), content_type("koldron.css")));
        }
        let (id, file) = request.uri().path().trim_start_matches('/').split_once('/').ok_or(StatusCode::NOT_FOUND)?;
        let found = addon(app, id).map_err(|_| StatusCode::NOT_FOUND)?;
        read_inside(&found.folder, file).map(|bytes| (bytes, content_type(file)))
    };
    let response = Response::builder()
        .header(header::CONTENT_SECURITY_POLICY, ADDON_CSP)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // The frames have an opaque origin (no allow-same-origin), so module scripts and workers need this.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    match answer() {
        Ok((bytes, kind)) => response.header(header::CONTENT_TYPE, kind).body(bytes),
        Err(status) => response.status(status).body(Vec::new()),
    }
    .expect("static headers are valid")
}

/// The file at `path` inside `folder`, never outside it (no `..`, no link leading out).
// shortcut: no percent-decoding, so addon file names are plain ASCII without spaces; decode here if one needs more.
fn read_inside(folder: &Path, path: &str) -> Result<Vec<u8>, StatusCode> {
    fs::read(file_inside(folder, path).ok_or(StatusCode::NOT_FOUND)?).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// The file at `path` inside `folder`, if it is one there (no `..`, no link leading out).
fn file_inside(folder: &Path, path: &str) -> Option<PathBuf> {
    if !safe_path(path) {
        return None;
    }
    let root = folder.canonicalize().ok()?;
    let file = root.join(path).canonicalize().ok()?;
    (file.starts_with(&root) && file.is_file()).then_some(file)
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

// ---- Installing an addon from a .zip (Settings → Addons): the main window's calls, not an addon's. ---------------

/// One install at a time: they share the staging folder.
static ADDON_INSTALL: Mutex<()> = Mutex::new(());

fn lock_install() -> std::sync::MutexGuard<'static, ()> {
    ADDON_INSTALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Where a picked .zip is unzipped until it's installed or discarded.
pub(crate) fn staging_dir(app: &AppHandle) -> Result<PathBuf, StorageError> {
    Ok(data_dir(app)?.join("addon-staging"))
}

/// Unzips into `dest`: only paths inside it, no links, at most `MAX_FILES` files and `limit` bytes unzipped.
fn unzip(zip: impl Read + Seek, dest: &Path, limit: u64) -> Result<(), StorageError> {
    let unreadable = |e: zip::result::ZipError| StorageError::Invalid(format!("Not a readable .zip file: {e}"));
    let mut archive = zip::ZipArchive::new(zip).map_err(unreadable)?;
    if archive.len() > MAX_FILES {
        return Err(StorageError::Invalid(format!("The .zip has more than {MAX_FILES} files.")));
    }
    let mut left = limit;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(unreadable)?;
        let path = entry.enclosed_name().filter(|_| !entry.is_symlink());
        let Some(path) = path else { return Err(StorageError::Invalid(format!("\"{}\" points outside the addon.", entry.name().unwrap_or_default()))) };
        if path.as_os_str().is_empty() {
            continue; // "." or "./": the folder itself
        }
        let target = dest.join(path);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        // Counted while unzipping: the sizes a .zip states can lie.
        let written = io::copy(&mut (&mut entry).take(left + 1), &mut fs::File::create(&target)?)?;
        if written > left {
            return Err(StorageError::Invalid(format!("The addon is larger than {} MB unzipped.", limit / 1024 / 1024)));
        }
        left -= written;
    }
    Ok(())
}

/// The unzipped addon's folder: the .zip's top level, or the one folder in it with a manifest (a zipped folder).
fn addon_root(dir: &Path) -> Result<PathBuf, StorageError> {
    if dir.join(MANIFEST).is_file() {
        return Ok(dir.to_path_buf());
    }
    let mut found = fs::read_dir(dir)?.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.join(MANIFEST).is_file());
    match (found.next(), found.next()) {
        (Some(root), None) => Ok(root),
        _ => Err(StorageError::Invalid(format!("The .zip has no {MANIFEST} at its top or in one folder."))),
    }
}

fn checked(root: &Path) -> Result<Manifest, StorageError> {
    read_new(root).map_err(|errors| StorageError::Invalid(format!("This addon can't be installed. {}", capped(&errors).join(" "))))
}

fn discard(staging: &Path) -> Result<(), StorageError> {
    match fs::remove_dir_all(staging) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Where a staged addon waits: one folder per id, so several can wait for Save at once.
fn slot(staging: &Path, id: &str) -> PathBuf {
    staging.join("ready").join(id)
}

/// Unzips `zip` and checks the addon in it, then puts it in its slot (replacing one waiting with that id).
/// `expected`: the id it must have (an update). Only its own subfolders are cleared, so a leftover of an uninstall
/// that's still locked can't block an install.
fn stage(zip: &Path, staging: &Path, expected: Option<&str>) -> Result<Manifest, StorageError> {
    let unzipped = staging.join("unzipped");
    discard(&unzipped)?;
    fs::create_dir_all(&unzipped)?;
    let result = unzip(fs::File::open(zip)?, &unzipped, MAX_BYTES).and_then(|()| checked(&addon_root(&unzipped)?)).and_then(|manifest| {
        if let Some(id) = expected.filter(|id| *id != manifest.id) {
            return Err(StorageError::Invalid(format!("The update is the addon \"{}\", not \"{id}\".", manifest.id)));
        }
        let slot = slot(staging, &manifest.id);
        discard(&slot)?;
        fs::create_dir_all(staging.join("ready"))?;
        fs::rename(&unzipped, &slot)?;
        Ok(manifest)
    });
    if result.is_err() {
        let _ = discard(&unzipped);
    }
    result
}

/// Windows refuses to move a folder another program has open (an editor, File Explorer): say that, not "os error 5".
fn move_addon_folder(from: &Path, to: &Path) -> Result<(), StorageError> {
    fs::rename(from, to).map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied => StorageError::Io(
            "Another program has the addon's folder open, such as an editor or File Explorer. Close it there and try again.".into(),
        ),
        _ => e.into(),
    })
}

/// Moves the addon staged as `id` to `addons/<id>`, replacing the installed one; on failure the old one is put back.
/// Its saved data (`addon-data/<id>/`) is never touched.
fn install(staging: &Path, addons: &Path, id: &str) -> Result<(), StorageError> {
    crate::storage::check_id(id, "addon")?;
    let slot = slot(staging, id);
    let root = addon_root(&slot)?;
    if checked(&root)?.id != id {
        return Err(StorageError::Invalid(format!("The staged addon isn't \"{id}\".")));
    }
    let target = addons.join(id);
    let old = staging.join("old");
    let _ = fs::remove_dir_all(&old);
    fs::create_dir_all(addons)?;
    let replacing = target.exists();
    if replacing {
        move_addon_folder(&target, &old)?;
    }
    if let Err(e) = fs::rename(&root, &target) {
        if replacing {
            let _ = fs::rename(&old, &target);
        }
        return Err(e.into());
    }
    let _ = discard(&slot);
    let _ = discard(&old);
    Ok(())
}

/// What the user confirms before an install.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedAddon {
    pub id: String,
    pub name: String,
    pub version: String,
    pub permissions: Vec<String>,
    /// The version of the addon with this id that it replaces ("" when that one's manifest can't be read); `None`
    /// when there's none.
    pub replaces: Option<String>,
    /// Its permissions the addon it replaces didn't have (all of them when that one's manifest can't be read).
    pub added: Vec<String>,
}

/// Unzips and checks an addon's .zip, waiting for `install_staged_addon`. `expected`: the id it must have (an update).
pub(crate) fn stage_zip(app: &AppHandle, zip: &Path, expected: Option<&str>) -> Result<StagedAddon, StorageError> {
    let _lock = lock_install();
    let manifest = stage(zip, &staging_dir(app)?, expected)?;
    let current = data_dir(app)?.join("addons").join(&manifest.id);
    let old = current.is_dir().then(|| serde_json::from_str::<Value>(&fs::read_to_string(current.join(MANIFEST)).unwrap_or_default()).unwrap_or_default());
    let replaces = old.as_ref().map(|v| v["version"].as_str().unwrap_or_default().to_string());
    let added = old.as_ref().map(|v| added_permissions(v, &manifest.permissions)).unwrap_or_default();
    Ok(StagedAddon { id: manifest.id, name: manifest.name, version: manifest.version, permissions: manifest.permissions, replaces, added })
}

/// The permissions in `new` that the replaced addon's manifest (`old`, as JSON) doesn't have.
fn added_permissions(old: &Value, new: &[String]) -> Vec<String> {
    let had = |p: &str| old["permissions"].as_array().is_some_and(|list| list.iter().any(|q| q.as_str() == Some(p)));
    new.iter().filter(|p| !had(p)).cloned().collect()
}

/// The user picks an addon's .zip; it's unzipped and checked, waiting for `install_staged_addon`. `None`: cancelled.
#[tauri::command]
pub async fn stage_addon(app: AppHandle) -> Result<Option<StagedAddon>, StorageError> {
    blocking(move || {
        let Some(zip) = picked_path(dialog(&app).add_filter("Addon", &["zip"]).blocking_pick_file())? else { return Ok(None) };
        stage_zip(&app, &zip, None).map(Some)
    })
    .await
}

/// Installs the addon staged as `id`; it loads on the next start.
#[tauri::command]
pub async fn install_staged_addon(app: AppHandle, id: String) -> Result<(), StorageError> {
    blocking(move || {
        let _lock = lock_install();
        install(&staging_dir(&app)?, &data_dir(&app)?.join("addons"), &id)
    })
    .await
}

/// Throws away the addon staged as `id`, or every staged one without an id.
#[tauri::command]
pub async fn discard_staged_addon(app: AppHandle, id: Option<String>) -> Result<(), StorageError> {
    blocking(move || {
        let _lock = lock_install();
        let staging = staging_dir(&app)?;
        match id {
            Some(id) => {
                crate::storage::check_id(&id, "addon")?;
                discard(&slot(&staging, &id))
            }
            None => discard(&staging),
        }
    })
    .await
}

fn installed_folder(data: &Path, id: &str) -> Result<PathBuf, StorageError> {
    crate::storage::check_id(id, "addon")?;
    let folder = data.join("addons").join(id);
    if folder.is_dir() { Ok(folder) } else { Err(StorageError::NotFound(format!("No addon \"{id}\" is installed."))) }
}

/// Enables or disables an installed addon; it takes effect on the next start.
#[tauri::command]
pub async fn set_addon_enabled(app: AppHandle, id: String, enabled: bool) -> Result<(), StorageError> {
    blocking(move || {
        let data = data_dir(&app)?;
        installed_folder(&data, &id)?;
        let _lock = lock_install();
        set_disabled(&data, &id, !enabled)
    })
    .await
}

/// Removes `addons/<id>`: moved aside in one step (the step that can fail on a locked file, so it goes first and
/// nothing else is touched if it does), then deleted. With `delete_data`, each of its secrets (`delete_secret`) and
/// `addon-data/<id>/` go too. Packs it installed stay.
fn uninstall(
    data: &Path,
    staging: &Path,
    id: &str,
    delete_data: bool,
    delete_secret: impl Fn(&str) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let folder = installed_folder(data, id)?;
    fs::create_dir_all(staging)?;
    let aside = staging.join(format!("removed-{id}"));
    let _ = fs::remove_dir_all(&aside);
    move_addon_folder(&folder, &aside)?;
    let _ = fs::remove_dir_all(&aside); // what's left is cleared when Settings → Addons opens
    set_disabled(data, id, false)?;
    if delete_data {
        for name in read_list(&secret_names_file(data, id))? {
            delete_secret(&name)?;
        }
        discard(&data.join("addon-data").join(id))?;
    }
    Ok(())
}

/// Uninstalls an addon; its pages and calls stop at once. `delete_data`: its saved data and its secrets go too.
#[tauri::command]
pub async fn uninstall_addon(app: AppHandle, id: String, delete_data: bool) -> Result<(), StorageError> {
    blocking(move || {
        let data = data_dir(&app)?;
        installed_folder(&data, &id)?;
        let _lock = lock_install();
        uninstall(&data, &staging_dir(&app)?, &id, delete_data, |name| match keychain_entry(&app, &id, name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(keychain_error(&e)),
        })?;
        search::changed(); // its entries leave global search
        Ok(())
    })
    .await
}

/// Addons are read once per run, so a change needs a restart.
#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_read_whole_with_what_belongs_to_it() {
        let (packs, _) = packs::load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs")).unwrap();
        let on: Vec<_> = packs.iter().collect();
        let ankheg = read_entry(&on, "monsters", "srd", "ankheg").unwrap();
        assert!(ankheg.entry["actions"].is_array() && ankheg.source == "SRD 5.2.1");
        assert!(!read_entry(&on, "classes", "srd", "wizard").unwrap().related.is_empty());
        assert_eq!(read_entry(&on, "rule-sections", "srd", "proficiency").unwrap().entry["name"], "Proficiency");
        for (kind, index) in [("rule-sections", "nope"), ("monsters", "nope"), ("levels", "wizard-1")] {
            assert!(read_entry(&on, kind, "srd", index).is_err(), "{kind}/{index}");
        }
        assert!(read_entry(&[], "rule-sections", "srd", "proficiency").is_err());
    }

    #[test]
    fn a_campaign_is_read_without_paths_on_the_computer() {
        let mut world = serde_json::json!({ "npcs": [{ "name": "Ada", "portrait": { "path": "C:/x.png" } }], "locations": [{ "name": "Mill", "map": { "path": "C:/m.png" }, "images": ["1.png"], "pictures": [{ "path": "C:/1.png" }], "pins": [{ "title": "Door" }] }] });
        without_pictures(&mut world);
        assert_eq!(world, serde_json::json!({ "npcs": [{ "name": "Ada" }], "locations": [{ "name": "Mill", "pins": [{ "title": "Door" }] }] }));
    }

    #[test]
    fn reading_a_campaign_leaves_a_picture_that_isn_t_saved_yet() {
        let dir = temp_dir("read-campaign");
        fs::write(dir.join(world::FILE), r#"{ "version": 1, "locations": [{ "id": "mill", "name": "Mill" }] }"#).unwrap();
        let added = dir.join("locations").join("mill").join("new.jpg");
        fs::create_dir_all(added.parent().unwrap()).unwrap();
        fs::write(&added, b"x").unwrap();
        assert_eq!(read_campaign(&dir, "world").unwrap()["locations"][0]["name"], "Mill");
        assert!(added.exists());
        for what in ["characters", "encounters", "sessions"] {
            assert_eq!(read_campaign(&dir, what).unwrap(), serde_json::json!([]), "{what}");
        }
        assert!(read_campaign(&dir, "secrets").is_err());
        assert_eq!([campaign_permission(true), campaign_permission(false)], ["campaign:read", "campaigns:content"]);
    }

    #[test]
    fn a_homebrew_draft_is_a_known_kind_and_an_object_of_limited_size() {
        assert!(check_draft("monsters", &serde_json::json!({ "name": "Owlbear" })).is_ok());
        assert!(check_draft("rules", &serde_json::json!({})).is_ok());
        assert!(check_draft("rule-sections", &serde_json::json!({})).is_err());
        assert!(check_draft("monsters", &serde_json::json!(["x"])).is_err());
        assert!(check_draft("monsters", &serde_json::json!({ "desc": "x".repeat(MAX_DRAFT) })).is_err());
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("koldron-addon-runtime-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn declared_settings_fill_defaults_and_save_only_what_their_fields_take() {
        let data = temp_dir("declared-settings");
        let m: Manifest = serde_json::from_value(serde_json::json!({
            "api": 1, "id": "lore", "name": "Lore", "version": "1.0.0", "license": "MIT", "permissions": ["secrets"],
            "settings": { "section": "integrations", "groups": [{ "label": "Connection", "fields": [
                { "id": "on", "type": "switch", "label": "On" },
                { "id": "mode", "type": "choice", "label": "Mode", "options": [{ "value": "a", "label": "A" }, { "value": "b", "label": "B" }], "default": "b" },
                { "id": "limit", "type": "number", "label": "Limit", "min": 1, "max": 10 },
                { "id": "key", "type": "secret", "label": "Key" },
                { "id": "test", "type": "button", "label": "Test" }
            ] }] }
        }))
        .unwrap();
        let values = settings_values(&data, &m).unwrap();
        assert_eq!(Value::Object(values), serde_json::json!({ "on": false, "mode": "b", "limit": 1.0 }));
        save_settings(&data, &m, serde_json::json!({ "on": true, "limit": 7 }).as_object().unwrap().clone()).unwrap();
        for bad in [r#"{ "limit": 11 }"#, r#"{ "mode": "c" }"#, r#"{ "key": "x" }"#, r#"{ "test": true }"#, r#"{ "other": 1, "on": false }"#] {
            assert!(save_settings(&data, &m, serde_json::from_str(bad).unwrap()).is_err(), "{bad}");
        }
        assert_eq!(Value::Object(settings_values(&data, &m).unwrap()), serde_json::json!({ "on": true, "mode": "b", "limit": 7 }));
        // A value the field no longer takes counts as not saved.
        fs::write(settings_file(&data, "lore"), r#"{ "on": "yes", "limit": 7, "gone": 1 }"#).unwrap();
        assert_eq!(settings_values(&data, &m).unwrap()["on"], false);
    }

    #[test]
    fn campaign_visibility_reads_what_was_saved_and_nothing_from_a_damaged_file() {
        let data = temp_dir("campaign-visibility");
        assert!(campaign_visibility(&data, "lore").is_empty());
        let file = data.join("addon-data/lore/campaign.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, r#"{"c1":true,"c2":false}"#).unwrap();
        assert_eq!(campaign_visibility(&data, "lore"), BTreeMap::from([("c1".to_string(), true), ("c2".to_string(), false)]));
        fs::write(&file, "{ not json").unwrap();
        assert!(campaign_visibility(&data, "lore").is_empty());
    }

    #[test]
    fn links_are_plain_https_addresses_only() {
        assert_eq!(link_host("https://app.example.com/a/b?c=1&d=%20#e").as_deref(), Some("app.example.com"));
        let long = format!("https://a.com/{}", "x".repeat(MAX_LINK));
        for bad in ["http://a.com/", "https://a.com/x y", "https://a.com/\"&calc", "https://a.com/^x", "https://a.com/<x>", r"https://a.com/x\y", "https://user@a.com/", long.as_str()] {
            assert_eq!(link_host(bad), None, "{bad}");
        }
    }

    #[test]
    fn serves_files_inside_the_addon_folder_only() {
        let dir = temp_dir("serve");
        let folder = dir.join("addon");
        fs::create_dir_all(folder.join("ui")).unwrap();
        fs::write(folder.join("ui/page.html"), "<p>hi</p>").unwrap();
        fs::write(dir.join("secret.txt"), "no").unwrap();
        assert_eq!(read_inside(&folder, "ui/page.html").unwrap(), b"<p>hi</p>");
        for bad in ["../secret.txt", "ui/../../secret.txt", "", "ui", "missing.js", "/etc/hosts"] {
            assert_eq!(read_inside(&folder, bad), Err(StatusCode::NOT_FOUND), "{bad}");
        }
        assert_eq!(content_type("ui/page.HTML"), "text/html; charset=utf-8");
        assert_eq!(content_type("data"), "application/octet-stream");
    }

    #[test]
    fn an_opened_file_is_read_only_by_its_addon_and_within_the_limit() {
        let dir = temp_dir("opened");
        fs::write(dir.join("a.bin"), b"0123456789").unwrap();
        let mut list = Vec::new();
        let id = remember_opened(&mut list, "importer", dir.join("a.bin"));
        let path = opened_path(&list, "importer", &id).unwrap();
        assert_eq!(read_range(&path, 2, 3).unwrap(), b"234");
        assert_eq!(read_range(&path, 8, 100).unwrap(), b"89", "fewer at the end");
        assert!(matches!(opened_path(&list, "other", &id), Err(StorageError::NotFound(_))), "another addon's id");
        assert!(matches!(opened_path(&list, "importer", "nope"), Err(StorageError::NotFound(_))), "an unknown id");
        assert!(matches!(read_range(&path, 0, MAX_READ + 1), Err(StorageError::Invalid(_))));
        assert!(read_range(&path, 0, MAX_READ).is_ok());
        // Each addon keeps at most MAX_OPENED; the oldest go first.
        for _ in 0..MAX_OPENED {
            remember_opened(&mut list, "importer", dir.join("a.bin"));
        }
        assert_eq!(list.len(), MAX_OPENED);
        assert!(opened_path(&list, "importer", &id).is_err());
    }

    #[test]
    fn put_images_takes_plain_image_paths_within_limits_for_its_own_packs_only() {
        for ok in ["a.png", "bestiary/MM/Aboleth.webp", "x/y.jpg", "c d.jpeg"] {
            assert!(image_path_ok(ok), "{ok}");
        }
        for bad in ["", "../a.png", "/a.png", "a/../../b.png", "a.PNG", "a.gif", "a.svg", r"C:\a.png", r"a\b.png", "é.png", "a\n.png"] {
            assert!(!image_path_ok(bad), "{bad}");
        }
        let file = |path: &str, size| ImageFile { path: path.into(), size };
        assert!(check_images(&[file("a.png", 3), file("b.webp", 2)], 5).is_ok());
        assert!(check_images(&[file("a.png", 3)], 4).is_err(), "sizes must add up");
        assert!(check_images(&[file("a.png", MAX_IMAGE + 1)], (MAX_IMAGE + 1) as usize).is_err());
        let many: Vec<_> = (0..=MAX_IMAGES).map(|i| file(&format!("{i}.png"), 0)).collect();
        assert!(check_images(&many, 0).is_err());
        assert!(check_images(&many[..MAX_IMAGES], 0).is_ok());
        let big: Vec<_> = (0..6).map(|i| file(&format!("{i}.png"), MAX_IMAGE)).collect();
        assert!(check_images(&big, (6 * MAX_IMAGE) as usize).is_err(), "over MAX_BATCH together");

        let installed = temp_dir("owner");
        fs::create_dir_all(installed.join("mine")).unwrap();
        fs::write(installed.join("mine").join(PACK_OWNER), "importer").unwrap();
        fs::create_dir_all(installed.join("bundled-copy")).unwrap();
        assert!(installed_by(&installed, "mine", "importer"));
        assert!(!installed_by(&installed, "mine", "other"));
        assert!(!installed_by(&installed, "bundled-copy", "importer"), "no owner: by hand or bundled");
        assert!(!installed_by(&installed, "../mine", "importer"));
        assert!(!foreign_pack(&installed, "mine", "importer"), "its own: replaced");
        assert!(!foreign_pack(&installed, "not-yet", "importer"), "a first install");
        assert!(foreign_pack(&installed, "mine", "other"), "another addon's");
        assert!(foreign_pack(&installed, "bundled-copy", "importer"), "no owner: Update rules or by hand");
        assert!(!foreign_pack(&installed, "My Pack", "importer"), "an invalid id: left to the validation");
        assert!(may_show_progress(&installed, "mine", "importer"));
        assert!(may_show_progress(&installed, "not-yet", "importer"), "a first import");
        assert!(!may_show_progress(&installed, "mine", "other"));
        assert!(!may_show_progress(&installed, "bundled-copy", "importer"));
        assert!(!may_show_progress(&installed, "../mine", "importer"));
    }

    #[test]
    fn a_folder_scans_every_file_and_reads_only_inside() {
        let dir = temp_dir("granted");
        let lib = dir.join("lib");
        fs::create_dir_all(lib.join("sub")).unwrap();
        for f in ["a.md", "sub/b.json", "notes.txt"] {
            fs::write(lib.join(f), "x").unwrap();
        }
        fs::write(dir.join("outside.txt"), "x").unwrap();
        let found: Vec<_> = scan(&lib).unwrap().into_iter().map(|f| f.path).collect();
        assert_eq!(found, ["a.md", "notes.txt", "sub/b.json"]);
        assert!(file_inside(&lib, "sub/b.json").is_some());
        for bad in ["../outside.txt", "sub", "", "/a.md", "missing.md"] {
            assert!(file_inside(&lib, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn downloads_land_inside_the_folder_only_and_hash_their_bytes() {
        let dir = temp_dir("download");
        let lib = dir.join("lib");
        fs::create_dir_all(lib.join("taken")).unwrap();
        let target = download_target(&lib, "Pub/Book/book.pdf").unwrap();
        assert!(target.ends_with("book.pdf") && target.parent().unwrap().is_dir());
        // One download per partial file: a fresh one is another download still running, an old one is left over.
        let partial = lib.join("busy.pdf.download");
        drop(open_partial(&partial).unwrap());
        assert!(open_partial(&partial).is_err());
        fs::File::options().write(true).open(&partial).unwrap().set_modified(std::time::SystemTime::now() - PARTIAL_STALE * 2).unwrap();
        assert!(open_partial(&partial).is_ok());
        for bad in ["../out.pdf", "Pub/../../out.pdf", "", "/abs.pdf", "taken", "x.pdf.download"] {
            assert!(download_target(&lib, bad).is_err(), "{bad}");
        }
        fs::write(&target, "hello").unwrap();
        assert_eq!(md5_of(&target).unwrap(), "5d41402abc4b2a76b9719d911017c592");
    }

    #[test]
    fn search_entries_need_an_id_and_a_name_and_stay_within_limits() {
        let ok = SearchEntry { id: "a".into(), name: "Name".into(), tags: vec!["t".into()], summary: String::new(), text: String::new(), state: None, campaign: Some("c1".into()) };
        assert!(check_search_entries(std::slice::from_ref(&ok)).is_ok());
        for bad in [
            SearchEntry { id: String::new(), ..ok.clone() },
            SearchEntry { name: " ".into(), ..ok.clone() },
            SearchEntry { text: "x".repeat(20_001), ..ok.clone() },
            SearchEntry { state: Some("x".repeat(2_001)), ..ok.clone() },
            SearchEntry { campaign: Some("../c1".into()), ..ok.clone() },
        ] {
            assert!(check_search_entries(&[bad]).is_err());
        }
        // Counted in characters: 20,000 accented letters (40,000 bytes) fit.
        assert!(check_search_entries(&[SearchEntry { text: "é".repeat(20_000), ..ok.clone() }]).is_ok());
        assert!(check_search_entries(&vec![ok.clone(); MAX_SEARCH_ENTRIES + 1]).is_err());
        // Each within its limits, but too much together.
        let long = SearchEntry { text: "x".repeat(20_000), ..ok };
        assert!(check_search_entries(&vec![long; MAX_SEARCH_BYTES / 20_000 + 1]).is_err());
    }

    #[test]
    fn redirects_resolve_against_the_address_they_came_from() {
        let from = "https://a.example/books/one?key=1";
        assert_eq!(redirect_target(from, "https://b.example/x"), "https://b.example/x");
        assert_eq!(redirect_target(from, "http://b.example/x"), "http://b.example/x"); // refused later by require_net
        assert_eq!(redirect_target(from, "//b.example/x"), "https://b.example/x");
        assert_eq!(redirect_target(from, "/x?y=1"), "https://a.example/x?y=1");
        assert_eq!(redirect_target(from, "two"), "https://a.example/books/two");
        assert_eq!(redirect_target("https://a.example", "two"), "https://a.example/two");
        assert_eq!(redirect_target("https://a.example?q=a/b", "two"), "https://a.example/two");
        assert_eq!(redirect_target(from, "two?u=https://c.example"), "https://a.example/books/two?u=https://c.example");
    }

    #[test]
    fn fetch_sends_plain_headers_only_and_hides_queries() {
        let ok = |name: &str, value: &str| check_headers(&[(name.to_string(), value.to_string())]).is_ok();
        assert!(ok("Authorization", "abc.def") && ok("X-Api_Key", "1 2"));
        for (name, value) in [("Host", "x"), ("cookie", "a=b"), ("Bad Name", "x"), ("", "x"), ("X", "a\r\nInjected: 1")] {
            assert!(!ok(name, value), "{name}");
        }
        let many: Vec<_> = (0..=MAX_HEADERS).map(|i| (format!("X-{i}"), "v".to_string())).collect();
        assert!(check_headers(&many).is_err());
        assert_eq!(shown_url("https://api.x.com/auth?key=secret#a"), "https://api.x.com/auth");
    }

    #[test]
    fn fetch_sends_a_body_only_with_post_and_within_the_limit() {
        assert!(!fetch_is_post(None, 0).unwrap() && fetch_is_post(Some("POST"), 0).unwrap() && fetch_is_post(Some("POST"), MAX_SEND).unwrap());
        assert!(fetch_is_post(Some("GET"), 1).is_err() && fetch_is_post(Some("POST"), MAX_SEND + 1).is_err() && fetch_is_post(Some("PUT"), 0).is_err());
    }

    #[test]
    fn the_callback_hands_over_its_decoded_query_and_nothing_else() {
        let query = callback_query("GET /auth/callback?code=a%2Fb+c&state=x&empty HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        assert_eq!((query["code"].as_str(), query["state"].as_str(), query["empty"].as_str()), ("a/b c", "x", ""));
        assert!(callback_query("GET /auth/callback HTTP/1.1\r\n").unwrap().is_empty());
        for other in ["GET /favicon.ico HTTP/1.1", "POST /auth/callback?code=a HTTP/1.1", "GET /auth/callbackx?code=a HTTP/1.1", ""] {
            assert_eq!(callback_query(other), None, "{other}");
        }
        assert_eq!(percent_encode("http://127.0.0.1:5/a b"), "http%3A%2F%2F127.0.0.1%3A5%2Fa%20b");
        assert_eq!(percent_decode("%7B%22a%22%3A1%7D%zz%4", false), "{\"a\":1}%zz%4");
        assert_eq!(percent_decode("a+b", false), "a+b");
    }

    #[test]
    fn the_browser_gets_the_closing_page_only_for_the_callback() {
        use std::io::Write;
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        for (request, query) in [("GET /favicon.ico HTTP/1.1\r\n\r\n", None), ("GET /auth/callback?code=x HTTP/1.1\r\nHost: a\r\n\r\n", Some("x"))] {
            let mut browser = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            browser.write_all(request.as_bytes()).unwrap();
            let got = answer_browser(listener.accept().unwrap().0);
            assert_eq!(got.as_ref().map(|q| q["code"].as_str()), query);
            let mut reply = String::new();
            browser.read_to_string(&mut reply).unwrap();
            assert!(reply.starts_with(if query.is_some() { "HTTP/1.1 200" } else { "HTTP/1.1 404" }) && reply.contains("close this tab") == query.is_some(), "{reply}");
        }
    }

    #[test]
    fn an_addon_asks_itself_or_an_addon_it_names() {
        let mut m: Manifest = serde_json::from_value(serde_json::json!({ "api": 1, "id": "asker", "name": "Asker", "version": "1", "license": "MIT", "permissions": ["addons:helper"] })).unwrap();
        let asker = Addon { manifest: m.clone(), folder: PathBuf::new() };
        assert!(require_request(&asker, "asker").is_ok() && require_request(&asker, "helper").is_ok());
        assert!(require_request(&asker, "other").is_err());
        m.permissions.clear();
        assert!(require_request(&Addon { manifest: m, folder: PathBuf::new() }, "helper").is_err());
    }

    #[test]
    fn stored_file_names_are_plain_names_only() {
        let longest = "x".repeat(200);
        for good in ["a", "notes.json", "Cover_01-b.png", "a.b.c", "console", "com10", longest.as_str()] {
            assert!(stored_name_ok(good), "{good}");
        }
        let long = "x".repeat(201);
        for bad in ["", ".hidden", "..", "../x", "a/b", r"a\b", "c:x", "a b", "é", "a.", "x.tmp", "x.TMP", "CON", "nul.txt", "com1", "Lpt9.log", long.as_str()] {
            assert!(!stored_name_ok(bad), "{bad}");
        }
    }

    #[test]
    fn stored_files_list_sorted_without_temp_files_or_folders() {
        let dir = temp_dir("stored");
        fs::write(dir.join("b.bin"), "12").unwrap();
        fs::write(dir.join("a.json"), "1").unwrap();
        fs::write(dir.join("a.json.tmp"), "half").unwrap();
        fs::create_dir_all(dir.join("sub")).unwrap();
        let got: Vec<_> = list_stored(&dir).unwrap().into_iter().map(|f| (f.name, f.size)).collect();
        assert_eq!(got, [("a.json".to_string(), 1), ("b.bin".to_string(), 2)]);
        assert!(list_stored(&dir.join("missing")).unwrap().is_empty());
    }

    #[test]
    fn reveal_stays_inside_the_folder_and_drops_the_verbatim_prefix() {
        let dir = temp_dir("reveal");
        let lib = dir.join("lib");
        fs::create_dir_all(lib.join("sub")).unwrap();
        fs::write(lib.join("sub/a.txt"), "x").unwrap();
        fs::write(dir.join("outside.txt"), "x").unwrap();
        let shown = revealable(&lib, "sub/a.txt").unwrap();
        assert!(!shown.to_string_lossy().starts_with(r"\\?\"), "{}", shown.display());
        assert!(shown.ends_with("sub/a.txt") && shown.is_file(), "{}", shown.display());
        for bad in ["../outside.txt", "sub", "", "/sub/a.txt", "missing.txt"] {
            assert!(matches!(revealable(&lib, bad), Err(StorageError::NotFound(_))), "{bad}");
        }
    }

    #[test]
    fn a_library_tab_is_visible_unless_saved_hidden() {
        let data = temp_dir("visible");
        assert!(library_visible(&data, "tabbed"));
        fs::create_dir_all(data.join("addon-data/tabbed")).unwrap();
        fs::write(data.join("addon-data/tabbed/library.json"), r#"{ "visible": false }"#).unwrap();
        assert!(!library_visible(&data, "tabbed"));
        fs::write(data.join("addon-data/tabbed/library.json"), "not json").unwrap();
        assert!(library_visible(&data, "tabbed"));
    }

    #[test]
    fn a_picked_folder_comes_back_with_relative_paths_and_text_only_for_text() {
        let dir = temp_dir("pick");
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::write(dir.join("pack.json"), "{}").unwrap();
        fs::write(dir.join("data/c.json"), "[]").unwrap();
        fs::write(dir.join("data/icon.png"), [0xff, 0xfe, 0x00]).unwrap();
        let got = read_folder(&dir).unwrap();
        let want = [("data/c.json", Some("[]")), ("data/icon.png", None), ("pack.json", Some("{}"))];
        assert_eq!(got.iter().map(|f| (f.path.as_str(), f.text.as_deref())).collect::<Vec<_>>(), want);
    }

    fn zip_of(files: &[(&str, &str)]) -> io::Cursor<Vec<u8>> {
        let mut writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, text) in files {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            io::Write::write_all(&mut writer, text.as_bytes()).unwrap();
        }
        writer.finish().unwrap()
    }

    fn manifest(version: &str) -> String {
        serde_json::json!({ "api": crate::addons::API, "id": "demo", "name": "Demo", "version": version, "license": "MIT",
            "permissions": ["secrets"], "library": { "label": "Demo", "entry": "ui/tab.html" } }).to_string()
    }

    #[test]
    fn unzips_only_inside_the_folder() {
        let dir = temp_dir("unzip-escape");
        let err = unzip(zip_of(&[("ok.txt", "x"), ("../evil.txt", "x")]), &dir.join("out"), MAX_BYTES).unwrap_err();
        assert!(matches!(err, StorageError::Invalid(_)), "{err:?}");
        assert!(!dir.join("evil.txt").exists());
    }

    #[test]
    fn unzips_no_more_than_the_limit() {
        let dir = temp_dir("unzip-limit");
        assert!(unzip(zip_of(&[("a.txt", "12345"), ("./", "")]), &dir.join("fits"), 5).is_ok());
        let err = unzip(zip_of(&[("a.txt", "123"), ("b.txt", "456")]), &dir.join("over"), 5).unwrap_err();
        assert!(matches!(err, StorageError::Invalid(_)), "{err:?}");
    }

    #[test]
    fn installs_a_zipped_folder_replacing_the_old_version() {
        let dir = temp_dir("install");
        let (staging, addons) = (dir.join("staging"), dir.join("addons"));
        // A zipped folder, as the system's "compress" makes it, with a macOS metadata folder beside it.
        let v1 = dir.join("v1.zip");
        fs::write(&v1, zip_of(&[("demo/addon.json", &manifest("1.0.0")), ("demo/ui/tab.html", "1"), ("__MACOSX/._x", "")]).into_inner()).unwrap();
        assert_eq!(stage(&v1, &staging, None).unwrap().version, "1.0.0");
        install(&staging, &addons, "demo").unwrap();
        assert_eq!(fs::read_to_string(addons.join("demo/ui/tab.html")).unwrap(), "1");
        assert!(!slot(&staging, "demo").exists());

        let v2 = dir.join("v2.zip");
        fs::write(&v2, zip_of(&[("addon.json", &manifest("2.0.0")), ("ui/tab.html", "2")]).into_inner()).unwrap();
        // Another addon waiting doesn't stop it; an update for another id is refused.
        let other = dir.join("other.zip");
        fs::write(&other, zip_of(&[("addon.json", &manifest("1.0.0").replace("\"demo\"", "\"other\"")), ("ui/tab.html", "o")]).into_inner()).unwrap();
        stage(&other, &staging, None).unwrap();
        assert!(matches!(stage(&v2, &staging, Some("other")), Err(StorageError::Invalid(_))));
        assert!(slot(&staging, "other").exists());
        stage(&v2, &staging, Some("demo")).unwrap();
        install(&staging, &addons, "demo").unwrap();
        install(&staging, &addons, "other").unwrap();
        assert_eq!(fs::read_to_string(addons.join("demo/ui/tab.html")).unwrap(), "2");
        assert_eq!(fs::read_to_string(addons.join("other/ui/tab.html")).unwrap(), "o");

        // An invalid addon (its page is missing) is refused and leaves nothing staged.
        let bad = dir.join("bad.zip");
        fs::write(&bad, zip_of(&[("addon.json", &manifest("3.0.0"))]).into_inner()).unwrap();
        assert!(matches!(stage(&bad, &staging, None), Err(StorageError::Invalid(_))));
        assert!(!staging.join("unzipped").exists());
        assert!(install(&staging, &addons, "demo").is_err());
    }

    #[test]
    fn uninstalling_keeps_the_data_unless_asked_and_enables_it_again() {
        let dir = temp_dir("uninstall");
        let staging = dir.join("staging");
        for id in ["kept", "gone"] {
            fs::create_dir_all(dir.join("addons").join(id)).unwrap();
            fs::create_dir_all(dir.join("addon-data").join(id)).unwrap();
            fs::write(dir.join("addon-data").join(id).join("storage.json"), "{}").unwrap();
        }
        set_disabled(&dir, "kept", true).unwrap();
        set_disabled(&dir, "gone", true).unwrap();
        note_secret(&dir, "gone", "token", true).unwrap();
        let deleted = std::cell::RefCell::new(Vec::new());
        let delete = |name: &str| {
            deleted.borrow_mut().push(name.to_string());
            Ok(())
        };
        uninstall(&dir, &staging, "kept", false, delete).unwrap();
        uninstall(&dir, &staging, "gone", true, delete).unwrap();
        assert_eq!(*deleted.borrow(), ["token"]);
        assert!(!dir.join("addons/kept").exists() && !dir.join("addons/gone").exists());
        assert!(dir.join("addon-data/kept/storage.json").exists());
        assert!(!dir.join("addon-data/gone").exists());
        assert!(disabled_addons(&dir).is_empty());
        assert!(matches!(uninstall(&dir, &staging, "kept", false, delete), Err(StorageError::NotFound(_))));
        assert!(installed_folder(&dir, "../addon-data").is_err());
    }

    fn write_manifest(dir: &Path, id: &str, version: &str, api: u32) {
        fs::create_dir_all(dir.join(id)).unwrap();
        let m = serde_json::json!({ "api": api, "id": id, "name": id, "version": version, "license": "MIT" });
        fs::write(dir.join(id).join(MANIFEST), m.to_string()).unwrap();
    }

    #[test]
    fn rows_say_what_changes_on_the_next_start() {
        let dir = temp_dir("summaries");
        let api = crate::addons::API;
        let at_start = dir.join("at-start");
        write_manifest(&at_start, "updated", "1.0", api);
        write_manifest(&at_start, "removed", "1.0", api);
        let addons = dir.join("addons");
        write_manifest(&addons, "updated", "2.0", api);
        write_manifest(&addons, "new", "1.0", api);
        write_manifest(&addons, "off", "1.0", api);
        write_manifest(&addons, "broken", "1.0", api + 1);
        set_disabled(&dir, "off", true).unwrap();
        let rows = summaries_of(&load_dir(&addons).unwrap(), &load_dir(&at_start).unwrap().0, &dir);
        let row = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
        let got = |id: &str| (row(id).enabled, row(id).loaded_version.as_deref(), row(id).removed);
        assert_eq!(got("updated"), (true, Some("1.0"), false));
        assert_eq!(row("updated").version, "2.0");
        assert_eq!(got("new"), (true, None, false));
        assert_eq!(got("off"), (false, None, false));
        assert_eq!(got("broken"), (true, None, false));
        assert!(!row("broken").errors.is_empty());
        assert_eq!(got("removed"), (true, Some("1.0"), true));
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn names_added_at_the_same_time_are_all_kept() {
        let list = temp_dir("lists-parallel").join("list.json");
        std::thread::scope(|s| {
            for n in 0..8 {
                let list = &list;
                s.spawn(move || edit_list(list, &n.to_string(), true).unwrap());
            }
        });
        assert_eq!(read_list(&list).unwrap().len(), 8);
    }

    #[test]
    fn a_name_list_that_cant_be_read_is_never_saved_over() {
        let dir = temp_dir("lists");
        let list = dir.join("list.json");
        edit_list(&list, "a", true).unwrap();
        edit_list(&list, "b", true).unwrap();
        edit_list(&list, "a", false).unwrap();
        assert_eq!(read_list(&list).unwrap(), ["b"]);
        fs::write(&list, "not json").unwrap();
        assert!(matches!(edit_list(&list, "c", true), Err(StorageError::Corrupt(_))));
        assert_eq!(fs::read_to_string(&list).unwrap(), "not json");
        assert!(disabled_addons(&dir).is_empty());
    }

    #[test]
    fn an_update_lists_the_permissions_it_adds() {
        let new = ["secrets".to_string(), "net:api.example.com".to_string()];
        assert_eq!(added_permissions(&serde_json::json!({ "permissions": ["secrets"] }), &new), ["net:api.example.com"]);
        // An unreadable manifest had none: every permission counts as new.
        assert_eq!(added_permissions(&Value::Null, &new), new);
    }
}
