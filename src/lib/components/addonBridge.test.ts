import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$lib/api/addons", () => ({
  addonPacks: vi.fn(async (addon: string) => [{ id: "srd", addon }]),
  addonInstallPack: vi.fn(async () => ({ id: "home" })),
  addonRemovePack: vi.fn(async () => undefined),
  addonFetch: vi.fn(async () => new ArrayBuffer(3)),
  addonPickFile: vi.fn(async () => new ArrayBuffer(0)),
  addonStorageGet: vi.fn(async () => ({ saved: true })),
  addonStorageSet: vi.fn(async () => undefined),
  addonCharacters: vi.fn(async () => []),
  addonSaveCharacter: vi.fn(async (_a: string, _c: string, character: object) => character),
  addonSetCharacterPicture: vi.fn(async () => ({ id: "c" })),
  addonPutFile: vi.fn(async () => undefined),
  addonGetFile: vi.fn(async (_a: string, name: string) => (name === "gone" ? new ArrayBuffer(0) : new Uint8Array([1, 7, 8]).buffer)),
  addonSetLibraryVisible: vi.fn(async () => undefined),
  addonSecretSet: vi.fn(async () => undefined),
  addonSetSearch: vi.fn(async () => undefined),
  addonQuerySearch: vi.fn(async () => []),
  addonReadEntry: vi.fn(async () => ({})),
  addonReadCampaign: vi.fn(async () => []),
  addonOpenExternal: vi.fn(async () => undefined),
  addonAuthSignIn: vi.fn(async () => ({ redirectUri: "http://127.0.0.1:5/auth/callback", params: { code: "c" } })),
  addonAuthCancel: vi.fn(async () => undefined),
  addonCheckRequest: vi.fn(async (_a: string, target: string) => {
    if (target === "gone") throw new Error("\"gone\" is not installed.");
  }),
  addonSetCampaignVisible: vi.fn(async () => undefined),
  addonPutImages: vi.fn(async () => undefined),
  addonCheckPackProgress: vi.fn(async (_a: string, pack: string) => {
    if (pack === "srd") throw { kind: "invalid", message: "\"srd\" isn't a pack this addon installed." };
  }),
  addonReadOpened: vi.fn(async () => new ArrayBuffer(2)),
  addonHomebrewDraft: vi.fn(async () => undefined),
  addonHomebrewPicture: vi.fn(async () => "homebrew-1.png"),
}));

import { registerBackground } from "$lib/stores/addonRequests";
import { addonAuthSignIn, addonCheckRequest, addonFetch, addonHomebrewDraft, addonHomebrewPicture, addonPutImages, addonReadOpened, addonOpenExternal, addonSetCampaignVisible, addonPutFile, addonSecretSet, addonQuerySearch, addonReadCampaign, addonReadEntry, addonSetSearch, addonSetCharacterPicture, addonSetLibraryVisible, addonStorageSet } from "$lib/api/addons";
import { answer, isCall } from "./addonBridge";

const host = () => ({ hidden: false, campaignVisible: vi.fn(), setHeight: vi.fn(), packsChanged: vi.fn(), packProgress: vi.fn(), charactersChanged: vi.fn(), theme: () => "dark", close: vi.fn(), notify: vi.fn(), navigate: vi.fn(async () => {}), libraryVisible: vi.fn(), sidebarButton: vi.fn(), unsaved: vi.fn(), settingsDone: vi.fn(), openLibrary: vi.fn(async () => {}), openCampaignScreen: vi.fn(async () => {}), openHomebrewBeside: vi.fn(), homebrewBeside: vi.fn((): { book: string; kind: string } | null => null), fillHomebrew: vi.fn(), worldPicture: vi.fn(async () => {}), openCampaign: () => "strahd", openEntry: vi.fn(async () => {}), openSearch: vi.fn(async () => {}), setBadge: vi.fn() });

