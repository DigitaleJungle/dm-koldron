//! Addons (`addons/addons.md`): finding them in the data folder and validating each manifest. Serving their pages and
//! answering their calls is in `commands/addons.rs`.

use crate::packs::{safe_path, Invalid};
use crate::storage::subfolders;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The addon API version this app speaks. An addon written for another one isn't loaded.
pub const API: u32 = 1;
pub const MANIFEST: &str = "addon.json";
/// The Settings sections an addon may add a panel to.
const SETTINGS_SECTIONS: [&str; 3] = ["rules", "library", "integrations"];
const PERMISSIONS: [&str; 16] = ["packs:read", "packs:write", "characters:write", "folders:read", "folders:write", "files:read", "secrets", "search", "search:read", "search:campaign", "campaign:read", "campaigns:read", "homebrew", "world:write", "auth", "style"];
/// The longest label an addon's Add character item, Library tab, Home widget or campaign screen may have.
const MAX_LABEL: usize = 40;
/// The largest SVG file a campaign screen's `icon` may be.
const MAX_ICON_BYTES: u64 = 16 * 1024;
/// The largest `style` file.
const MAX_STYLE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Manifest {
    pub api: u32,
    /// The oldest Koldron it runs on, a SemVer version (`1.2.0`): an older app refuses to load or install it.
    pub min_app: Option<String>,
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    /// Pages shown in Settings sections: one panel, or a list (one per section).
    #[serde(default, deserialize_with = "one_or_many")]
    pub settings: Vec<Panel>,
    /// An item in the Characters screen's Add character menu; its page opens in a dialog.
    pub characters: Option<MenuPage>,
    /// A page that runs hidden as long as the app is open.
    pub background: Option<String>,
    /// A page shown on the Start screen, beside the campaigns; it sets its own height (0 hides it).
    pub start: Option<String>,
    /// A page shown in the search screen's preview pane for the addon's search results (`{ id, state }` in its context).
    pub preview: Option<String>,
    /// A tab in the app-wide Library labelled `label`, showing the page `entry`.
    pub library: Option<Tab>,
    /// A widget on a campaign's Home labelled `label` (its name for screen readers and in Add widget), showing `entry`.
    pub home: Option<Widget>,
    /// A screen in every campaign's sidebar, labelled `label` with the icon `icon`, showing `entry`.
    pub campaign: Option<CampaignScreen>,
    /// A tab in the editor of a campaign's NPCs and locations, labelled `label` with the icon `icon`, showing `entry`.
    pub world: Option<WorldTab>,
    /// A way of its own to search, switched on by a button in the app's search fields; its background page answers.
    pub search: Option<SearchMode>,
    /// A panel at the window's right side, over any screen, labelled `label` with the icon `icon`, showing `entry`.
    pub panel: Option<SidePanel>,
    /// Small buttons in the header of a campaign's screens; its background page does what they're for.
    #[serde(default)]
    pub header: Vec<HeaderButton>,
    /// A .css file for the app's own window (permission `style`), off while Settings is open.
    pub style: Option<String>,
    /// Its GitHub repository, `https://github.com/<owner>/<repo>`: Settings → Addons offers its latest release's .zip
    /// when that's a newer version (`commands/addon_updates.rs`).
    pub github: Option<String>,
}

/// An addon's panel over the screen, opened by a button next to the global search bar.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SidePanel {
    pub label: String,
    /// A Tabler icon's name.
    pub icon: String,
    pub entry: String,
}

/// An addon's button right of the search bar on one of a campaign's screens. Pressed, the addon's background page gets a
/// request `{ type: "header", button, campaign }`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HeaderButton {
    pub id: String,
    pub label: String,
    /// A Tabler icon's name.
    pub icon: String,
    /// One of `HEADER_SCREENS`.
    pub screen: String,
}

/// The campaign screens an addon can put a header button on.
const HEADER_SCREENS: [&str; 4] = ["home", "characters", "encounters", "sessions"];

/// An addon's button in the app's search fields, shown while the addon says so (`search.setVisible`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SearchMode {
    /// The button's name.
    pub label: String,
    /// A Tabler icon's name, or an .svg file in the addon folder, shown in its own colours.
    pub icon: String,
    /// A class of the app's own styles, put on a search field while the button is on.
    #[serde(default)]
    pub class: Option<String>,
}

/// An addon's tab in the NPC and location editors (`{ campaign, kind, id, name }` in its context).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WorldTab {
    pub label: String,
    /// A Tabler icon's name, e.g. `world`, or an .svg file in the addon folder.
    pub icon: String,
    /// The page, relative to the addon folder.
    pub entry: String,
}

/// An addon's screen in a campaign's sidebar.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CampaignScreen {
    pub label: String,
    /// The name of one of the app's icons (Tabler's), e.g. `map`, or an `.svg` file in the addon folder (at most
    /// 16 KB), drawn as a shape in the text colour.
    pub icon: String,
    /// The page, relative to the addon folder.
    pub entry: String,
    /// The page has a side column: the campaign header gets a button to hide it, sent as `sidebarHidden` in the context.
    #[serde(default)]
    pub sidebar: bool,
    /// Whether it shows in a campaign the addon hasn't shown or hidden it in (`campaign.setVisible`).
    #[serde(default = "shown")]
    pub visible: bool,
}

const fn shown() -> bool {
    true
}

/// An addon's widget on a campaign's Home.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Widget {
    pub label: String,
    /// The page, relative to the addon folder.
    pub entry: String,
}

