import { invoke } from "@tauri-apps/api/core";
import type { Picture } from "./campaigns";
import type { Character } from "./characters";
import type { PackSummary } from "./packs";
import type { QueryHit } from "./search";

/** Mirrors `AddonSummary` in src-tauri/src/commands/addons.rs. An addon with `errors` isn't loaded. */
export type AddonSummary = {
  id: string;
  name: string;
  version: string;
  license: string;
  /** Its parts of Settings sections, at most one per section; `label`: its tab's name in Integrations. */
  settings: SettingsPanel[];
  /** An item in the Characters screen's Add character menu, opening `entry` in a dialog; `owns`: the fields of the
   * characters it adds that it keeps up to date (the app can't change those while the addon is loaded). */
  characters: { label: string; entry: string; owns: string[] } | null;
  /** A page that runs hidden as long as the app is open. */
  background: string | null;
  /** A page on the Start screen, beside the campaigns; it sets its own height (0 hides it). */
  start: string | null;
  /** A page shown in the search preview pane for the addon's results (`{ id, state }` in its context). */
  preview: string | null;
  /** A tab in the app-wide Library labelled `label`, showing the page `entry`; `sidebar`: the header can hide its side
   * column (`sidebarHidden` in the page's context). */
  library: { label: string; entry: string; sidebar: boolean } | null;
  /** Whether that tab is shown (the addon's `library.setVisible`). */
  libraryVisible: boolean;
  /** A widget on a campaign's Home labelled `label`, showing `entry` (`{ campaign, width }` in its context). */
  home: { label: string; entry: string } | null;
  /** A screen in every campaign's sidebar labelled `label` with the icon `icon` (a Tabler name, or an .svg file in the
   * addon folder: its text is `campaignIconSvg`), showing `entry`;
   * `sidebar`: the campaign header can hide its side column (`sidebarHidden` in the page's context). */
  campaign: { label: string; icon: string; entry: string; sidebar: boolean; visible: boolean } | null;
  campaignIconSvg: string | null;
  /** A tab in the NPC and location editors labelled `label` with the icon `icon` (a Tabler name, or an .svg file in the
   * addon folder: its text is `worldIconSvg`), showing `entry` (`{ campaign, kind, id, name }` in its context). */
  world: { label: string; icon: string; entry: string } | null;
  worldIconSvg: string | null;
  /** A button in the app's search fields named `label` with the icon `icon` (a Tabler name, or an .svg file in the addon
   * folder: its text is `searchIconSvg`), which asks the addon; `class` is on the field while the button is on.
   * `entry`: the page in the popup under the global search, which gets the text typed there. */
  search: { label: string; icon: string; class: string | null; entry: string | null } | null;
  searchIconSvg: string | null;
  /** Whether it also shows in a campaign's own lists (`search:campaign`). */
  searchCampaign: boolean;
  /** Buttons named `label` with the Tabler icon `icon`, in the header of a campaign's `screen`; its background page answers. */
  header: { id: string; label: string; icon: string; screen: "home" | "characters" | "encounters" | "sessions" }[];
  /** Its CSS for the app's own window (`applyAddonStyles`). */
  styleCss: string | null;
  /** The campaigns the addon showed (true) or hid (false) that screen in (`campaign.setVisible`); others follow its
   * `visible`. */
  campaignVisibility: Record<string, boolean>;
  licenseText: string | null;
  errors: string[];
  /** Whether the user has it enabled; a disabled one isn't loaded on the next start. */
  enabled: boolean;
  /** The version running this session; null when it isn't (disabled, invalid, or installed since start). */
  loadedVersion: string | null;
  /** Uninstalled since start: its pages and calls stop at once, the rest goes on the restart. */
  removed: boolean;
};

/** Mirrors `Panel` in src-tauri/src/addons.rs: an addon's part of a Settings section, its page (`entry`, untitled)
 *  over its `groups`, or over its `tabs` (each with a page, told `?tab=<id>`, and groups of its own). */
export type SettingsPanel = { section: string; entry: string | null; label: string | null; groups: SettingsGroup[]; tabs: SettingsTab[] };
export type SettingsTab = { id: string | null; label: string; entry: string | null; groups: SettingsGroup[] };
/** A titled card: declared (`fields`, drawn by the app) or custom (`entry`, the addon's page, told `?group=<id>`). */
export type SettingsGroup = { id: string | null; label: string; fields: SettingsField[] | null; entry: string | null };
/** Mirrors `Field`. */
export type SettingsField = {
  id: string;
  type: "switch" | "choice" | "number" | "text" | "secret" | "button";
  label: string;
  help: string | null;
  info: string | null;
  options: { value: string; label: string }[] | null;
  min: number | null;
  max: number | null;
  unit: string | null;
  maxLength: number | null;
};

