// The window's side of the addon message API (addons/addons.md): maps an addon frame's call to a command. Permissions
// are checked in Rust, so nothing here decides what an addon may do.
import type { Character } from "$lib/api/characters";
import { forgetPictures } from "$lib/stores/monsterPictures";
import { respond, sendRequest } from "$lib/stores/addonRequests";
import { setSearchVisible } from "$lib/stores/addonSearch.svelte";
import {
  addonAddFolder,
  addonCampaigns,
  addonHomebrewDraft,
  addonHomebrewPicture,
  addonCharacters,
  addonDeleteFile,
  addonGetFile,
  addonListFiles,
  addonPutFile,
  addonRevealFile,
  addonHashFile,
  addonDownloadFile,
  addonSecretGet,
  addonSetSearch,
  addonQuerySearch,
  addonReadEntry,
  addonReadCampaign,
  addonSecretSet,
  addonSecretDelete,
  addonSetCampaignVisible,
  addonSetLibraryVisible,
  addonFolders,
  addonReadFile,
  addonReadOpened,
  addonOpenFiles,
  addonPutImages,
  addonRemoveFolder,
  addonSaveFile,
  addonScanFolder,
  addonFetch,
  addonCheckPackProgress,
  addonInstallPack,
  addonOpenExternal,
  addonAuthSignIn,
  addonAuthCancel,
  addonCheckRequest,
  addonPacks,
  addonPickFile,
  addonRemovePack,
  addonSaveCharacter,
  addonSetCharacterPicture,
  addonSettingsGet,
  addonSettingsSave,
  addonStorageGet,
  addonStorageSet,
  type NewPack,
} from "$lib/api/addons";

/** A call from an addon frame: `{ koldron: 1, id, call, args }`. It's answered with `{ koldron: 1, id, ok, result | error }`. */
export type AddonCall = { koldron: 1; id: number; call: string; args?: unknown[] };

export function isCall(data: unknown): data is AddonCall {
  const d = data as AddonCall | null;
  return d?.koldron === 1 && typeof d.id === "number" && typeof d.call === "string" && (d.args === undefined || Array.isArray(d.args));
}

/** What `ui.openEntry` opens: a pack entry, as `search.query` gives it (a rule section has its chapter); a campaign's
 * character, encounter or session (`index` its id); or an addon's place (`kind` `addon:<id>`, `pack` its id): its campaign
 * screen in `campaign`, else its Library tab, at `state`. */
export type EntryPlace = { kind: string; pack: string; index: string; chapterIndex: string | null; campaign: string | null; state: string | null };