/// An addon's tab in the Library.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub label: String,
    /// The page, relative to the addon folder.
    pub entry: String,
    /// The page has a side column: the Library's header gets a button to hide it, sent as `sidebarHidden` in the context.
    #[serde(default)]
    pub sidebar: bool,
}

/// The addon's way to add characters: a menu item labelled `label` opening `entry`, and the fields of the characters it
/// adds that it owns (keeps up to date): the app can't change those while the addon is loaded.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MenuPage {
    pub label: String,
    /// The page, relative to the addon folder.
    pub entry: String,
    #[serde(default)]
    pub owns: Vec<String>,
}

/// The addon's part of a Settings section: its page (`entry`, one custom group without a title) over its `groups`, or
/// its `tabs` in place of the groups.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub section: String,
    /// The page, relative to the addon folder.
    #[serde(default)]
    pub entry: Option<String>,
    /// Its tab's name in Integrations, which shows each panel as a tab; the addon's name without one.
    #[serde(default)]
    pub label: Option<String>,
    /// Cards under the page, in order: each one declared (`fields`, drawn by the app) or custom (`entry`, a page).
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Tabs under the page, each with a page and groups of its own; then the panel has no `groups`.
    #[serde(default)]
    pub tabs: Vec<SettingsTab>,
}

/// A tab in an addon's Settings panel, labelled `label`: its page (`entry`, untitled) over its `groups`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettingsTab {
    /// Sent to its page as `?tab=<id>`, so tabs can share one page.
    #[serde(default)]
    pub id: Option<String>,
    pub label: String,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub groups: Vec<Group>,
}

/// A card in an addon's Settings panel, titled `label`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// Sent to a custom group's page as `?group=<id>`, so groups can share one page.
    #[serde(default)]
    pub id: Option<String>,
    pub label: String,
    #[serde(default)]
    pub fields: Option<Vec<Field>>,
    /// A custom group's page, relative to the addon folder.
    #[serde(default)]
    pub entry: Option<String>,
}

/// A setting the app draws and saves for the addon (`addon-data/<id>/settings.json`, a secret in the keychain).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Field {
    pub id: String,
    /// One of `FIELD_TYPES`.
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub help: Option<String>,
    /// Shown on hovering an (i) after the label.
    #[serde(default)]
    pub info: Option<String>,
    #[serde(default)]
    pub default: Option<Value>,
    /// `choice`'s options.
    #[serde(default)]
    pub options: Option<Vec<Choice>>,
    /// `number`'s range and unit.
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    /// `text`'s longest value, in characters.
    #[serde(default)]
    pub max_length: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

const FIELD_TYPES: [&str; 6] = ["switch", "choice", "number", "text", "secret", "button"];
/// The longest `text` value when the field sets no `maxLength`, and the most it may set.
pub const MAX_TEXT: usize = 2000;
const MAX_HELP: usize = 300;

impl Field {
    /// Whether `value` is something this field can hold (a secret's and a button's are never stored here).
    pub fn accepts(&self, value: &Value) -> bool {
        match self.kind.as_str() {
            "switch" => value.is_boolean(),
            "choice" => value.as_str().is_some_and(|v| self.options.iter().flatten().any(|o| o.value == v)),
            "number" => value.as_f64().is_some_and(|n| self.min.is_none_or(|min| n >= min) && self.max.is_none_or(|max| n <= max)),
            "text" => value.as_str().is_some_and(|v| v.chars().count() <= self.max_length.unwrap_or(MAX_TEXT)),
            _ => false,
        }
    }

    /// Its value when none is saved: `default`, else off, the first option, `min` (or 0), or empty text.
    pub fn initial(&self) -> Option<Value> {
        if let Some(value) = &self.default {
            return Some(value.clone());
        }
        match self.kind.as_str() {
            "switch" => Some(false.into()),
            "choice" => self.options.as_ref().and_then(|o| o.first()).map(|o| o.value.clone().into()),
            // 0, or the nearest number in range
            "number" => Some(0f64.max(self.min.unwrap_or(f64::MIN)).min(self.max.unwrap_or(f64::MAX)).into()),
            "text" => Some("".into()),
            _ => None,
        }
    }
}

impl Panel {
    /// Its groups, in its tabs too.
    pub fn all_groups(&self) -> impl Iterator<Item = &Group> {
        self.groups.iter().chain(self.tabs.iter().flat_map(|t| &t.groups))
    }
}

impl Manifest {
    /// Every declared field, in all its Settings panels.
    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        self.settings.iter().flat_map(Panel::all_groups).flat_map(|g| g.fields.iter().flatten())
    }
}

/// `settings` as one panel (as addons first wrote it) or a list of them.
fn one_or_many<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Panel>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Panels {
        One(Panel),
        Many(Vec<Panel>),
    }
    Ok(match Panels::deserialize(deserializer)? {
        Panels::One(panel) => vec![panel],
        Panels::Many(list) => list,
    })
}

#[derive(Debug)]
pub struct Addon {
    pub manifest: Manifest,
    pub folder: PathBuf,
}

impl Addon {
    pub fn allows(&self, permission: &str) -> bool {
        self.manifest.permissions.iter().any(|p| p == permission)
    }
}