/** The addon's part of a Settings section, if it has one there. */
export const panelIn = (addon: AddonSummary, section: string) => addon.settings.find((p) => p.section === section);

/** Mirrors `NewPack` in src-tauri/src/packs.rs: the manifest, and each data file by its path. */
export type NewPack = { manifest: unknown; files: Record<string, unknown>; images?: unknown; license?: string };

/** Mirrors `PickedFile`: a path inside the picked folder, and the text when the file is UTF-8 text. */
export type PickedFile = { path: string; text: string | null };

/** The addons in the data folder as it is now, valid ones first, then the ones uninstalled since start. Rejects with
 * a StorageError. */
export function listAddons(): Promise<AddonSummary[]> {
  return invoke("list_addons");
}

/** Mirrors `StagedAddon`: a picked .zip, unzipped and checked, waiting to be installed. `replaces`: the version of
 * the installed addon with this id ("" when unreadable), or null when there's none; `added`: its permissions that
 * addon didn't have. */
export type StagedAddon = { id: string; name: string; version: string; permissions: string[]; replaces: string | null; added: string[] };

/** The user picks an addon's .zip; null when cancelled. Rejects with a StorageError when it isn't a valid addon. */
export function stageAddon(): Promise<StagedAddon | null> {
  return invoke("stage_addon");
}

/** Mirrors `AddonUpdate`: a newer release in the addon's GitHub repository; `notes`: its release notes (Markdown). */
export type AddonUpdate = { id: string; version: string; notes: string };

/** The installed addons whose GitHub repository has a newer release; one that can't be asked is left out. */
export function checkAddonUpdates(): Promise<AddonUpdate[]> {
  return invoke("check_addon_updates");
}

/** Downloads an addon's update and stages it like a picked .zip. Rejects with a StorageError. */
export function stageAddonUpdate(id: string): Promise<StagedAddon> {
  return invoke("stage_addon_update", { id });
}

/** Skip version: that version of the addon isn't offered again (a newer one is). */
export function skipAddonUpdate(id: string, version: string): Promise<void> {
  return invoke("skip_addon_update", { id, version });
}

/** Installs the addon staged as `id` (replacing the installed one, its saved data kept); it loads after a restart. */
export function installStagedAddon(id: string): Promise<void> {
  return invoke("install_staged_addon", { id });
}

/** Throws away the addon staged as `id`, or every staged one without an id. */
export function discardStagedAddon(id?: string): Promise<void> {
  return invoke("discard_staged_addon", { id: id ?? null });
}

/** Takes effect on the next start. */
export function setAddonEnabled(id: string, enabled: boolean): Promise<void> {
  return invoke("set_addon_enabled", { id, enabled });
}

/** Takes effect on the next start. `deleteData`: its saved data and secrets go too; packs it installed stay. */
export function uninstallAddon(id: string, deleteData: boolean): Promise<void> {
  return invoke("uninstall_addon", { id, deleteData });
}

export function restartApp(): Promise<void> {
  return invoke("restart_app");
}

/** Where an addon's page is served: `koldron-addon://localhost/…`, which Windows (WebView2) spells as http. */
export function addonUrl(addon: string, path: string): string {
  const base = navigator.userAgent.includes("Windows") ? "http://koldron-addon.localhost" : "koldron-addon://localhost";
  return `${base}/${addon}/${path}`;
}

// The calls below are made on an addon's behalf; Rust checks each against that addon's permissions.

export function addonPacks(addon: string): Promise<PackSummary[]> {
  return invoke("addon_packs", { addon });
}

export function addonInstallPack(addon: string, pack: NewPack): Promise<PackSummary> {
  return invoke("addon_install_pack", { addon, pack });
}

export function addonRemovePack(addon: string, pack: string): Promise<void> {
  return invoke("addon_remove_pack", { addon, pack });
}

/** Resolves when the addon may show progress on that pack (`packs.setProgress`). */
export function addonCheckPackProgress(addon: string, pack: string): Promise<void> {
  return invoke("addon_check_pack_progress", { addon, pack });
}

export type FetchOptions = { url: string; method?: string; headers: [string, string][]; keepErrors: boolean };

/** `method`: GET (the default) or POST; only a POST has a `body`. With `keepErrors`, an error status is an answer too:
 * the status comes first, as two big-endian bytes. */
export function addonFetch(addon: string, options: FetchOptions, body: Uint8Array): Promise<ArrayBuffer> {
  // URL-encoded: a header value is plain ASCII.
  return invoke("addon_fetch", body, { headers: { addon, options: encodeURIComponent(JSON.stringify(options)) } });
}

