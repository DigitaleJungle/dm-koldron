// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";

const nav = vi.hoisted(() => ({ after: [] as ((n: { type: string }) => void)[], page: { url: new URL("http://x/search?q=owl") }, done: () => {} }));
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
vi.mock("$app/state", () => ({ page: nav.page }));
vi.mock("$app/navigation", () => ({
  afterNavigate: (fn: (n: { type: string }) => void) => nav.after.push(fn),
  beforeNavigate() {},
  onNavigate() {},
  goto: vi.fn(() => new Promise<void>((done) => (nav.done = done))),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []), convertFileSrc: (path: string) => path }));
import Search from "./Search.svelte";

it("keeps the text being typed, and takes the text of a search opened from elsewhere", async () => {
  const component = mount(Search, { target: document.body });
  flushSync();
  const input = document.querySelector<HTMLInputElement>("#search-input")!;
  const arrive = (q: string) => {
    nav.page.url = new URL(`http://x/search?${new URLSearchParams({ q })}`);
    nav.after.forEach((fn) => fn({ type: "goto" }));
    flushSync();
  };

  input.value = "swamp ";
  input.dispatchEvent(new Event("input", { bubbles: true }));
  arrive("swamp"); // its own navigation, with the text trimmed
  expect(input.value).toBe("swamp ");
  nav.done();
  await new Promise((r) => setTimeout(r));
  arrive("undead"); // `ui.openSearch`
  expect(input.value).toBe("undead");
  void unmount(component);
});