/// Loads every addon folder in `dir`, sorted by folder name. Folders without an `addon.json` are skipped; an invalid
/// addon is reported and doesn't stop the others. A missing `dir` means no addons.
pub fn load_dir(dir: &Path) -> io::Result<(Vec<Addon>, Vec<Invalid>)> {
    let (mut addons, mut invalid) = (Vec::new(), Vec::new());
    for folder in subfolders(dir)? {
        let name = folder.file_name().to_string_lossy().into_owned();
        match load_addon(&folder.path(), &name) {
            Ok(None) => {}
            Ok(Some(manifest)) => addons.push(Addon { manifest, folder: folder.path() }),
            Err((manifest_name, errors)) => invalid.push(Invalid { folder: name, name: manifest_name, errors }),
        }
    }
    Ok((addons, invalid))
}

type LoadError = (Option<String>, Vec<String>);

fn load_addon(folder: &Path, folder_name: &str) -> Result<Option<Manifest>, LoadError> {
    let text = match fs::read_to_string(folder.join(MANIFEST)) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err((None, vec![format!("{MANIFEST}: {e}")])),
    };
    let manifest: Manifest = serde_json::from_str(&text).map_err(|e| (None, vec![format!("{MANIFEST}: {e}")]))?;
    let errors = check(&manifest, folder, folder_name);
    if errors.is_empty() { Ok(Some(manifest)) } else { Err((Some(manifest.name), errors)) }
}

/// An addon not in `addons/` yet (unzipped to install): its manifest, checked as if its folder were already named
/// after its id. Errors list every problem found.
pub fn read_new(folder: &Path) -> Result<Manifest, Vec<String>> {
    let text = fs::read_to_string(folder.join(MANIFEST)).map_err(|e| vec![format!("{MANIFEST}: {e}")])?;
    let manifest: Manifest = serde_json::from_str(&text).map_err(|e| vec![format!("{MANIFEST}: {e}")])?;
    let errors = check(&manifest, folder, &manifest.id);
    if errors.is_empty() { Ok(manifest) } else { Err(errors) }
}