/** What the frame around the addon does for it. */
export type FrameHost = {
  /** A page out of sight (a background page): it can't open links, so it can't fill the browser unseen. */
  hidden: boolean;
  setHeight: (px: number) => void;
  packsChanged: () => void;
  /** `packs.setProgress`, checked: shows (or with null clears) progress in that pack's Settings → Rules row. */
  packProgress: (pack: string, progress: { name: string; fraction: number | null; text: string } | null) => void;
  charactersChanged: () => void;
  theme: () => string;
  close: () => void;
  notify: (message: string) => void;
  /** `ui.navigate`: moves the app to this state of the addon's Library tab. Only that page's host can; others throw. */
  navigate: (state: string | null, replace: boolean) => Promise<void>;
  /** The addon's Library tab was shown or hidden. */
  libraryVisible: (visible: boolean) => void;
  /** The addon's campaign screen was shown or hidden in a campaign. */
  campaignVisible: (campaign: string, visible: boolean) => void;
  /** `ui.setSidebarButton`: shows or hides the Library header's sidebar button. Only that page's host can; others throw. */
  sidebarButton: (shown: boolean) => void;
  /** `ui.openLibrary`: opens the addon's Library tab at a state (as `ui.navigate`). Only its Start, preview and Home pages can. */
  openLibrary: (state: string | null) => Promise<void>;
  /** `ui.openCampaignScreen`: opens the addon's campaign screen in a campaign at a state. Only its Start, preview,
   * Home and world pages can, and only where that screen is shown. */
  openCampaignScreen: (campaign: string, state: string | null) => Promise<void>;
  /** The campaign the DM is working in, which `campaign.read` reads with less; null outside any. */
  openCampaign: () => string | null;
  /** `ui.openEntry`: opens an entry, a campaign's item or an addon's place. Only its `search` page's host can; others throw. */
  openEntry: (entry: EntryPlace) => Promise<void>;
  /** `ui.openSearch`: opens the search screen with this text. Only its `search` page's host can; others throw. */
  openSearch: (text: string) => Promise<void>;
  /** `ui.setBadge`: a dot on the addon's button in the global search until its popup shows. Only that page's host can; others throw. */
  setBadge: () => void;
  /** `world.setPicture`: stores a picture for the NPC or location open in the editor. Only its `world` page's host can;
   *  others throw. */
  worldPicture: (campaign: string, kind: string, id: string, slot: string, bytes: Uint8Array) => Promise<void>;
  /** `homebrew.openDraft`, checked: opens the Homebrew form for a new chapter (`rules`) or entry of `kind`, filled
   *  with `draft`, beside the addon's Library tab. Only that page's host can; others throw. */
  openHomebrewBeside: (kind: string, draft: Record<string, unknown>) => void;
  /** The form this addon has open beside its tab, if any. */
  homebrewBeside: () => { book: string; kind: string } | null;
  /** `homebrew.fill`, checked: sends fields into that form; with `replace`, they take the place of what's there. */
  fillHomebrew: (fields: Record<string, unknown>, replace?: boolean) => void;
  /** `ui.setUnsaved`: a Settings panel has (or no longer has) unsaved changes. Others throw. */
  unsaved: (has: boolean) => void;
  /** `ui.settingsDone`: a Settings panel saved or discarded, as asked by request `id`; `error` when it couldn't. */
  settingsDone: (id: number, error: string | null) => void;
};

/** The tallest an addon can make its frame, in pixels. */
const MAX_HEIGHT = 4000;
/** The longest message an addon can show. */
const MAX_NOTICE = 200;
/** The longest name or text `packs.setProgress` shows. */
const MAX_PROGRESS_TEXT = 100;
/** `packs.setProgress`: the number of the latest call per addon and pack. */
const latestProgress = new Map<string, number>();
/** The longest state `ui.navigate` keeps in the address. */
const MAX_STATE = 2000;
function checkState(call: string, state: unknown): asserts state is string | null {
  if (state !== null && typeof state !== "string") throw new Error(`${call} needs a string or null as the state.`);
  if (state !== null && state.length > MAX_STATE) throw new Error(`${call} takes a state of at most ${MAX_STATE} characters.`);
}
/** An id as the app makes them (it goes into the address). */
const isId = (v: unknown): v is string => typeof v === "string" && /^[a-z0-9-]{1,100}$/.test(v);
const CAMPAIGN_KINDS = ["characters", "encounters", "sessions"];
const ADDON_KIND = "addon:";
/** The largest body `net.fetch` sends (as Rust's MAX_SEND), and the largest request or answer between addons. */
const MAX_SEND = 50 * 1024 * 1024;

/** About how large a message is: its JSON, plus the bytes of any binary data in it. */
export function messageSize(value: unknown): number {
  let binary = 0;
  const text = JSON.stringify(value ?? null, (_key, v) => {
    if (v instanceof ArrayBuffer || ArrayBuffer.isView(v)) {
      binary += v.byteLength;
      return null;
    }
    return v;
  });
  return binary + (text?.length ?? 0);
}