/** Empty when the user cancelled. */
export function addonPickFile(addon: string, extensions: string[]): Promise<ArrayBuffer> {
  return invoke("addon_pick_file", { addon, extensions });
}

/** Null when the user cancelled. */
export function addonPickFolder(addon: string): Promise<PickedFile[] | null> {
  return invoke("addon_pick_folder", { addon });
}

export function addonCharacters(addon: string, campaign: string): Promise<Character[]> {
  return invoke("addon_characters", { addon, campaign });
}

export function addonSaveCharacter(addon: string, campaign: string, character: Character): Promise<Character> {
  return invoke("addon_save_character", { addon, campaign, character });
}

export function addonSetCharacterPicture(addon: string, campaign: string, id: string, bytes: Uint8Array): Promise<Character> {
  return invoke("addon_set_character_picture", { addon, campaign, id, bytes: Array.from(bytes) });
}

/** `settings.get`: the addon's declared settings, defaults filled in, secrets left out. */
export function addonSettingsGet(addon: string): Promise<Record<string, unknown>> {
  return invoke("addon_settings_get", { addon });
}

/** The addon's declared secret fields that have a secret saved (never the secrets). */
export function addonSettingsSecrets(addon: string): Promise<string[]> {
  return invoke("addon_settings_secrets", { addon });
}

/** Saves changed declared settings: `values` by field id, `secrets` a new secret or null to remove it. */
export function addonSettingsSave(addon: string, values: Record<string, unknown>, secrets: Record<string, string | null>): Promise<void> {
  return invoke("addon_settings_save", { addon, values, secrets });
}

export function addonStorageGet(addon: string): Promise<unknown> {
  return invoke("addon_storage_get", { addon });
}

export function addonStorageSet(addon: string, value: unknown): Promise<void> {
  return invoke("addon_storage_set", { addon, value });
}

/** Mirrors `FolderSummary`: a folder the user gave the addon; its path stays in Rust. */
export type AddonFolder = { id: string; name: string };
/** Mirrors `ScannedFile`. */
export type ScannedFile = { path: string; size: number; modified: number };

export function addonFolders(addon: string): Promise<AddonFolder[]> {
  return invoke("addon_folders", { addon });
}

/** Null when the user cancelled. */
export function addonAddFolder(addon: string): Promise<AddonFolder | null> {
  return invoke("addon_add_folder", { addon });
}

export function addonRemoveFolder(addon: string, folder: string): Promise<void> {
  return invoke("addon_remove_folder", { addon, folder });
}

export function addonScanFolder(addon: string, folder: string): Promise<ScannedFile[]> {
  return invoke("addon_scan_folder", { addon, folder });
}

export function addonReadFile(addon: string, folder: string, path: string, offset: number, length: number): Promise<ArrayBuffer> {
  return invoke("addon_read_file", { addon, folder, path, offset, length });
}

/** Mirrors `OpenedFile`: a file the user picked with `files.open`, known to the addon by its id. */
export type OpenedFile = { id: string; name: string; size: number };

/** Null when the user cancelled. */
export function addonOpenFiles(addon: string, extensions: string[]): Promise<OpenedFile[] | null> {
  return invoke("addon_open_files", { addon, extensions });
}

export function addonReadOpened(addon: string, id: string, offset: number, length: number): Promise<ArrayBuffer> {
  return invoke("addon_read_opened", { addon, id, offset, length });
}

/** The images go as the raw request body, one after another; `files` lists each one's path and size in that order
 *  (plain ASCII, checked in Rust). */
export function addonPutImages(addon: string, pack: string, files: { path: string; size: number }[], bytes: Uint8Array): Promise<void> {
  return invoke("addon_put_images", bytes, { headers: { addon, pack, files: JSON.stringify(files) } });
}

/** False when the user cancelled. */
export function addonSaveFile(addon: string, name: string, bytes: Uint8Array): Promise<boolean> {
  return invoke("addon_save_file", { addon, name, bytes: Array.from(bytes) });
}

/** Mirrors `StoredFile`: one of the addon's own files (`storage.putFile`). */
export type StoredFile = { name: string; size: number; modified: number };

/** The bytes go as the raw request body, not JSON (they're saved while reading); the name passed the bridge's
 *  checks in Rust, and both header values are plain ASCII. */
export function addonPutFile(addon: string, name: string, bytes: Uint8Array): Promise<void> {
  return invoke("addon_put_file", bytes, { headers: { addon, name } });
}

/** The file after a leading 1 byte, or empty when there's no such file (so an empty file still differs). */
export function addonGetFile(addon: string, name: string): Promise<ArrayBuffer> {
  return invoke("addon_get_file", { addon, name });
}

export function addonDeleteFile(addon: string, name: string): Promise<void> {
  return invoke("addon_delete_file", { addon, name });
}