describe("addon bridge", () => {
  beforeEach(() => vi.clearAllMocks());

  it("sends a pack's images as one body with their paths and sizes, and checks the read range", async () => {
    const h = host();
    const images = [{ path: "a/b.webp", bytes: new Uint8Array([1, 2]).buffer }, { path: "c.png", bytes: new Uint8Array([3]).buffer }];
    await answer("importer", "packs.putImages", ["home", images], h);
    expect(addonPutImages).toHaveBeenCalledWith("importer", "home", [{ path: "a/b.webp", size: 2 }, { path: "c.png", size: 1 }], new Uint8Array([1, 2, 3]));
    await expect(answer("importer", "packs.putImages", ["home", [{ path: "é.png", bytes: new ArrayBuffer(1) }]], h)).rejects.toThrow("ASCII");
    await expect(answer("importer", "packs.putImages", ["home", [{ path: "a.png", bytes: [1] }]], h)).rejects.toThrow("ArrayBuffer");
    await answer("importer", "files.read", ["7", 0, 16], h);
    expect(addonReadOpened).toHaveBeenCalledWith("importer", "7", 0, 16);
    await expect(answer("importer", "files.read", ["7", -1, 16], h)).rejects.toThrow("offset");
  });

  it("searches with checked arguments and shows its search button", async () => {
    const h = host();
    await answer("ai", "search.query", ["swamp undead", 40], h);
    expect(addonQuerySearch).toHaveBeenLastCalledWith("ai", "swamp undead", 40, null);
    await answer("ai", "search.query", ["swamp undead", 40, ["monsters"]], h);
    expect(addonQuerySearch).toHaveBeenLastCalledWith("ai", "swamp undead", 40, ["monsters"]);
    await expect(answer("ai", "search.query", ["swamp", 40, "monsters"], h)).rejects.toThrow("list of strings");
    await expect(answer("ai", "search.query", ["swamp", 301], h)).rejects.toThrow("300");
    await expect(answer("ai", "search.query", [["swamp"]], h)).rejects.toThrow("string");
    await expect(answer("ai", "search.setVisible", ["yes"], h)).rejects.toThrow("true or false");
    expect(await answer("ai", "search.setVisible", [true], h)).toBeNull();
  });

  it("reads and opens entries, and says whether the campaign it reads is the open one", async () => {
    const h = host();
    await answer("ai", "packs.readEntry", ["monsters", "srd", "ghast"], h);
    expect(addonReadEntry).toHaveBeenLastCalledWith("ai", "monsters", "srd", "ghast");
    await expect(answer("ai", "packs.readEntry", ["monsters", "srd"], h)).rejects.toThrow("index");
    await answer("ai", "campaign.read", ["strahd", "world"], h);
    expect(addonReadCampaign).toHaveBeenLastCalledWith("ai", "strahd", "world", true);
    await answer("ai", "campaign.read", ["other", "world"], h);
    expect(addonReadCampaign).toHaveBeenLastCalledWith("ai", "other", "world", false);
    await answer("ai", "ui.openEntry", [{ kind: "monsters", pack: "srd", index: "ghast", chapterIndex: null, name: "Ghast" }], h);
    expect(h.openEntry).toHaveBeenLastCalledWith({ kind: "monsters", pack: "srd", index: "ghast", chapterIndex: null, campaign: null, state: null });
    for (const bad of [null, {}, { kind: "monsters", pack: "srd", index: 3 }]) await expect(answer("ai", "ui.openEntry", [bad], h)).rejects.toThrow("search.query");
  });

  it("opens the search screen with a text", async () => {
    const h = host();
    await answer("ai", "ui.openSearch", ["swamp undead"], h);
    expect(h.openSearch).toHaveBeenCalledWith("swamp undead");
    for (const bad of [null, " ", 5, "x".repeat(2001)]) await expect(answer("ai", "ui.openSearch", [bad], h)).rejects.toThrow("characters");
  });

  it("opens a campaign's items, and places of the addons it may talk to", async () => {
    const h = host();
    await answer("ai", "ui.openEntry", [{ kind: "sessions", campaign: "strahd", index: "s-1" }], h);
    expect(h.openEntry).toHaveBeenLastCalledWith({ kind: "sessions", pack: "", index: "s-1", chapterIndex: null, campaign: "strahd", state: null });
    await answer("ai", "ui.openEntry", [{ kind: "addon:shelf", state: "page=3" }], h);
    expect(addonCheckRequest).toHaveBeenLastCalledWith("ai", "shelf");
    expect(h.openEntry).toHaveBeenLastCalledWith({ kind: "addon:shelf", pack: "shelf", index: "", chapterIndex: null, campaign: null, state: "page=3" });
    h.openEntry.mockClear();
    const bad = [
      { kind: "sessions", campaign: "strahd", index: "../settings" },
      { kind: "characters", index: "mira" },
      { kind: "addon:gone", state: null },
      { kind: "addon:shelf", campaign: "../x", state: null },
      { kind: "addon:shelf", state: 5 },
      { kind: "addon:shelf", state: "x".repeat(2001) },
    ];
    for (const place of bad) await expect(answer("ai", "ui.openEntry", [place], h)).rejects.toThrow();
    expect(h.openEntry).not.toHaveBeenCalled();
  });

  it("shows a pack's progress only once Rust allows it, with short texts and a fraction from 0 to 1", async () => {
    const h = host();
    await answer("importer", "packs.setProgress", ["phb", { name: "Player's Handbook", fraction: 0.4, text: "Reading… 40%" }], h);
    expect(h.packProgress).toHaveBeenCalledWith("phb", { name: "Player's Handbook", fraction: 0.4, text: "Reading… 40%" });
    await answer("importer", "packs.setProgress", ["phb", { fraction: null, text: "x".repeat(300) }], h);
    expect(h.packProgress).toHaveBeenLastCalledWith("phb", { name: "phb", fraction: null, text: "x".repeat(100) });
    await answer("importer", "packs.setProgress", ["phb", null], h);
    expect(h.packProgress).toHaveBeenLastCalledWith("phb", null);
    await expect(answer("importer", "packs.setProgress", ["phb", { fraction: 2 }], h)).rejects.toThrow("0–1");
    await expect(answer("importer", "packs.setProgress", ["srd", null], h)).rejects.toMatchObject({ kind: "invalid" });
    expect(h.packProgress).toHaveBeenCalledTimes(3);

    // Sent together: the clear wins even if its check is answered first.
    const set = answer("importer", "packs.setProgress", ["tce", { name: "TCE", fraction: 0.5, text: "Reading" }], h);
    const clear = answer("importer", "packs.setProgress", ["tce", null], h);
    await Promise.all([clear, set]);
    expect(h.packProgress).toHaveBeenLastCalledWith("tce", null);
    expect(h.packProgress).toHaveBeenCalledTimes(4);
  });

  it("shows or hides the campaign screen in one campaign and tells the frame", async () => {
    const h = host();
    await answer("lore", "campaign.setVisible", ["c1", false], h);
    expect(addonSetCampaignVisible).toHaveBeenCalledWith("lore", "c1", false);
    expect(h.campaignVisible).toHaveBeenCalledWith("c1", false);
    await expect(answer("lore", "campaign.setVisible", ["c1", "no"], h)).rejects.toThrow("true or false");
  });

  it("opens links only from a page on screen", async () => {
    await answer("lore", "ui.openExternal", ["https://example.com/a"], host());
    expect(addonOpenExternal).toHaveBeenCalledWith("lore", "https://example.com/a");
    await expect(answer("lore", "ui.openExternal", ["https://example.com/b"], { ...host(), hidden: true })).rejects.toThrow("on screen");
    expect(addonOpenExternal).toHaveBeenCalledTimes(1);
  });

  it("only takes well-formed calls", () => {
    expect(isCall({ koldron: 1, id: 1, call: "packs.list" })).toBe(true);
    expect(isCall({ koldron: 1, id: 1, call: "packs.list", args: ["x"] })).toBe(true);
    for (const bad of [null, "x", { id: 1, call: "a" }, { koldron: 1, id: "1", call: "a" }, { koldron: 1, id: 1, call: "a", args: "x" }]) {
      expect(isCall(bad)).toBe(false);
    }
  });

  it("calls on behalf of the addon and tells the frame when packs changed", async () => {
    const h = host();
    expect(await answer("importer", "packs.list", [], h)).toEqual([{ id: "srd", addon: "importer" }]);
    expect(h.packsChanged).not.toHaveBeenCalled();
    await answer("importer", "packs.install", [{ manifest: {}, files: {} }], h);
    await answer("importer", "packs.remove", ["home"], h);
    expect(h.packsChanged).toHaveBeenCalledTimes(2);
    await answer("importer", "storage.set", [], h);
    expect(addonStorageSet).toHaveBeenCalledWith("importer", null);
  });

  it("tells the app when a character changed and sends pictures as bytes", async () => {
    const h = host();
    await answer("sync", "characters.list", ["camp"], h);
    expect(h.charactersChanged).not.toHaveBeenCalled();
    await answer("sync", "characters.save", ["camp", { name: "Gylbard" }], h);
    await answer("sync", "characters.setPicture", ["camp", "c", new Uint8Array([1, 2]).buffer], h);
    expect(h.charactersChanged).toHaveBeenCalledTimes(2);
    expect(addonSetCharacterPicture).toHaveBeenCalledWith("sync", "camp", "c", new Uint8Array([1, 2]));
    await expect(answer("sync", "characters.setPicture", ["camp", "c", "nope"], h)).rejects.toThrow("ArrayBuffer");
    await answer("sync", "ui.close", [], h);
    expect(h.close).toHaveBeenCalled();
    await answer("sync", "ui.notify", ["  "], h);
    await answer("sync", "ui.notify", ["x".repeat(500)], h);
    expect(h.notify.mock.calls).toEqual([["x".repeat(200)]]); // an empty message shows nothing; a long one is cut
  });

  it("maps a cancelled file pick to null and keeps the frame height in bounds", async () => {
    const h = host();
    expect(await answer("a", "files.pickFile", [["zip"]], h)).toBeNull();
    await answer("a", "ui.setHeight", [99999], h);
    await answer("a", "ui.setHeight", [-5], h);
    expect(h.setHeight.mock.calls).toEqual([[4000], [0]]);
    await expect(answer("a", "ui.setHeight", ["tall"], h)).rejects.toThrow("number");
    expect(await answer("a", "ui.theme", [], h)).toBe("dark");
    await expect(answer("a", "app.exec", [], h)).rejects.toThrow('Unknown call "app.exec"');
  });

  it("keeps stored files apart from missing ones and checks navigate and visibility arguments", async () => {
    const h = host();
    await answer("a", "storage.putFile", ["a.bin", new Uint8Array([5]).buffer], h);
    expect(addonPutFile).toHaveBeenCalledWith("a", "a.bin", new Uint8Array([5]));
    await expect(answer("a", "storage.putFile", ["a.bin", "text"], h)).rejects.toThrow("ArrayBuffer");
    expect(new Uint8Array((await answer("a", "storage.getFile", ["a.bin"], h)) as ArrayBuffer)).toEqual(new Uint8Array([7, 8]));
    expect(await answer("a", "storage.getFile", ["gone"], h)).toBeNull();
    await answer("a", "ui.navigate", ["page=3"], h);
    await answer("a", "ui.navigate", [null, true], h);
    expect(h.navigate.mock.calls).toEqual([["page=3", false], [null, true]]);
    await expect(answer("a", "ui.navigate", [5], h)).rejects.toThrow("string or null");
    await expect(answer("a", "ui.navigate", ["x".repeat(2001)], h)).rejects.toThrow("2000");
    await answer("a", "library.setVisible", [false], h);
    expect(addonSetLibraryVisible).toHaveBeenCalledWith("a", false);
    expect(h.libraryVisible).toHaveBeenCalledWith(false);
    await expect(answer("a", "library.setVisible", ["no"], h)).rejects.toThrow("true or false");
    await answer("a", "ui.setSidebarButton", [false], h);
    expect(h.sidebarButton).toHaveBeenCalledWith(false);
    await expect(answer("a", "ui.setSidebarButton", [1], h)).rejects.toThrow("true or false");
    await answer("a", "ui.openLibrary", ["page=3"], h);
    expect(h.openLibrary).toHaveBeenCalledWith("page=3");
    // homebrew.openDraft: checked in Rust first, then opened beside the tab.
    await answer("a", "homebrew.openDraft", ["spells", { name: "Zap" }], h);
    expect(addonHomebrewDraft).toHaveBeenCalledWith("a", "spells", { name: "Zap" });
    expect(h.openHomebrewBeside).toHaveBeenCalledWith("spells", { name: "Zap" });
    await expect(answer("a", "homebrew.openDraft", ["monsters", ["x"]], h)).rejects.toThrow("draft as an object");
    // homebrew.fill: only into a form this addon has open beside its tab, checked against that form's kind.
    await expect(answer("a", "homebrew.fill", [{ name: "Zap" }], h)).rejects.toThrow("No homebrew form");
    h.homebrewBeside.mockReturnValue({ book: "lore", kind: "spells" });
    await answer("a", "homebrew.fill", [{ level: 1 }], h);
    expect(addonHomebrewDraft).toHaveBeenLastCalledWith("a", "spells", { level: 1 });
    expect(h.fillHomebrew).toHaveBeenCalledWith({ level: 1 });
    await expect(answer("a", "homebrew.fill", ["x"], h)).rejects.toThrow("fields as an object");
    // homebrew.setPicture: kept for the form's book, then put in its Picture in place of the one there.
    await answer("a", "homebrew.setPicture", [new Uint8Array([1, 2]).buffer], h);
    expect(addonHomebrewPicture).toHaveBeenCalledWith("a", "lore", new Uint8Array([1, 2]));
    expect(h.fillHomebrew).toHaveBeenLastCalledWith({ image: "homebrew-1.png" }, true);
    // Not when the form's book changed while it was kept.
    h.homebrewBeside.mockReturnValueOnce({ book: "lore", kind: "spells" }).mockReturnValueOnce({ book: "other", kind: "spells" });
    await expect(answer("a", "homebrew.setPicture", [new Uint8Array([1]).buffer], h)).rejects.toThrow("book changed");
    // Not before a book is picked in the form.
    h.homebrewBeside.mockReturnValue({ book: "", kind: "spells" });
    await expect(answer("a", "homebrew.setPicture", [new Uint8Array([1]).buffer], h)).rejects.toThrow("no homebrew book yet");
    await expect(answer("a", "homebrew.setPicture", ["png"], h)).rejects.toThrow("ArrayBuffer");
    // world.setPicture: handed to the world page's host, which checks the entry.
    await answer("a", "world.setPicture", ["c1", "npc", "n1", "portrait", new Uint8Array([3]).buffer], h);
    expect(h.worldPicture).toHaveBeenCalledWith("c1", "npc", "n1", "portrait", new Uint8Array([3]));
    await expect(answer("a", "world.setPicture", ["c1", "npc", "n1", "portrait", "png"], h)).rejects.toThrow("ArrayBuffer");
    await expect(answer("a", "world.setPicture", ["c1", "npc", 5, "portrait", new ArrayBuffer(1)], h)).rejects.toThrow("kind, id and slot");
    await expect(answer("a", "ui.openLibrary", [5], h)).rejects.toThrow("string or null");
    await answer("a", "ui.openCampaignScreen", ["c1", "p=mill"], h);
    await answer("a", "ui.openCampaignScreen", ["c1"], h);
    expect(h.openCampaignScreen.mock.calls).toEqual([["c1", "p=mill"], ["c1", null]]);
    await expect(answer("a", "ui.openCampaignScreen", ["../settings", null], h)).rejects.toThrow("campaign id");
    await expect(answer("a", "ui.openCampaignScreen", ["c1", 5], h)).rejects.toThrow("string or null");
    await answer("a", "ui.setUnsaved", [true], h);
    expect(h.unsaved).toHaveBeenCalledWith(true);
    await answer("a", "ui.settingsDone", [3, null], h);
    await answer("a", "ui.settingsDone", [4, "Disk full"], h);
    expect(h.settingsDone.mock.calls).toEqual([[3, null], [4, "Disk full"]]);
    await expect(answer("a", "ui.settingsDone", ["x"], h)).rejects.toThrow("id");
  });
  it("passes net.fetch options as name/value pairs and keeps secrets text", async () => {
    const h = host();
    await answer("a", "net.fetch", ["https://api.x.com/auth", { method: "POST", headers: { Authorization: "tok" }, body: "a=é" }], h);
    expect(addonFetch).toHaveBeenLastCalledWith("a", { url: "https://api.x.com/auth", method: "POST", headers: [["Authorization", "tok"]], keepErrors: false }, new TextEncoder().encode("a=é"));
    await answer("a", "net.fetch", ["https://api.x.com/list"], h);
    expect(addonFetch).toHaveBeenLastCalledWith("a", { url: "https://api.x.com/list", method: undefined, headers: [], keepErrors: false }, new Uint8Array(0));
    await expect(answer("a", "net.fetch", ["https://api.x.com", { body: 5 }], h)).rejects.toThrow("body");
    await expect(answer("a", "net.fetch", ["https://api.x.com", { errors: "throw" }], h)).rejects.toThrow("errors");
    await expect(answer("a", "net.fetch", ["https://api.x.com", { headers: ["x"] }], h)).rejects.toThrow("headers");
    await answer("a", "secrets.set", ["key", "abc"], h);
    expect(addonSecretSet).toHaveBeenCalledWith("a", "key", "abc");
    await expect(answer("a", "secrets.set", ["key", 5], h)).rejects.toThrow("string");
    await answer("a", "search.setEntries", [[{ id: "1", name: "Tomb" }]], h);
    expect(addonSetSearch).toHaveBeenCalledWith("a", [{ id: "1", name: "Tomb" }]);
    await expect(answer("a", "search.setEntries", [{}], h)).rejects.toThrow("list");
  });

  it("hands error answers over with their status", async () => {
    vi.mocked(addonFetch).mockResolvedValueOnce(new Uint8Array([1, 145, 104, 105]).buffer);
    const result = (await answer("a", "net.fetch", ["https://api.x.com", { method: "POST", body: new Uint8Array([9]).buffer, errors: "return" }], host())) as { status: number; body: ArrayBuffer };
    expect(result.status).toBe(401);
    expect(new TextDecoder().decode(result.body)).toBe("hi");
    expect(vi.mocked(addonFetch).mock.lastCall?.[1].keepErrors).toBe(true);
  });

  it("signs in only from a page on screen", async () => {
    expect(await answer("a", "auth.signIn", ["https://auth.x.com/?r={redirect_uri}"], host())).toMatchObject({ params: { code: "c" } });
    await expect(answer("a", "auth.signIn", ["https://auth.x.com/"], { ...host(), hidden: true })).rejects.toThrow("on screen");
    expect(addonAuthSignIn).toHaveBeenCalledTimes(1);
  });

  it("hands a request to the target's background page and its answer back", async () => {
    const posted: { id: number; from: string; message: unknown }[] = [];
    const asked = answer("asker", "addons.request", ["helper", { type: "status" }], host());
    // Sent before the background page loaded: it waits for it.
    await vi.waitFor(() => expect(addonCheckRequest).toHaveBeenCalledWith("asker", "helper"));
    const close = registerBackground("helper", (event) => posted.push(event as (typeof posted)[0]));
    expect(posted).toMatchObject([{ event: "request", from: "asker", message: { type: "status" } }]);
    // Only the background page of the addon asked can answer.
    await expect(answer("other", "addons.respond", [posted[0].id, "no"], { ...host(), hidden: true })).rejects.toThrow("No request");
    await expect(answer("helper", "addons.respond", [posted[0].id, "no"], host())).rejects.toThrow("background");
    await answer("helper", "addons.respond", [posted[0].id, { ready: true }], { ...host(), hidden: true });
    expect(await asked).toEqual({ ready: true });

    const failing = answer("asker", "addons.request", ["helper", null], host());
    await vi.waitFor(() => expect(posted).toHaveLength(2));
    await answer("helper", "addons.respond", [posted[1].id, null, "Not signed in"], { ...host(), hidden: true });
    await expect(failing).rejects.toThrow("Not signed in");

    const dropped = answer("asker", "addons.request", ["helper", null], host());
    await vi.waitFor(() => expect(posted).toHaveLength(3));
    close();
    await expect(dropped).rejects.toThrow("closed");
    await expect(answer("asker", "addons.request", ["gone", null], host())).rejects.toThrow("not installed");
  });
});