export async function answer(addon: string, call: string, args: unknown[], host: FrameHost): Promise<unknown> {
  switch (call) {
    case "packs.list":
      return addonPacks(addon);
    case "packs.install": {
      const installed = await addonInstallPack(addon, args[0] as NewPack);
      host.packsChanged();
      return installed;
    }
    case "packs.remove":
      await addonRemovePack(addon, String(args[0]));
      host.packsChanged();
      return null;
    case "packs.setProgress": {
      const [pack, p] = [String(args[0] ?? ""), args[1] as { name?: unknown; fraction?: unknown; text?: unknown } | null];
      const fraction = p?.fraction ?? null;
      if (p !== null && (typeof p !== "object" || (fraction !== null && (typeof fraction !== "number" || !(fraction >= 0 && fraction <= 1)))))
        throw new Error("packs.setProgress needs a pack id and { name, fraction (0–1 or null), text }, or null.");
      // Each call waits for Rust's check; only the latest per pack is shown, so a quick set-then-clear can't end set.
      const key = `${addon}/${pack}`;
      const mine = (latestProgress.get(key) ?? 0) + 1;
      latestProgress.set(key, mine);
      await addonCheckPackProgress(addon, pack);
      if (latestProgress.get(key) !== mine) return null;
      const short = (v: unknown) => [...String(v ?? "")].slice(0, MAX_PROGRESS_TEXT).join("");
      host.packProgress(pack, p && { name: short(p.name) || pack, fraction: fraction as number | null, text: short(p.text) });
      return null;
    }
    case "packs.putImages": {
      const images = args[1];
      if (!Array.isArray(images) || images.some((i) => typeof i?.path !== "string" || !(i?.bytes instanceof ArrayBuffer)))
        throw new Error("packs.putImages needs a pack id and a list of { path, bytes } with each image as an ArrayBuffer.");
      if (images.some((i) => !/^[ -~]+$/.test(i.path))) throw new Error("packs.putImages takes plain ASCII paths.");
      const total = images.reduce((sum, i) => sum + i.bytes.byteLength, 0);
      // Same limit as Rust's MAX_BATCH, checked here too so a too-large call never builds its buffer.
      if (total > 100 * 1024 * 1024) throw new Error("packs.putImages takes at most 100 MB of images at once.");
      const body = new Uint8Array(total);
      let at = 0;
      for (const i of images) {
        body.set(new Uint8Array(i.bytes), at);
        at += i.bytes.byteLength;
      }
      await addonPutImages(addon, String(args[0]), images.map((i) => ({ path: i.path, size: i.bytes.byteLength })), body);
      forgetPictures(); // the encounter screens ask again: a picture may be there now
      return null;
    }
    case "net.fetch": {
      const options = args[1] ?? {};
      if (typeof options !== "object") throw new Error("net.fetch's options are an object.");
      const { method, headers = {}, body, errors } = options as { method?: unknown; headers?: unknown; body?: unknown; errors?: unknown };
      if (typeof headers !== "object" || headers === null || Array.isArray(headers)) throw new Error("net.fetch's headers are an object of names and values.");
      if (errors !== undefined && errors !== "return") throw new Error('net.fetch\'s errors option is "return".');
      let bytes = new Uint8Array(0);
      if (typeof body === "string") bytes = new TextEncoder().encode(body);
      else if (body instanceof ArrayBuffer) bytes = new Uint8Array(body);
      else if (body !== undefined) throw new Error("net.fetch's body is a string or an ArrayBuffer.");
      if (bytes.byteLength > MAX_SEND) throw new Error("net.fetch sends a body of at most 50 MB.");
      const pairs = Object.entries(headers).map(([name, value]): [string, string] => [name, String(value)]);
      const keepErrors = errors === "return";
      const fetched = await addonFetch(addon, { url: String(args[0]), method: method === undefined ? undefined : String(method), headers: pairs, keepErrors }, bytes);
      if (!keepErrors) return fetched;
      return { status: new DataView(fetched).getUint16(0), body: fetched.slice(2) };
    }
    case "files.pickFile": {
      const bytes = await addonPickFile(addon, Array.isArray(args[0]) ? args[0].map(String) : []);
      return bytes.byteLength > 0 ? bytes : null;
    }
    case "files.open":
      return addonOpenFiles(addon, Array.isArray(args[0]) ? args[0].map(String) : []);
    case "files.read": {
      const [offset, length] = [Number(args[1]), Number(args[2])];
      if (!Number.isSafeInteger(offset) || !Number.isSafeInteger(length) || offset < 0 || length < 0) throw new Error("files.read needs a byte offset and length.");
      return addonReadOpened(addon, String(args[0]), offset, length);
    }
    case "files.saveFile": {
      if (!(args[1] instanceof ArrayBuffer)) throw new Error("files.saveFile needs the file as an ArrayBuffer.");
      return addonSaveFile(addon, String(args[0] ?? ""), new Uint8Array(args[1]));
    }
    case "folders.list":
      return addonFolders(addon);
    case "folders.add":
      return addonAddFolder(addon);
    case "folders.remove":
      await addonRemoveFolder(addon, String(args[0]));
      return null;
    case "folders.scan":
      return addonScanFolder(addon, String(args[0]));
    case "folders.read": {
      const [offset, length] = [Number(args[2]), Number(args[3])];
      if (!Number.isSafeInteger(offset) || !Number.isSafeInteger(length) || offset < 0 || length < 0) throw new Error("folders.read needs a byte offset and length.");
      return addonReadFile(addon, String(args[0]), String(args[1]), offset, length);
    }
    case "folders.reveal":
      await addonRevealFile(addon, String(args[0]), String(args[1]));
      return null;
    case "folders.hash":
      return addonHashFile(addon, String(args[0]), String(args[1]));
    case "folders.download":
      return addonDownloadFile(addon, String(args[0]), String(args[1]), String(args[2]));
    case "search.setEntries":
      if (!Array.isArray(args[0])) throw new Error("search.setEntries needs a list of entries.");
      await addonSetSearch(addon, args[0]);
      return null;
    case "search.query": {
      const [query, limit = 20, kinds = null] = args;
      if (typeof query !== "string") throw new Error("search.query needs the words to find as a string.");
      if (!Number.isInteger(limit) || (limit as number) < 1 || (limit as number) > 300) throw new Error("search.query gives 1 to 300 results.");
      if (kinds !== null && !(Array.isArray(kinds) && kinds.every((k) => typeof k === "string"))) throw new Error("search.query needs its kinds as a list of strings.");
      return addonQuerySearch(addon, query, limit as number, kinds);
    }
    case "packs.readEntry": {
      const [kind, pack, index] = args;
      if (![kind, pack, index].every((v) => typeof v === "string")) throw new Error("packs.readEntry needs a kind, a pack and an index.");
      return addonReadEntry(addon, kind as string, pack as string, index as string);
    }
    case "campaign.read": {
      const [campaign, what] = args;
      if (typeof campaign !== "string" || typeof what !== "string") throw new Error("campaign.read needs a campaign id and what to read.");
      return addonReadCampaign(addon, campaign, what, campaign === host.openCampaign());
    }
    case "ui.openEntry": {
      const { kind, pack, index, chapterIndex = null, campaign = null, state = null } = (args[0] ?? {}) as Record<string, unknown>;
      if (typeof kind === "string" && kind.startsWith(ADDON_KIND)) {
        if (campaign !== null && !isId(campaign)) throw new Error("ui.openEntry needs a campaign id or null.");
        checkState("ui.openEntry", state);
        const target = kind.slice(ADDON_KIND.length);
        await addonCheckRequest(addon, target); // only an addon it may talk to: the state is a message to it
        await host.openEntry({ kind, pack: target, index: "", chapterIndex: null, campaign, state });
        return null;
      }
      if (typeof kind === "string" && CAMPAIGN_KINDS.includes(kind)) {
        if (!isId(campaign) || !isId(index)) throw new Error("ui.openEntry needs a campaign id, and the item's id as its index.");
        await host.openEntry({ kind, pack: "", index, chapterIndex: null, campaign, state: null });
        return null;
      }
      const text = (v: unknown): v is string => typeof v === "string" && v.length > 0 && v.length <= 200;
      if (!text(kind) || !text(pack) || !text(index) || !(chapterIndex === null || text(chapterIndex))) throw new Error("ui.openEntry needs a result of search.query.");
      await host.openEntry({ kind, pack, index, chapterIndex, campaign: null, state: null });
      return null;
    }
    case "ui.setBadge":
      host.setBadge();
      return null;
    case "ui.openSearch": {
      const text = args[0];
      if (typeof text !== "string" || !text.trim() || text.length > MAX_STATE) throw new Error(`ui.openSearch needs a text of 1–${MAX_STATE} characters.`);
      await host.openSearch(text);
      return null;
    }
    case "secrets.get":
      return addonSecretGet(addon, String(args[0]));
    case "secrets.set":
      if (typeof args[1] !== "string") throw new Error("secrets.set needs the secret as a string.");
      await addonSecretSet(addon, String(args[0]), args[1]);
      return null;
    case "secrets.delete":
      await addonSecretDelete(addon, String(args[0]));
      return null;
    case "campaigns.list":
      return addonCampaigns(addon);
    case "homebrew.openDraft": {
      const [kind, draft] = args;
      if (typeof kind !== "string" || typeof draft !== "object" || draft === null || Array.isArray(draft)) {
        throw new Error("homebrew.openDraft needs a kind and the draft as an object.");
      }
      await addonHomebrewDraft(addon, kind, draft as Record<string, unknown>);
      host.openHomebrewBeside(kind, draft as Record<string, unknown>);
      return null;
    }
    case "homebrew.fill": {
      const fields = args[0];
      if (typeof fields !== "object" || fields === null || Array.isArray(fields)) throw new Error("homebrew.fill needs the fields as an object.");
      const open = host.homebrewBeside();
      if (!open) throw new Error("No homebrew form is open beside this page.");
      await addonHomebrewDraft(addon, open.kind, fields as Record<string, unknown>);
      host.fillHomebrew(fields as Record<string, unknown>);
      return null;
    }
    case "homebrew.setPicture": {
      if (!(args[0] instanceof ArrayBuffer)) throw new Error("homebrew.setPicture needs the picture as an ArrayBuffer.");
      const open = host.homebrewBeside();
      if (!open) throw new Error("No homebrew form is open beside this page.");
      if (!open.book) throw new Error("The form has no homebrew book yet. Pick one in the form first.");
      const image = await addonHomebrewPicture(addon, open.book, new Uint8Array(args[0]));
      // Kept for the book the form had; another picked meanwhile doesn't have it.
      if (host.homebrewBeside()?.book !== open.book) throw new Error("The form's book changed. Select the picture again.");
      host.fillHomebrew({ image }, true);
      return null;
    }
    case "world.setPicture": {
      const [campaign, kind, id, slot, bytes] = args;
      if (![campaign, kind, id, slot].every((a) => typeof a === "string")) throw new Error("world.setPicture needs a campaign, kind, id and slot.");
      if (!(bytes instanceof ArrayBuffer)) throw new Error("world.setPicture needs the picture as an ArrayBuffer.");
      await host.worldPicture(campaign as string, kind as string, id as string, slot as string, new Uint8Array(bytes));
      return null;
    }
    case "characters.list":
      return addonCharacters(addon, String(args[0]));
    case "characters.save": {
      const saved = await addonSaveCharacter(addon, String(args[0]), args[1] as Character);
      host.charactersChanged();
      return saved;
    }
    case "characters.setPicture": {
      const bytes = args[2] instanceof ArrayBuffer ? new Uint8Array(args[2]) : args[2];
      if (!(bytes instanceof Uint8Array)) throw new Error("characters.setPicture needs the picture as an ArrayBuffer.");
      const saved = await addonSetCharacterPicture(addon, String(args[0]), String(args[1]), bytes);
      host.charactersChanged();
      return saved;
    }
    case "settings.get":
      return addonSettingsGet(addon);
    case "settings.set": {
      const values = args[0];
      if (typeof values !== "object" || values === null || Array.isArray(values)) throw new Error("settings.set needs the values as an object.");
      await addonSettingsSave(addon, values as Record<string, unknown>, {});
      return null;
    }
    case "storage.get":
      return addonStorageGet(addon);
    case "storage.set":
      await addonStorageSet(addon, args[0] ?? null);
      return null;
    case "storage.putFile": {
      if (!(args[1] instanceof ArrayBuffer)) throw new Error("storage.putFile needs the file as an ArrayBuffer.");
      await addonPutFile(addon, String(args[0]), new Uint8Array(args[1]));
      return null;
    }
    case "storage.getFile": {
      const bytes = await addonGetFile(addon, String(args[0]));
      return bytes.byteLength > 0 ? bytes.slice(1) : null;
    }
    case "storage.deleteFile":
      await addonDeleteFile(addon, String(args[0]));
      return null;
    case "storage.listFiles":
      return addonListFiles(addon);
    case "library.setVisible": {
      if (typeof args[0] !== "boolean") throw new Error("library.setVisible needs true or false.");
      await addonSetLibraryVisible(addon, args[0]);
      host.libraryVisible(args[0]);
      return null;
    }
    case "campaign.setVisible": {
      if (typeof args[0] !== "string" || typeof args[1] !== "boolean") throw new Error("campaign.setVisible needs a campaign id and true or false.");
      await addonSetCampaignVisible(addon, args[0], args[1]);
      host.campaignVisible(args[0], args[1]);
      return null;
    }
    case "ui.navigate": {
      const state = args[0] ?? null;
      checkState("ui.navigate", state);
      await host.navigate(state, args[1] === true);
      return null;
    }
    case "ui.openLibrary": {
      const state = args[0] ?? null;
      checkState("ui.openLibrary", state);
      await host.openLibrary(state);
      return null;
    }
    case "search.setVisible": {
      if (typeof args[0] !== "boolean") throw new Error("search.setVisible needs true or false.");
      setSearchVisible(addon, args[0]);
      return null;
    }
    case "ui.openCampaignScreen": {
      const [campaign, state = null] = args;
      if (!isId(campaign)) throw new Error("ui.openCampaignScreen needs a campaign id.");
      checkState("ui.openCampaignScreen", state);
      await host.openCampaignScreen(campaign, state);
      return null;
    }
    case "ui.setSidebarButton": {
      if (typeof args[0] !== "boolean") throw new Error("ui.setSidebarButton needs true or false.");
      host.sidebarButton(args[0]);
      return null;
    }
    case "ui.setUnsaved":
      if (typeof args[0] !== "boolean") throw new Error("ui.setUnsaved needs true or false.");
      host.unsaved(args[0]);
      return null;
    case "ui.settingsDone": {
      const [request, error] = [args[0], args[1] ?? null];
      if (!Number.isSafeInteger(request)) throw new Error("ui.settingsDone needs the request's id.");
      if (error !== null && typeof error !== "string") throw new Error("ui.settingsDone's error is a string or null.");
      host.settingsDone(request as number, error === null ? null : error.slice(0, MAX_NOTICE));
      return null;
    }
    case "ui.setHeight": {
      const px = Number(args[0]);
      if (!Number.isFinite(px)) throw new Error("ui.setHeight needs a number of pixels.");
      host.setHeight(Math.min(Math.max(Math.round(px), 0), MAX_HEIGHT));
      return null;
    }
    case "ui.openExternal":
      if (host.hidden) throw new Error("ui.openExternal works only from a page on screen.");
      if (typeof args[0] !== "string") throw new Error("ui.openExternal needs an https:// address.");
      await addonOpenExternal(addon, args[0]);
      return null;
    case "auth.signIn":
      if (host.hidden) throw new Error("auth.signIn works only from a page on screen.");
      if (typeof args[0] !== "string") throw new Error("auth.signIn needs an https:// address.");
      return addonAuthSignIn(addon, args[0]);
    case "auth.cancel":
      await addonAuthCancel(addon);
      return null;
    case "addons.request": {
      const [target, message = null] = args;
      if (typeof target !== "string") throw new Error("addons.request needs an addon id.");
      if (messageSize(message) > MAX_SEND) throw new Error("addons.request sends at most 50 MB.");
      await addonCheckRequest(addon, target);
      return sendRequest(addon, target, message);
    }
    case "addons.respond": {
      const [request, result = null, error = null] = args;
      if (!host.hidden) throw new Error("addons.respond works only from the background page.");
      if (!Number.isSafeInteger(request)) throw new Error("addons.respond needs the request's id.");
      if (error !== null && typeof error !== "string") throw new Error("addons.respond's error is a string or null.");
      if (messageSize(result) > MAX_SEND) throw new Error("addons.respond answers with at most 50 MB.");
      respond(addon, request as number, result, error === null ? null : error.slice(0, MAX_NOTICE));
      return null;
    }
    case "ui.theme":
      return host.theme();
    case "ui.close":
      host.close();
      return null;
    case "ui.notify": {
      const message = String(args[0] ?? "").trim();
      if (message) host.notify([...message].slice(0, MAX_NOTICE).join(""));
      return null;
    }
    default:
      throw new Error(`Unknown call "${call}".`);
  }
}
