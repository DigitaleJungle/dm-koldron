// @vitest-environment jsdom
import { createRawSnippet, flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Combatant, Run } from "$lib/api/encounters";

// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
const rollDice = vi.hoisted(() => vi.fn());
vi.mock("$lib/api/dice", () => ({ rollDice }));
import RollInitiative from "./RollInitiative.svelte";

const blank = { pack: "", index: "", character: "", group: "", label: "", ally: false, initiativeBonus: 0, hp: 7, maxHp: 7, tempHp: 0, ac: 12, concentrating: false, conditions: [], deathSuccesses: 0, deathFailures: 0 };
const goblin = (n: number): Combatant => ({ ...blank, id: `g${n}`, kind: "monster", pack: "srd", index: "goblin", group: "goblins", name: `Goblin ${n}`, initiative: 12 });
const mira: Combatant = { ...blank, id: "mira", kind: "character", character: "mira", name: "Mira", initiative: null };

let component: Record<string, unknown>;
let started: Combatant[] | null;
beforeEach(() => {
  started = null;
  const props = $state({
    name: "Ambush",
    run: { round: 0, turn: 0, combatants: [goblin(1), goblin(2), mira], log: [], savedAt: 0 } as Run,
    change: (fn: (c: Combatant) => Combatant) => { props.run = { ...props.run, combatants: props.run.combatants.map(fn) }; },
    onstart: (combatants: Combatant[]) => void (started = combatants),
    onerror: (message: string) => expect.fail(message),
    picture: () => null,
    dice: () => "2d6",
    children: createRawSnippet(() => ({ render: () => "<span></span>" })),
  });
  component = mount(RollInitiative, { target: document.body, props });
  flushSync();
});
afterEach(() => unmount(component));

const get = <T extends HTMLElement>(label: string) => document.querySelector<T>(`[aria-label="${label}"]`)!;
const order = () => [...document.querySelectorAll(".order li")].map((li) => li.textContent!.trim().split(/\s+/).join(" "));
function type(label: string, value: string) {
  const input = get<HTMLInputElement>(label);
  input.value = value;
  input.dispatchEvent(new Event("change", { bubbles: true }));
  flushSync();
}
const click = async (label: string) => {
  get(label).click();
  await vi.waitFor(() => flushSync());
  await new Promise((r) => setTimeout(r));
  flushSync();
};

it("starts once everyone has initiative, a group as one turn with the group's label", () => {
  const start = document.querySelector<HTMLButtonElement>("header button")!;
  expect(start.disabled).toBe(true);
  type("Mira initiative", "15");
  type("Label of Goblin 1–2", "red bases");
  expect(order()).toEqual(["15 M Mira", "12 G Goblin 1–2 red bases"]);
  start.click();
  expect(started!.map((c) => [c.name, c.group, c.label])).toEqual([["Mira", "", ""], ["Goblin 1", "goblins", "red bases"], ["Goblin 2", "goblins", "red bases"]]);
});

it("rolls with advantage, and keeps the number when something else is typed", async () => {
  rollDice.mockResolvedValue({ notation: "", total: 16, dice: [{ faces: 20, value: 9, kept: false }, { faces: 20, value: 16, kept: true }] });
  get("Advantage for Goblin 1–2").click();
  await click("Re-roll Goblin 1–2");
  expect(rollDice).toHaveBeenLastCalledWith("2d20kh1+0");
  expect(document.querySelector(".monster .sub")!.textContent).toBe("+0 initiative, rolled 9 and 16");
  type("Goblin 1–2 initiative", "x");
  expect(get<HTMLInputElement>("Goblin 1–2 initiative").value).toBe("16");
});

it("rolls each monster of a closed group its own HP", async () => {
  rollDice.mockResolvedValueOnce({ notation: "", total: 4, dice: [] }).mockResolvedValueOnce({ notation: "", total: 9, dice: [] });
  await click("Roll HP for Goblin 1–2, 2d6");
  get("HP and labels of Goblin 1–2: 13").click();
  flushSync();
  expect(["Goblin 1", "Goblin 2"].map((n) => get<HTMLInputElement>(`HP of ${n}`).value)).toEqual(["4", "9"]);
});

it("splits a group into one turn each, even on the same number", async () => {
  rollDice.mockResolvedValue({ notation: "", total: 5, dice: [{ faces: 20, value: 5, kept: true }] });
  await click("Split Goblin 1–2, one initiative each");
  expect(order()).toEqual(["5 G Goblin 1", "5 G Goblin 2", "– M Mira"]);
  await click("Split Goblin 1, one initiative each"); // back together, closed
  expect(order()).toEqual(["5 G Goblin 1–2", "– M Mira"]);
  expect(document.querySelector(".members")).toBeNull();
});

it("gives a split group's label to its members without their own", async () => {
  rollDice.mockResolvedValue({ notation: "", total: 5, dice: [{ faces: 20, value: 5, kept: true }] });
  get("HP and labels of Goblin 1–2: 14").click();
  flushSync();
  type("Label of Goblin 1", "archer");
  type("Label of Goblin 1–2", "red bases");
  await click("Split Goblin 1–2, one initiative each");
  expect(["Goblin 1", "Goblin 2"].map((n) => get<HTMLInputElement>(`Label of ${n}`).value)).toEqual(["archer", "red bases"]);
  await click("Split Goblin 1, one initiative each"); // back together: the members keep theirs
  expect(get<HTMLInputElement>("Label of Goblin 1–2").value).toBe("");
  expect(document.querySelector(".monster .sub")!.textContent).toBe("+0 initiative, archer, red bases");
});
