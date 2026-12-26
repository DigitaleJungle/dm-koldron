// @vitest-environment jsdom
import { flushSync, mount, tick, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
vi.mock("$app/state", () => ({ page: { url: new URL("http://localhost/") } }));
vi.mock("$lib/stores/history.svelte", () => ({ keepScroll: () => {} }));
import type { NpcGroup, World } from "$lib/api/world";
import WorldTree from "./WorldTree.svelte";
import { newNpc } from "./sessions";

let component: Record<string, unknown>;
let world: World;
const group = (id: string, parent: string | null = null): NpcGroup => ({ id, parent, name: id });

beforeEach(() => {
  Element.prototype.scrollIntoView ??= () => {};
  // jsdom lays nothing out: every row is 40 high, from 0.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({ top: 0, height: 40 } as DOMRect);
  world = { locations: [], npcGroups: [group("a"), group("b"), group("c"), group("inner", "a")], npcs: [{ ...newNpc("zed"), id: "zed" }] };
  render();
});

function render() {
  const props = { kind: "npc" as const, get world() { return world; }, set world(w) { world = w; }, selected: null, onselect() {}, onedit() {} };
  component = mount(WorldTree, { target: document.body, props });
  flushSync();
}
afterEach(() => {
  unmount(component);
  vi.restoreAllMocks();
});

const row = (name: string) => [...document.querySelectorAll("li")].find((li) => li.querySelector(".text")?.textContent === name)!;
const order = () => world.npcGroups.map((g) => `${g.parent ?? ""}/${g.id}`);

function fire(type: string, name: string | null, clientY = 0) {
  const ev = Object.assign(new MouseEvent(type, { bubbles: true, cancelable: true, clientY }), { dataTransfer: { setData() {} } });
  (name === null ? document.querySelector(".scroll")! : row(name)).dispatchEvent(ev); // null: the free space
  flushSync();
}

it("drops a group above, below or into another, by where on the row it's let go", () => {
  fire("dragstart", "c");
  fire("dragover", "a", 2);
  expect(row("a").className).toContain("line-before");
  fire("drop", "a", 2);
  expect(order()).toEqual(["/c", "/a", "/b", "a/inner"]);

  fire("dragstart", "a");
  fire("dragover", "b", 38);
  expect(row("b").className).toContain("line-after");
  fire("drop", "b", 38);
  expect(order()).toEqual(["/c", "/b", "/a", "a/inner"]);

  fire("dragstart", "c");
  fire("dragover", "b", 20);
  expect(row("b").className).toContain("drop-target");
  fire("drop", "b", 20);
  expect(order()).toEqual(["b/c", "/b", "/a", "a/inner"]);
});

it("drops a group on the free space last at the top, an NPC just at the top", () => {
  fire("dragstart", "a");
  fire("drop", null);
  expect(order()).toEqual(["/b", "/c", "/a", "a/inner"]);

  world.npcs[0].parent = "b";
  world.npcGroups = [group("b")];
  unmount(component);
  render();
  row("b").querySelector<HTMLElement>(".name")!.click();
  flushSync();
  fire("dragstart", "zed");
  fire("drop", null);
  expect(world.npcs[0].parent).toBeNull();
  fire("dragstart", "b"); // the only group
  fire("drop", null);
  expect(order()).toEqual(["/b"]);
});

it("never gives an NPC a line: it goes into the group", () => {
  fire("dragstart", "zed");
  fire("dragover", "a", 2);
  expect(row("a").className).toContain("drop-target");
  expect(row("a").className).not.toContain("line-before");
  fire("drop", "a", 2);
  expect(world.npcs[0].parent).toBe("a");
});

it("moves a group with Alt and the arrow keys, keeping the focus", async () => {
  const name = row("a").querySelector<HTMLElement>(".name")!;
  name.focus();
  name.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", altKey: true, bubbles: true, cancelable: true }));
  await tick();
  expect(order()).toEqual(["/b", "/a", "/c", "a/inner"]);
  expect(document.activeElement).toBe(name);
});