fn check(m: &Manifest, folder: &Path, folder_name: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if m.api != API {
        errors.push(format!("Addon API {} isn't supported; this app speaks API {API}.", m.api));
    }
    if let Some(min) = &m.min_app {
        match version_of(min) {
            None => errors.push(format!("minApp: \"{min}\" must be three numbers, like 1.2.0.")),
            Some(v) if v > app_version() => errors.push(format!("Needs Koldron {min} or newer; this is {}.", env!("CARGO_PKG_VERSION"))),
            Some(_) => {}
        }
    }
    if m.id != folder_name {
        errors.push(format!("id \"{}\" must be the folder name, \"{folder_name}\".", m.id));
    }
    if crate::storage::check_id(&m.id, "addon").is_err() {
        errors.push(format!("id \"{}\" must be lowercase letters, digits and dashes.", m.id));
    }
    for (field, value) in [("name", &m.name), ("version", &m.version), ("license", &m.license)] {
        if value.trim().is_empty() {
            errors.push(format!("\"{field}\" is empty."));
        }
    }
    for p in &m.permissions {
        let known = PERMISSIONS.contains(&p.as_str())
            || [p.strip_prefix("net:"), p.strip_prefix("links:")].into_iter().flatten().any(valid_host)
            || p.strip_prefix("addons:").is_some_and(|id| crate::storage::check_id(id, "addon").is_ok());
        if !known {
            errors.push(format!("Unknown permission \"{p}\"."));
        }
    }
    for (i, panel) in m.settings.iter().enumerate() {
        if !SETTINGS_SECTIONS.contains(&panel.section.as_str()) {
            errors.push(format!("settings: \"{}\" isn't a Settings section an addon can add to.", panel.section));
        } else if m.settings[..i].iter().any(|p| p.section == panel.section) {
            errors.push(format!("settings: more than one panel in \"{}\".", panel.section));
        }
        if let Some(entry) = &panel.entry {
            check_page("settings", entry, folder, &mut errors);
        } else if panel.groups.is_empty() && panel.tabs.is_empty() {
            errors.push(format!("settings: the panel in \"{}\" needs an entry, groups or tabs.", panel.section));
        }
        if let Some(label) = &panel.label {
            check_label("settings", label, &mut errors);
        }
        if !panel.tabs.is_empty() && (panel.tabs.len() < 2 || !panel.groups.is_empty()) {
            errors.push(format!("settings: the panel in \"{}\" needs 2 or more tabs, and then no groups of its own.", panel.section));
        }
        for tab in &panel.tabs {
            check_label("settings: a tab", &tab.label, &mut errors);
            if tab.id.as_deref().is_some_and(|id| !plain_id(id)) {
                errors.push(format!("settings: the tab id \"{}\" must be 1–64 letters, digits, '-' or '_'.", tab.id.as_deref().unwrap_or_default()));
            }
            match &tab.entry {
                Some(entry) => check_page("settings", entry, folder, &mut errors),
                None if tab.groups.is_empty() => errors.push(format!("settings: the tab \"{}\" needs an entry or groups.", tab.label)),
                None => {}
            }
        }
        for group in panel.all_groups() {
            check_group(m, group, folder, &mut errors);
        }
    }
    let groups: Vec<&str> = m.settings.iter().flat_map(Panel::all_groups).filter_map(|g| g.id.as_deref()).collect();
    let tabs: Vec<&str> = m.settings.iter().flat_map(|p| &p.tabs).filter_map(|t| t.id.as_deref()).collect();
    let fields: Vec<&str> = m.fields().map(|f| f.id.as_str()).collect();
    for (what, ids) in [("group", &groups), ("tab", &tabs), ("field", &fields)] {
        for (i, id) in ids.iter().enumerate() {
            if ids[..i].contains(id) {
                errors.push(format!("settings: more than one {what} \"{id}\"."));
            }
        }
    }
    if let Some(page) = &m.characters {
        check_label("characters", &page.label, &mut errors);
        check_page("characters", &page.entry, folder, &mut errors);
        for field in page.owns.iter().filter(|f| !crate::commands::characters::OWNABLE.contains(&f.as_str())) {
            errors.push(format!("characters: \"{field}\" isn't a character field an addon can own."));
        }
    }
    if let Some(page) = &m.background {
        check_page("background", page, folder, &mut errors);
    }
    if let Some(page) = &m.start {
        check_page("start", page, folder, &mut errors);
    }
    if let Some(page) = &m.preview {
        check_page("preview", page, folder, &mut errors);
    }
    if let Some(tab) = &m.library {
        check_label("library", &tab.label, &mut errors);
        check_page("library", &tab.entry, folder, &mut errors);
    }
    if let Some(widget) = &m.home {
        check_label("home", &widget.label, &mut errors);
        check_page("home", &widget.entry, folder, &mut errors);
    }
    if let Some(screen) = &m.campaign {
        check_label("campaign", &screen.label, &mut errors);
        check_page("campaign", &screen.entry, folder, &mut errors);
        check_icon("campaign", &screen.icon, folder, &mut errors);
    }
    if let Some(tab) = &m.world {
        check_label("world", &tab.label, &mut errors);
        check_page("world", &tab.entry, folder, &mut errors);
        check_icon("world", &tab.icon, folder, &mut errors);
    }
    if let Some(panel) = &m.panel {
        check_label("panel", &panel.label, &mut errors);
        check_page("panel", &panel.entry, folder, &mut errors);
        if panel.icon.ends_with(".svg") {
            errors.push(format!("panel: the icon \"{}\" must be an icon name.", panel.icon));
        } else {
            check_icon("panel", &panel.icon, folder, &mut errors);
        }
    }
    for (i, button) in m.header.iter().enumerate() {
        check_label("header", &button.label, &mut errors);
        if button.icon.ends_with(".svg") {
            errors.push(format!("header: the icon \"{}\" must be an icon name.", button.icon));
        } else {
            check_icon("header", &button.icon, folder, &mut errors);
        }
        if !plain_id(&button.id) || m.header[..i].iter().any(|b| b.id == button.id) {
            errors.push(format!("header: the id \"{}\" must be 1–64 letters, digits, '-' or '_', and used once.", button.id));
        }
        if !HEADER_SCREENS.contains(&button.screen.as_str()) {
            errors.push(format!("header: \"{}\" isn't a screen a button can be on ({}).", button.screen, HEADER_SCREENS.join(", ")));
        }
    }
    if !m.header.is_empty() && m.background.is_none() {
        errors.push("header: the addon needs a background page to answer.".into());
    }
    if let Some(search) = &m.search {
        check_label("search", &search.label, &mut errors);
        check_icon("search", &search.icon, folder, &mut errors);
        if search.class.as_deref().is_some_and(|c| !plain_id(c)) {
            errors.push("search: the class must be 1–64 letters, digits, '-' or '_'.".into());
        }
        if m.background.is_none() {
            errors.push("search: the addon needs a background page to answer.".into());
        }
    }
    if let Some(style) = &m.style {
        if style_css(folder, style).is_none() {
            errors.push(format!("style: \"{style}\" must be a .css file of at most {} KB inside the addon folder.", MAX_STYLE_BYTES / 1024));
        }
        if !m.permissions.iter().any(|p| p == "style") {
            errors.push("style: the addon needs the permission \"style\".".into());
        }
    }
    if let Some(url) = m.github.as_deref().filter(|url| github_repo(url).is_none()) {
        errors.push(format!("github: \"{url}\" must be a repository's address, https://github.com/<owner>/<repo>."));
    }
    if m.github.is_some() && version_of(&m.version).is_none() {
        errors.push(format!("version: \"{}\" must be three numbers, like 1.2.0, for updates from github.", m.version));
    }
    errors
}

/// "v1.2.0" or "1.2.0" → [1, 2, 0]; None for anything that isn't three numbers (a pre-release isn't offered).
pub fn version_of(v: &str) -> Option<[u64; 3]> {
    let parts = v.trim().trim_start_matches('v').split('.').map(|p| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok()).flatten());
    parts.collect::<Option<Vec<u64>>>()?.try_into().ok()
}

/// This app's version (Cargo.toml's, kept equal to package.json's and tauri.conf.json's).
fn app_version() -> [u64; 3] {
    version_of(env!("CARGO_PKG_VERSION")).expect("the app's version is three numbers")
}

/// `https://github.com/<owner>/<repo>` (a trailing slash allowed) → "owner/repo"; `None` for anything else.
pub fn github_repo(url: &str) -> Option<String> {
    let path = url.strip_prefix("https://github.com/")?.trim_end_matches('/');
    let name = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    let (owner, repo) = path.split_once('/')?;
    (name(owner) && name(repo) && owner != "." && repo != "." && owner != ".." && repo != "..").then(|| format!("{owner}/{repo}"))
}