export function addonListFiles(addon: string): Promise<StoredFile[]> {
  return invoke("addon_list_files", { addon });
}

export function addonRevealFile(addon: string, folder: string, path: string): Promise<void> {
  return invoke("addon_reveal_file", { addon, folder, path });
}

/** The file's MD5 checksum, lowercase hex. */
export function addonHashFile(addon: string, folder: string, path: string): Promise<string> {
  return invoke("addon_hash_file", { addon, folder, path });
}

/** Downloads `url` to `path` in the folder; resolves to the file's MD5. */
export function addonDownloadFile(addon: string, folder: string, path: string, url: string): Promise<string> {
  return invoke("addon_download_file", { addon, folder, path, url });
}

export function addonSetSearch(addon: string, entries: unknown[]): Promise<void> {
  return invoke("addon_set_search", { addon, entries });
}

export function addonQuerySearch(addon: string, query: string, limit: number, kinds: string[] | null): Promise<QueryHit[]> {
  return invoke("addon_query_search", { addon, query, limit, kinds });
}

/** One entry `search.query` finds, whole, as its pack has it; `related`: what belongs to it (a class's features…). */
export function addonReadEntry(addon: string, kind: string, pack: string, index: string): Promise<{ pack: string; source: string; entry: object; related: object[] }> {
  return invoke("addon_read_entry", { addon, kind, pack, index });
}

/** What a campaign holds (`characters`, `encounters`, `sessions` or `world`), without its pictures. `open`: it's the one
 *  the DM works in; another one needs the permission `campaigns:content`. */
export function addonReadCampaign(addon: string, campaign: string, what: string, open: boolean): Promise<unknown> {
  return invoke("addon_read_campaign", { addon, campaign, what, open });
}

export function addonSecretGet(addon: string, name: string): Promise<string | null> {
  return invoke("addon_secret_get", { addon, name });
}

export function addonSecretSet(addon: string, name: string, value: string): Promise<void> {
  return invoke("addon_secret_set", { addon, name, value });
}

export function addonSecretDelete(addon: string, name: string): Promise<void> {
  return invoke("addon_secret_delete", { addon, name });
}

export function addonSetCampaignVisible(addon: string, campaign: string, visible: boolean): Promise<void> {
  return invoke("addon_set_campaign_visible", { addon, campaign, visible });
}

export function addonSetLibraryVisible(addon: string, visible: boolean): Promise<void> {
  return invoke("addon_set_library_visible", { addon, visible });
}

/** Mirrors `CampaignSummary`: an active campaign as an addon sees it. */
export type AddonCampaign = { id: string; name: string };

export function addonCampaigns(addon: string): Promise<AddonCampaign[]> {
  return invoke("addon_campaigns", { addon });
}


/** `homebrew.setPicture`, checked in Rust (the addon may, the book exists, 20 MB at most): keeps the picture for the
 *  book and returns its name. The bytes go as the raw body. */
export function addonHomebrewPicture(addon: string, book: string, bytes: Uint8Array): Promise<string> {
  return invoke("addon_homebrew_picture", bytes, { headers: { addon, book } });
}

/** `world.setPicture`, checked in Rust (the addon may, 20 MB at most, a picture): stores the picture as the NPC's
 *  portrait (`slot` "portrait"), or a location's new image ("image": add its `name` to the location) or map ("map").
 *  The bytes go as the raw body. */
export function addonSetWorldPicture(addon: string, campaign: string, kind: string, id: string, slot: string, bytes: Uint8Array): Promise<{ name: string; picture: Picture }> {
  return invoke("addon_set_world_picture", bytes, { headers: { addon, campaign, kind, id, slot } });
}

/** `homebrew.openDraft`, checked in Rust: the addon may, and the draft can be opened. */
export function addonHomebrewDraft(addon: string, kind: string, draft: Record<string, unknown>): Promise<void> {
  return invoke("addon_homebrew_draft", { addon, kind, draft });
}

export function addonOpenExternal(addon: string, url: string): Promise<void> {
  return invoke("addon_open_external", { addon, url });
}

/** Mirrors `SignedIn`: where the browser came back to, and the callback's query. */
export type SignedIn = { redirectUri: string; params: Record<string, string> };

export function addonAuthSignIn(addon: string, url: string): Promise<SignedIn> {
  return invoke("addon_auth_sign_in", { addon, url });
}

export function addonAuthCancel(addon: string): Promise<void> {
  return invoke("addon_auth_cancel", { addon });
}

/** `addons.request`, checked in Rust: the addon may ask `target`, and `target` has a background page to answer. */
export function addonCheckRequest(addon: string, target: string): Promise<void> {
  return invoke("addon_check_request", { addon, target });
}
