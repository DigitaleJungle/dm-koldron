// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Combatant, Run as RunState } from "$lib/api/encounters";

// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async (original) => ({ ...(await original<object>()), invoke }));
import { addons } from "$lib/stores/addons.svelte";
import { campaigns } from "$lib/stores/campaigns.svelte";
import Run from "./Run.svelte";

const blank = { pack: "srd", index: "goblin", character: "", label: "", ally: false, initiative: 12, initiativeBonus: 0, hp: 7, maxHp: 7, tempHp: 0, ac: 12, concentrating: false, conditions: [], deathSuccesses: 0, deathFailures: 0 };
// The third has unknown HP (its pack is off).
const goblins: Combatant[] = [1, 2, 3].map((n) => ({ ...blank, id: `g${n}`, kind: "monster", group: "goblins", name: `Goblin ${n}`, ...(n === 3 ? { hp: 0, maxHp: 0 } : {}) }));

let component: Record<string, unknown>;
let saved: RunState | null;
beforeEach(async () => {
  saved = null;
  HTMLDialogElement.prototype.showModal ??= () => {}; // not in jsdom
  HTMLDialogElement.prototype.close ??= () => {};
  Element.prototype.scrollIntoView ??= () => {}; // nor this
  campaigns.current = { id: "c", name: "Test", createdAt: 0, lastOpenedAt: 0 };
  const answers: Record<string, unknown> = {
    get_encounter: { id: "e", name: "Ambush", monsters: [], party: [], status: "ready", partyMode: "party", notes: { description: "", pins: [] }, savedAt: 0 },
    get_run: { round: 1, turn: 0, combatants: goblins, log: [], savedAt: 1 },
    list_characters: { characters: [], unreadable: [] },
  };
  invoke.mockImplementation(async (command: string, args: { run: RunState }) => {
    if (command === "save_run") saved = args.run;
    if (command === "catalog_entry") throw { kind: "notFound", message: "off" };
    return answers[command] ?? [];
  });
  component = mount(Run, { target: document.body, props: { id: "e" } });
  await vi.waitFor(() => expect(document.querySelector(".order .row")).not.toBeNull());
});
afterEach(() => {
  unmount(component);
  campaigns.current = null;
});

const click = (selector: string) => {
  document.querySelector<HTMLElement>(selector)!.click();
  flushSync();
};
async function damage(name: string, amount: number) {
  click(`[aria-label="Select ${name}"]`);
  const input = document.querySelector<HTMLInputElement>(".tracker input")!;
  input.value = String(amount);
  input.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
  click(".hp-damage");
  await vi.waitFor(() => expect(saved?.log[0].text).toContain(`${name} took ${amount}`));
}

it("shows a group as one row that opens its members, each damaged on its own", async () => {
  expect(document.querySelectorAll(".order .row")).toHaveLength(1);
  expect(document.querySelector(".order .row")!.textContent).toContain("Goblin 1–3");
  expect(document.querySelector(".member")).toBeNull();

  click(".order .row > .pick");
  expect(document.querySelectorAll(".member")).toHaveLength(3);
  await damage("Goblin 2", 3);
  expect(saved!.combatants.map((c) => c.hp)).toEqual([7, 4, 0]);

  // Defeated, all but the one with unknown HP: the group still fights.
  await damage("Goblin 1", 7);
  await damage("Goblin 2", 4);
  expect(document.querySelectorAll(".member.gone")).toHaveLength(2);
  expect(document.querySelector(".order .row.gone")).toBeNull();
});

it("tells addons when the turn moves, not when it can't", () => {
  const before = addons.turns;
  const space = () => (document.body.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true })), flushSync());
  space();
  expect(addons.turns).toBe(before + 1);
  click(".turn-bar .actions button"); // Previous turn
  expect(addons.turns).toBe(before + 2);
  click(".turn-bar .actions button"); // nothing before the first turn
  expect(addons.turns).toBe(before + 2);
});

it("doesn't write 0 HP to a character whose sheet has none", async () => {
  unmount(component);
  const sheet = (id: string, hp: number | null) => ({ id, name: id, player: "", onHome: true, classes: [], maxHp: hp, currentHp: hp, tempHp: null });
  const before = invoke.getMockImplementation()!;
  const written: Record<string, number | null> = {};
  invoke.mockImplementation(async (command: string, args: { character: { id: string; currentHp: number | null } }) => {
    if (command === "list_characters") return { characters: [sheet("empty", null), sheet("full", 9)], unreadable: [] };
    if (command === "get_run") return { round: 1, turn: 0, combatants: [["empty", 0], ["full", 4]].map(([id, hp]) => ({ ...blank, id, kind: "character", character: id, group: "", name: id, hp, maxHp: id === "full" ? 9 : 0 })), log: [], savedAt: 1 };
    if (command === "save_character") return (written[args.character.id] = args.character.currentHp), args.character;
    return before(command, args as never);
  });
  component = mount(Run, { target: document.body, props: { id: "e" } });
  await vi.waitFor(() => expect(document.querySelector(".order .row")).not.toBeNull());
  click('[aria-labelledby="end-title"] .btn-primary');
  await vi.waitFor(() => expect(written).toEqual({ empty: null, full: 4 }));
});