/// A group is declared (`fields`) or custom (`entry`); each field's properties fit its type.
fn check_group(m: &Manifest, group: &Group, folder: &Path, errors: &mut Vec<String>) {
    check_label("settings: a group", &group.label, errors);
    if group.id.as_deref().is_some_and(|id| !plain_id(id)) {
        errors.push(format!("settings: the group id \"{}\" must be 1–64 letters, digits, '-' or '_'.", group.id.as_deref().unwrap_or_default()));
    }
    match (&group.fields, &group.entry) {
        (Some(fields), None) if !fields.is_empty() => fields.iter().for_each(|f| check_field(m, f, errors)),
        (None, Some(entry)) => check_page("settings", entry, folder, errors),
        _ => errors.push(format!("settings: the group \"{}\" needs either fields or an entry.", group.label)),
    }
}

fn check_field(m: &Manifest, f: &Field, errors: &mut Vec<String>) {
    let mut bad = |problem: &str| errors.push(format!("settings: the field \"{}\" {problem}", f.id));
    if !plain_id(&f.id) {
        bad("needs an id of 1–64 letters, digits, '-' or '_'.");
    }
    if !FIELD_TYPES.contains(&f.kind.as_str()) {
        bad(&format!("has an unknown type \"{}\".", f.kind));
        return;
    }
    let label = f.label.trim().chars().count();
    if label == 0 || label > MAX_LABEL {
        bad(&format!("needs a label of 1 to {MAX_LABEL} characters."));
    }
    if f.help.as_ref().is_some_and(|h| h.trim().is_empty() || h.chars().count() > MAX_HELP) {
        bad(&format!("needs help of 1 to {MAX_HELP} characters."));
    }
    if f.info.as_ref().is_some_and(|i| i.trim().is_empty() || i.chars().count() > MAX_HELP) {
        bad(&format!("needs info of 1 to {MAX_HELP} characters."));
    }
    let is = |kind: &str| f.kind == kind;
    if f.options.is_some() != is("choice") || ((f.min.is_some() || f.max.is_some() || f.unit.is_some()) && !is("number")) || (f.max_length.is_some() && !is("text")) {
        bad(&format!("has a property a {} field doesn't take.", f.kind));
    }
    if let Some(options) = &f.options {
        let values: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
        let labels_ok = options.iter().all(|o| (1..=MAX_LABEL).contains(&o.label.trim().chars().count()));
        if options.len() < 2 || values.iter().enumerate().any(|(i, v)| v.is_empty() || values[..i].contains(v)) || !labels_ok {
            bad(&format!("needs 2 or more options, each with its own value and a label of 1 to {MAX_LABEL} characters."));
        }
    }
    if f.min.zip(f.max).is_some_and(|(min, max)| min > max) || f.unit.as_ref().is_some_and(|u| u.trim().is_empty() || u.chars().count() > 10) {
        bad("needs min at most max, and a unit of 1 to 10 characters.");
    }
    if f.max_length.is_some_and(|n| n == 0 || n > MAX_TEXT) {
        bad(&format!("needs a maxLength of 1 to {MAX_TEXT}."));
    }
    match &f.default {
        Some(_) if is("secret") || is("button") => bad(&format!("can't have a default: it's a {}.", f.kind)),
        Some(value) if !f.accepts(value) => bad("has a default its type doesn't take."),
        _ => {}
    }
    if is("secret") && !m.permissions.iter().any(|p| p == "secrets") {
        bad("is a secret: the addon needs the \"secrets\" permission.");
    }
}

/// A field or group id: 1–64 ASCII letters, digits, `-` and `_` (a secret field's id is its secret's name).
fn plain_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `icon` must be a Tabler icon's name (e.g. `map-2`) or a small .svg file inside the addon folder.
fn check_icon(field: &str, icon: &str, folder: &Path, errors: &mut Vec<String>) {
    if icon.ends_with(".svg") {
        match fs::metadata(folder.join(icon)) {
            _ if !safe_path(icon) => errors.push(format!("{field}: the icon \"{icon}\" must be an .svg file inside the addon folder.")),
            Ok(meta) if meta.is_file() && meta.len() <= MAX_ICON_BYTES => {}
            Ok(meta) if meta.is_file() => errors.push(format!("{field}: the icon \"{icon}\" is larger than {} KB.", MAX_ICON_BYTES / 1024)),
            _ => errors.push(format!("{field}: the icon \"{icon}\" doesn't exist.")),
        }
    } else if icon.is_empty() || icon.len() > 64 || !icon.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        errors.push(format!("{field}: the icon \"{icon}\" must be an icon name (lowercase letters, digits and dashes) or an .svg file."));
    }
}

/// The text of an SVG icon (an `icon` ending in `.svg`, checked when the addon loaded); `None` for an icon name, or a
/// file that changed since into something that isn't a small SVG.
pub fn svg_icon(folder: &Path, icon: &str) -> Option<String> {
    if !icon.ends_with(".svg") || !safe_path(icon) {
        return None;
    }
    let text = fs::read_to_string(folder.join(icon)).ok()?;
    (text.len() as u64 <= MAX_ICON_BYTES && text.contains("<svg")).then_some(text)
}

/// The text of the addon's `style` file; `None` when it isn't a small .css file inside the addon folder.
pub fn style_css(folder: &Path, style: &str) -> Option<String> {
    let path = folder.join(style);
    if !style.ends_with(".css") || !safe_path(style) || fs::metadata(&path).ok()?.len() > MAX_STYLE_BYTES {
        return None;
    }
    // A byte order mark would make the browser drop the first rule.
    fs::read_to_string(path).ok().map(|css| css.trim_start_matches('\u{feff}').to_string())
}

