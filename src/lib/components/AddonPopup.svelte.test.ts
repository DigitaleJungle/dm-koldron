// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";
import type { AddonSummary } from "$lib/api/addons";

// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
vi.mock("$app/navigation", () => ({ goto: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null), convertFileSrc: (path: string) => path }));
import { goto } from "$app/navigation";
import { campaigns } from "$lib/stores/campaigns.svelte";
import { closePopup, popup } from "$lib/stores/addonPopup.svelte";
import { addons } from "$lib/stores/addons.svelte";
import { setSearchVisible } from "$lib/stores/addonSearch.svelte";
import AddonPopup from "./AddonPopup.svelte";
import SearchBar from "./SearchBar.svelte";

it("shows under the global search on focus, gets the text on Enter, and closes on Escape and a click elsewhere", () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} }); // not in jsdom
  addons.list = [{ id: "ai", name: "AI", search: { label: "Ask", icon: "x", class: null, entry: "x.html" } } as unknown as AddonSummary];
  setSearchVisible("ai", true);
  const components = [mount(SearchBar, { target: document.body }), mount(AddonPopup, { target: document.body })];
  flushSync();
  const input = document.querySelector("input")!;
  const press = (key: string) => (input.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })), flushSync());

  input.focus();
  expect(popup.open).toBeNull(); // the addon's search is off
  document.querySelector<HTMLElement>(".mode")!.click();
  flushSync();
  expect([popup.open, document.querySelectorAll(".addon-popup iframe").length]).toEqual(["ai", 1]);

  input.value = " ghosts ";
  input.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
  press("Enter");
  expect([popup.asked.ai.text, input.value]).toEqual(["ghosts", ""]);

  press("Escape");
  expect(popup.open).toBeNull();
  input.blur();
  input.focus();
  expect(popup.open).toBe("ai");
  document.querySelector("iframe")!.dispatchEvent(new Event("pointerdown", { bubbles: true }));
  expect(popup.open).toBe("ai");
  document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
  expect(popup.open).toBeNull();
  components.forEach((c) => void unmount(c));
});

it("opens an addon's place or a campaign's item from its page, and says when it can't", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  const ai = { id: "ai", name: "AI", search: { label: "Ask", icon: "x", class: null, entry: "x.html" } };
  const shelf = { id: "shelf", name: "Shelf", library: { label: "Shelf" }, libraryVisible: true, campaign: null };
  addons.list = [ai, shelf, { ...shelf, id: "hidden", name: "Hidden", libraryVisible: false }] as unknown as AddonSummary[];
  campaigns.list = { campaigns: [{ id: "c1" }] } as unknown as typeof campaigns.list;
  popup.loaded = ["ai"];
  const component = mount(AddonPopup, { target: document.body });
  flushSync();
  const page = document.querySelector("iframe")!.contentWindow!;
  const said = vi.spyOn(page, "postMessage").mockImplementation(() => {});
  const open = async (place: object | string, call = "ui.openEntry") => {
    popup.open = "ai";
    said.mockClear();
    window.dispatchEvent(new MessageEvent("message", { source: page, data: { koldron: 1, id: 1, call, args: [place] } }));
    await vi.waitFor(() => expect(said).toHaveBeenCalled());
    return { ...(said.mock.calls[0][0] as { ok: boolean; error?: string }), open: popup.open };
  };

  expect(await open({ kind: "addon:shelf", state: '{"page":3}' })).toMatchObject({ ok: true, open: null });
  expect(goto).toHaveBeenLastCalledWith("/library?tab=shelf&state=%7B%22page%22%3A3%7D");
  expect(await open({ kind: "encounters", campaign: "c1", index: "e1" })).toMatchObject({ ok: true });
  expect(goto).toHaveBeenLastCalledWith("/campaign/c1/encounters/e1");
  expect(await open("swamp undead", "ui.openSearch")).toMatchObject({ ok: true, open: null });
  expect(goto).toHaveBeenLastCalledWith("/search?q=swamp+undead");
  vi.mocked(goto).mockClear();
  expect(await open({ kind: "addon:hidden", state: null })).toMatchObject({ ok: false, open: "ai", error: "Hidden has no screen to open this in." });
  expect(await open({ kind: "encounters", campaign: "gone", index: "e1" })).toMatchObject({ ok: false, open: "ai" });
  expect(goto).not.toHaveBeenCalled();
  void unmount(component);
});

it("stays on in the next screen's bar, until its button or the search icon switches it off", () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  addons.list = [{ id: "ai", name: "AI", search: { label: "Ask", icon: "x", class: null, entry: "x.html" } } as unknown as AddonSummary];
  setSearchVisible("ai", true);
  const bar = () => {
    const component = mount(SearchBar, { target: document.body });
    flushSync();
    const [mode, icon] = [document.querySelector<HTMLElement>(".mode")!, document.querySelector<HTMLButtonElement>("button.ti-search")!];
    return { mode, icon, on: () => mode.getAttribute("aria-pressed") === "true", leave: () => (void unmount(component), flushSync(), document.body.replaceChildren()) };
  };
  let now = bar();
  if (!now.on()) (now.mode.click(), flushSync());
  now.leave();
  now = bar();
  expect([now.on(), now.icon.disabled]).toEqual([true, false]);
  document.querySelector("input")!.focus();
  expect(popup.open).toBe("ai");
  now.icon.click();
  flushSync();
  expect([now.on(), now.icon.disabled, popup.open]).toEqual([false, true, null]);
  now.leave();
  now = bar();
  expect(now.on()).toBe(false);
  now.leave();
});

it("shows a dot on the button for news while the popup is closed, and opens it when pressed", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  addons.list = [{ id: "ai", name: "AI", search: { label: "Ask", icon: "x", class: null, entry: "x.html" } } as unknown as AddonSummary];
  setSearchVisible("ai", true);
  closePopup();
  const components = [mount(SearchBar, { target: document.body }), mount(AddonPopup, { target: document.body })];
  flushSync();
  const mode = document.querySelector<HTMLElement>(".mode")!;
  const dot = () => (flushSync(), !!mode.querySelector(".badge"));
  if (mode.getAttribute("aria-pressed") !== "true") mode.click();
  flushSync();
  const page = document.querySelector("iframe")!.contentWindow!;
  const said = vi.spyOn(page, "postMessage").mockImplementation(() => {});
  const news = async () => {
    said.mockClear();
    window.dispatchEvent(new MessageEvent("message", { source: page, data: { koldron: 1, id: 1, call: "ui.setBadge" } }));
    await vi.waitFor(() => expect(said).toHaveBeenCalledWith(expect.objectContaining({ ok: true }), "*", []));
  };

  expect(popup.open).toBe("ai");
  await news();
  expect(dot()).toBe(false); // it's being looked at
  closePopup();
  await news();
  expect(dot()).toBe(true);
  mode.click();
  expect([dot(), popup.open, mode.getAttribute("aria-pressed")]).toEqual([false, "ai", "true"]);
  mode.click(); // without a dot it switches off, as before
  flushSync();
  expect([popup.open, mode.getAttribute("aria-pressed")]).toEqual([null, "false"]);
  components.forEach((c) => void unmount(c));
});
