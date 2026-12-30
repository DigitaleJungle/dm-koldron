// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";
import type { AddonSummary } from "$lib/api/addons";

// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
vi.mock("$app/navigation", () => ({ goto: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null), convertFileSrc: (path: string) => path }));
import { popup } from "$lib/stores/addonPopup.svelte";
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