fn check_label(field: &str, label: &str, errors: &mut Vec<String>) {
    let label = label.trim();
    if label.is_empty() || label.chars().count() > MAX_LABEL {
        errors.push(format!("{field}: the label must be 1 to {MAX_LABEL} characters."));
    }
}

/// `page` must be an existing .html file inside the addon folder.
fn check_page(field: &str, page: &str, folder: &Path, errors: &mut Vec<String>) {
    if !safe_path(page) || !page.ends_with(".html") {
        errors.push(format!("{field}: \"{page}\" must be an .html page inside the addon folder."));
    } else if !folder.join(page).is_file() {
        errors.push(format!("{field}: \"{page}\" doesn't exist."));
    }
}

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
}

/// The host of an `https://` URL, lowercased; `None` for anything else, or one with a user name or port.
pub fn https_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    valid_host(&host).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("koldron-addons-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_addon(dir: &Path, folder: &str, manifest: serde_json::Value) {
        fs::create_dir_all(dir.join(folder).join("ui")).unwrap();
        fs::write(dir.join(folder).join(MANIFEST), manifest.to_string()).unwrap();
        fs::write(dir.join(folder).join("ui/settings.html"), "<p>hi</p>").unwrap();
    }

    fn manifest(id: &str) -> serde_json::Value {
        serde_json::json!({
            "api": API, "id": id, "name": "Importer", "version": "1.0.0", "license": "MIT",
            "permissions": ["packs:read", "packs:write", "characters:write", "folders:read", "folders:write", "files:read", "secrets", "campaigns:read", "homebrew", "world:write", "auth", "addons:other-addon", "net:api.github.com", "links:github.com"],
            "settings": [{ "section": "rules", "entry": "ui/settings.html" }, { "section": "integrations", "entry": "ui/settings.html", "label": "Service" }],
            "characters": { "label": "Sync", "entry": "ui/settings.html", "owns": ["currentHp"] },
            "background": "ui/settings.html",
            "start": "ui/settings.html",
            "preview": "ui/settings.html",
            "library": { "label": "Tab", "entry": "ui/settings.html", "sidebar": true },
            "home": { "label": "Widget", "entry": "ui/settings.html" },
            "campaign": { "label": "Lore", "icon": "map-2", "entry": "ui/settings.html", "sidebar": true },
            "world": { "label": "Lore", "icon": "world", "entry": "ui/settings.html" },
            "search": { "label": "Ask", "icon": "sparkles", "class": "search-accent" },
            "panel": { "label": "Chat", "icon": "message-chatbot", "entry": "ui/settings.html" },
            "header": [{ "id": "refresh", "label": "Refresh", "icon": "refresh", "screen": "characters" }]
        })
    }

    #[test]
    fn loads_valid_addons_skips_plain_folders_and_reports_invalid_ones() {
        let dir = temp_dir("load");
        write_addon(&dir, "importer", manifest("importer"));
        fs::create_dir_all(dir.join("notes")).unwrap();
        let mut bad = manifest("other");
        bad["api"] = (API + 1).into();
        bad["permissions"] = serde_json::json!(["files:write", "net:", "net:Evil.com/x", "links:", "addons:", "addons:Bad_Id"]);
        bad["settings"] = serde_json::json!([{ "section": "ui", "entry": "../x.html" }, { "section": "library", "entry": "ui/settings.html", "label": "" }, { "section": "library", "entry": "ui/settings.html" }]);
        bad["characters"] = serde_json::json!({ "label": " ", "entry": "ui/missing.html", "owns": ["currentHp", "picture"] });
        bad["background"] = "bg.js".into();
        bad["start"] = "start.js".into();
        bad["preview"] = "../preview.html".into();
        bad["library"] = serde_json::json!({ "label": "", "entry": "ui/tab.html" });
        bad["home"] = serde_json::json!({ "label": "", "entry": "ui/home.js" });
        bad["campaign"] = serde_json::json!({ "label": "Lore", "icon": "ti ti-map\"", "entry": "../lore.html" });
        bad["world"] = serde_json::json!({ "label": "", "icon": "ui/mark.svg", "entry": "ui/world.html" });
        bad["search"] = serde_json::json!({ "label": "", "icon": "../mark.svg", "class": "a b" });
        bad["panel"] = serde_json::json!({ "label": "", "icon": "ui/mark.svg", "entry": "../chat.html" });
        bad["header"] = serde_json::json!([{ "id": "a b", "label": "", "icon": "ui/mark.svg", "screen": "library" }]);
        write_addon(&dir, "broken", bad);
        let (addons, invalid) = load_dir(&dir).unwrap();
        assert_eq!(addons.len(), 1);
        assert!(addons[0].allows("net:api.github.com") && !addons[0].allows("net:example.com") && addons[0].allows("files:read"));
        assert!(addons[0].allows("links:github.com") && addons[0].manifest.home.is_some());
        assert!(addons[0].allows("auth") && addons[0].allows("addons:other-addon"));
        assert!(addons[0].manifest.campaign.as_ref().is_some_and(|c| c.sidebar && c.icon == "map-2" && c.visible));
        assert!(addons[0].manifest.library.as_ref().unwrap().sidebar);
        assert_eq!(addons[0].manifest.world.as_ref().map(|w| w.icon.as_str()), Some("world"));
        assert_eq!(addons[0].manifest.search.as_ref().and_then(|s| s.class.as_deref()), Some("search-accent"));
        assert_eq!(addons[0].manifest.settings[1].label.as_deref(), Some("Service"));
        assert_eq!((invalid[0].folder.as_str(), invalid[0].name.as_deref()), ("broken", Some("Importer")));
        // api, id, 6 permissions, section, entry, a panel label, a second library panel, label, characters page, an unknown owned
        // field, background page, start page, preview page, library label and page, home label and page, campaign page
        // and icon, world label, page and icon, search label, icon and class, panel label, page and icon, header label, icon, id and screen
        assert_eq!(invalid[0].errors.len(), 37, "{:?}", invalid[0].errors);
    }

    #[test]
    fn min_app_refuses_an_older_app() {
        let dir = temp_dir("min-app");
        let [major, minor, patch] = app_version();
        for (folder, min) in [("same", format!("{major}.{minor}.{patch}")), ("older", "0.9.0".into()), ("newer", format!("{major}.{}.0", minor + 1)), ("bad", "1.2".into())] {
            let mut m = manifest(folder);
            m["minApp"] = min.into();
            write_addon(&dir, folder, m);
        }
        let (addons, invalid) = load_dir(&dir).unwrap();
        assert_eq!(addons.iter().map(|a| a.manifest.id.as_str()).collect::<Vec<_>>(), ["older", "same"]);
        let errors: Vec<(&str, &str)> = invalid.iter().map(|i| (i.folder.as_str(), i.errors[0].as_str())).collect();
        assert!(errors[0].0 == "bad" && errors[0].1.starts_with("minApp:"), "{errors:?}");
        assert!(errors[1].0 == "newer" && errors[1].1.starts_with("Needs Koldron"), "{errors:?}");
    }

    #[test]
    fn an_icon_may_be_a_small_svg_file_inside_the_addon() {
        let dir = temp_dir("svg");
        let mut m = manifest("importer");
        m["campaign"]["icon"] = "ui/mark.svg".into();
        m["world"]["icon"] = "ui/mark.svg".into();
        write_addon(&dir, "importer", m.clone());
        fs::write(dir.join("importer/ui/mark.svg"), r#"<svg viewBox="0 0 16 12"><path d="M0 0h16v12z"/></svg>"#).unwrap();
        let (addons, invalid) = load_dir(&dir).unwrap();
        assert!(invalid.is_empty(), "{invalid:?}");
        let screen = addons[0].manifest.campaign.as_ref().unwrap();
        assert!(svg_icon(&addons[0].folder, &screen.icon).is_some_and(|svg| svg.starts_with("<svg")));
        assert!(svg_icon(&addons[0].folder, &addons[0].manifest.world.as_ref().unwrap().icon).is_some());
        // Not a picture any more: no icon, the screen still loads.
        fs::write(dir.join("importer/ui/mark.svg"), "hello").unwrap();
        assert_eq!(svg_icon(&addons[0].folder, &screen.icon), None);

        for (icon, error) in [("../mark.svg", "inside the addon folder"), ("ui/missing.svg", "doesn't exist"), ("ui/big.svg", "larger than 16 KB")] {
            let dir = temp_dir("svg-bad");
            m["campaign"]["icon"] = icon.into();
            write_addon(&dir, "importer", m.clone());
            fs::write(dir.join("importer/ui/big.svg"), format!("<svg>{}</svg>", " ".repeat(17 * 1024))).unwrap();
            let (_, invalid) = load_dir(&dir).unwrap();
            assert!(invalid[0].errors.iter().any(|e| e.contains(error)), "{icon}: {:?}", invalid[0].errors);
        }
    }

    #[test]
    fn a_style_is_a_small_css_file_inside_the_addon_and_needs_its_permission() {
        let dir = temp_dir("style");
        fs::write(dir.join("outside.css"), "a{}").unwrap();
        for (folder, style, permission) in [("good", "ui/app.css", true), ("unasked", "ui/app.css", false), ("large", "ui/large.css", true), ("missing", "ui/no.css", true), ("outside", "../outside.css", true), ("page", "ui/settings.html", true)] {
            let mut m = manifest(folder);
            m["style"] = style.into();
            if permission {
                m["permissions"] = serde_json::json!(["style"]);
            }
            write_addon(&dir, folder, m);
            fs::write(dir.join(folder).join("ui/app.css"), "\u{feff}a{}").unwrap();
            fs::write(dir.join(folder).join("ui/large.css"), " ".repeat(MAX_STYLE_BYTES as usize + 1)).unwrap();
        }
        let (addons, invalid) = load_dir(&dir).unwrap();
        assert_eq!(addons.iter().map(|a| a.manifest.id.as_str()).collect::<Vec<_>>(), ["good"]);
        assert_eq!(style_css(&addons[0].folder, "ui/app.css").as_deref(), Some("a{}"));
        assert_eq!(invalid.len(), 5);
        assert!(invalid.iter().all(|i| i.errors.len() == 1 && i.errors[0].starts_with("style:")), "{invalid:?}");
    }

    #[test]
    fn declared_settings_groups_are_checked() {
        let dir = temp_dir("groups");
        let mut m = manifest("importer");
        let switch = serde_json::json!({ "id": "on", "type": "switch", "label": "On", "default": true });
        m["settings"] = serde_json::json!([{ "section": "library", "groups": [
            { "label": "General", "fields": [switch, { "id": "size", "type": "number", "label": "Size", "min": 0, "max": 100, "unit": "MB", "info": "Of all pages." }] },
            { "id": "folders", "label": "Folders", "entry": "ui/settings.html" }
        ] }]);
        write_addon(&dir, "importer", m.clone());
        let (addons, invalid) = load_dir(&dir).unwrap();
        assert!(invalid.is_empty(), "{invalid:?}");
        assert_eq!(addons[0].manifest.fields().count(), 2);

        m["permissions"] = serde_json::json!([]);
        m["settings"] = serde_json::json!([{ "section": "library", "groups": [
            { "label": "", "fields": [] },
            { "id": "a b", "label": "Both", "entry": "ui/settings.html", "fields": [switch] },
            { "label": "Fields", "fields": [
                switch, { "id": "on", "type": "slider", "label": "On" },
                { "id": "c", "type": "choice", "label": "C", "options": [{ "value": "x", "label": "X" }] },
                { "id": "n", "type": "number", "label": "N", "min": 5, "max": 1, "maxLength": 3 },
                { "id": "t", "type": "text", "label": "T", "maxLength": 3, "default": "long", "info": " " },
                { "id": "k", "type": "secret", "label": "K", "default": "x" }
            ] }
        ] }, { "section": "rules" }]);
        write_addon(&dir, "importer", m);
        let (_, invalid) = load_dir(&dir).unwrap();
        // empty group label and no fields, bad id and fields with entry, "on" twice more, an unknown type, one option,
        // maxLength on a number and min over max, a default too long and an empty info, a secret's default and its missing permission,
        // a panel with neither entry nor groups
        assert_eq!(invalid[0].errors.len(), 15, "{:?}", invalid[0].errors);
    }

    #[test]
    fn settings_tabs_hold_groups_and_are_checked() {
        let dir = temp_dir("tabs");
        let mut m = manifest("importer");
        let switch = |id: &str| serde_json::json!({ "id": id, "type": "switch", "label": "On" });
        m["settings"] = serde_json::json!([{ "section": "library", "tabs": [
            { "label": "General", "entry": "ui/settings.html", "groups": [{ "label": "Start", "fields": [switch("a")] }] },
            { "id": "ai", "label": "AI", "groups": [{ "label": "Tags", "fields": [switch("b")] }] }
        ] }]);
        write_addon(&dir, "importer", m.clone());
        let (addons, invalid) = load_dir(&dir).unwrap();
        assert!(invalid.is_empty(), "{invalid:?}");
        assert_eq!(addons[0].manifest.fields().count(), 2);

        m["settings"] = serde_json::json!([{ "section": "library", "groups": [{ "label": "G", "fields": [switch("a")] }], "tabs": [
            { "id": "x", "label": "" },
            { "id": "x", "label": "Two", "entry": "ui/missing.html", "groups": [{ "label": "G", "fields": [switch("a")] }] }
        ] }, { "section": "rules", "tabs": [{ "label": "Only", "entry": "ui/settings.html" }] }]);
        write_addon(&dir, "importer", m);
        let (_, invalid) = load_dir(&dir).unwrap();
        // tabs beside groups, an empty tab label, a tab with nothing, a missing page, a single tab, "x" twice, "a" twice
        assert_eq!(invalid[0].errors.len(), 7, "{:?}", invalid[0].errors);
    }

    #[test]
    fn a_missing_folder_means_no_addons_and_a_missing_page_is_an_error() {
        assert!(load_dir(&temp_dir("none").join("addons")).unwrap().0.is_empty());
        let dir = temp_dir("page");
        write_addon(&dir, "importer", manifest("importer"));
        fs::remove_file(dir.join("importer/ui/settings.html")).unwrap();
        assert!(load_dir(&dir).unwrap().1[0].errors[0].contains("doesn't exist"));
    }

    #[test]
    fn only_plain_https_hosts_pass() {
        assert_eq!(https_host("https://API.github.com/repos/x?y#z").as_deref(), Some("api.github.com"));
        for bad in ["http://api.github.com/", "https://user@host/", "https://host:8080/", "https:///x", "ftp://x"] {
            assert_eq!(https_host(bad), None, "{bad}");
        }
    }

    #[test]
    fn github_must_be_a_repository_address() {
        assert_eq!(github_repo("https://github.com/DigitaleJungle/koldron-kolly-ai/").as_deref(), Some("DigitaleJungle/koldron-kolly-ai"));
        for bad in ["http://github.com/a/b", "https://github.com/a", "https://github.com/a/b/releases", "https://github.com/../b", "https://example.com/a/b"] {
            assert_eq!(github_repo(bad), None, "{bad}");
        }
        let dir = temp_dir("github");
        let mut m = manifest("importer");
        m["github"] = "https://github.com/me/importer".into();
        write_addon(&dir, "importer", m.clone());
        assert_eq!(load_dir(&dir).unwrap().0.len(), 1);
        m["github"] = "https://github.com/me".into();
        write_addon(&dir, "importer", m.clone());
        assert!(load_dir(&dir).unwrap().1[0].errors[0].contains("github"));
        m["github"] = "https://github.com/me/importer".into();
        m["version"] = "1.2".into();
        write_addon(&dir, "importer", m);
        assert!(load_dir(&dir).unwrap().1[0].errors[0].starts_with("version"));
    }
}
