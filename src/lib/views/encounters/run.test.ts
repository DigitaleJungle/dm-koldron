import { describe, expect, it } from "vitest";
import type { Character } from "$lib/api/characters";
import type { Combatant, Run } from "$lib/api/encounters";
import { acting, addCombatant, addLog, damage, followLinked, giveTempHp, heal, health, initiativeNotation, inOrder, MAX_LOG, rosterMonsters, setDeathSave, stepTurn, together, toggleCondition, turns } from "./run";

const fighter = (name: string, initiative: number | null, extra: Partial<Combatant> = {}): Combatant => ({
  id: name,
  kind: "character",
  pack: "",
  index: "",
  character: name,
  group: "",
  name,
  initiative,
  initiativeBonus: 0,
  hp: 10,
  maxHp: 10,
  tempHp: 0,
  ac: 12,
  concentrating: false,
  conditions: [],
  deathSuccesses: 0,
  deathFailures: 0,
  label: "",
  ally: false,
  ...extra,
});
const goblin = (name: string, initiative: number, extra: Partial<Combatant> = {}) =>
  fighter(name, initiative, { kind: "monster", pack: "srd", index: "goblin", character: "", ...extra });
const run = (combatants: Combatant[], turn = 0, round = 1): Run => ({ round, turn, combatants, log: [], savedAt: 0 });

describe("order", () => {
  it("sorts by initiative, then bonus, then name, without initiative last", () => {
    const order = inOrder([fighter("C", 10), fighter("A", null), fighter("B", 10, { initiativeBonus: 2 }), fighter("Goblin 10", 5), fighter("Goblin 2", 5)]);
    expect(order.map((c) => c.name)).toEqual(["B", "C", "Goblin 2", "Goblin 10", "A"]);
  });

  it("keeps a group together when another has the same initiative and names", () => {
    const order = inOrder(["x", "y"].flatMap((group) => [1, 2].map((n) => goblin(`Goblin ${n}`, 10, { group }))));
    expect(order.map((c) => c.group)).toEqual(["x", "x", "y", "y"]);
  });

  it("keeps the turn on the same combatant when one joins", () => {
    const r = addCombatant(run([fighter("A", 15), fighter("B", 5)], 1), fighter("C", 10));
    expect(r.combatants.map((c) => c.name)).toEqual(["A", "C", "B"]);
    expect(r.combatants[r.turn].name).toBe("B");
  });
});

describe("turns", () => {
  const three = run([fighter("A", 15), goblin("G", 10), fighter("B", 5)]);

  it("goes round, adding a round when it wraps", () => {
    let r = stepTurn(stepTurn(stepTurn(three, 1), 1), 1);
    expect([r.turn, r.round]).toEqual([0, 2]);
    r = stepTurn(r, -1);
    expect([r.turn, r.round]).toEqual([2, 1]);
  });

  it("can't go before round 1's first turn", () => {
    expect(stepTurn(three, -1)).toBe(three);
  });

  it("skips defeated monsters but not downed characters", () => {
    const r = run([fighter("A", 15), goblin("G", 10, { hp: 0 }), fighter("B", 5, { hp: 0 })]);
    expect(stepTurn(r, 1).turn).toBe(2);
  });

  it("gives a group one turn, both ways, on its members still in the fight", () => {
    const g = { group: "srd/goblin" };
    const r = run([fighter("A", 15), goblin("Goblin 1", 10, { ...g, hp: 0 }), goblin("Goblin 2", 10, g), goblin("Goblin 3", 10, g), fighter("B", 5)]);
    const group = stepTurn(r, 1);
    expect(acting(group, group.turn).map((c) => c.name)).toEqual(["Goblin 2", "Goblin 3"]);
    expect(addLog(group, "x").log[0].actor).toBe("Goblin 2–3");
    const b = stepTurn(group, 1);
    expect([b.turn, b.round]).toEqual([4, 1]);
    expect(stepTurn(b, -1).turn).toBe(2);
    expect(stepTurn(stepTurn(b, -1), -1).turn).toBe(0);
  });

  it("lists a group as one turn, defeated members included, with its HP added up", () => {
    const g = { group: "g" };
    const list = turns([fighter("A", 15), goblin("Goblin 1", 10, { ...g, hp: 0 }), goblin("Goblin 2", 10, { ...g, hp: 4 }), goblin("Goblin 3", 8, g), fighter("B", 5), fighter("C", 5)]);
    expect(list.map((m) => m.map((c) => c.name))).toEqual([["A"], ["Goblin 1", "Goblin 2"], ["Goblin 3"], ["B"], ["C"]]);
    expect(together(list[1])).toMatchObject({ hp: 4, maxHp: 20, tempHp: 0 });
  });

  it("goes to the next round when one group is all there is", () => {
    const r = run([1, 2].map((n) => goblin(`Goblin ${n}`, 10, { group: "g" })));
    expect(stepTurn(r, 1)).toMatchObject({ turn: 0, round: 2 });
    expect(stepTurn(r, -1)).toBe(r);
  });

  it("gives those without a group their own turn on the same initiative", () => {
    expect(stepTurn(run([goblin("Goblin 1", 10), goblin("Goblin 2", 10)]), 1).turn).toBe(1);
  });
});

describe("hit points", () => {
  it("takes damage from temp HP first, stops at 0 and ends concentration", () => {
    expect(damage(fighter("A", 1, { tempHp: 3 }), 5)).toMatchObject({ tempHp: 0, hp: 8 });
    expect(damage(fighter("A", 1, { concentrating: true }), 15)).toMatchObject({ hp: 0, concentrating: false });
  });

  it("heals up to the maximum, or without limit when it's unknown", () => {
    expect(heal(fighter("A", 1, { hp: 4 }), 20).hp).toBe(10);
    expect(heal(fighter("A", 1, { hp: 4, maxHp: 0 }), 20).hp).toBe(24);
  });

  it("keeps the higher temp HP", () => {
    expect(giveTempHp(fighter("A", 1, { tempHp: 5 }), 3).tempHp).toBe(5);
    expect(giveTempHp(fighter("A", 1, { tempHp: 5 }), 8).tempHp).toBe(8);
  });

  it("says bloodied, down, defeated, stable and dead", () => {
    expect(health(fighter("A", 1))).toBe(null);
    expect(health(fighter("A", 1, { hp: 5 }))).toBe("bloodied");
    expect(health(fighter("A", 1, { hp: 0 }))).toBe("down");
    expect(health(goblin("G", 1, { hp: 0 }))).toBe("defeated");
    expect(health(fighter("A", 1, { hp: 0, deathSuccesses: 3 }))).toBe("stable");
    expect(health(fighter("A", 1, { hp: 0, deathFailures: 3 }))).toBe("dead");
  });
});

describe("death saves", () => {
  it("start afresh when a character drops, fail on damage at 0, and clear on healing", () => {
    let c = damage(fighter("A", 1, { hp: 3, deathFailures: 2 }), 5);
    expect([c.deathSuccesses, c.deathFailures]).toEqual([0, 0]);
    c = damage(damage(damage(damage(c, 1), 1), 1), 1);
    expect(c.deathFailures).toBe(3);
    expect(heal(c, 2)).toMatchObject({ hp: 2, deathFailures: 0 });
  });

  it("set by pips, and the same pip again takes one back", () => {
    const c = setDeathSave(fighter("A", 1, { hp: 0 }), "deathSuccesses", 2);
    expect(c.deathSuccesses).toBe(2);
    expect(setDeathSave(c, "deathSuccesses", 2).deathSuccesses).toBe(1);
  });
});

it("toggles conditions", () => {
  const prone = { index: "prone", name: "Prone" };
  const c = toggleCondition(fighter("A", 1), prone);
  expect(c.conditions).toEqual([prone]);
  expect(toggleCondition(c, prone).conditions).toEqual([]);
});

describe("log", () => {
  it("stamps the round and whose turn it is, newest first, and keeps at most MAX_LOG", () => {
    let r = addLog(run([fighter("A", 15), fighter("B", 5)], 1, 2), "first");
    r = addLog(r, "second");
    expect(r.log[0]).toEqual({ round: 2, actor: "B", text: "second" });
    r = { ...r, log: Array.from({ length: MAX_LOG }, () => r.log[1]) };
    expect(addLog(r, "new").log).toHaveLength(MAX_LOG);
  });

  it("has no actor before Start", () => {
    expect(addLog(run([fighter("A", 15)], 0, 0), "note").log[0]).toEqual({ round: 1, actor: "", text: "note" });
  });
});

it("writes initiative notation for any bonus", () => {
  expect([initiativeNotation(2), initiativeNotation(0), initiativeNotation(-1)]).toEqual(["1d20+2", "1d20+0", "1d20-1"]);
  expect([initiativeNotation(2, 1), initiativeNotation(-1, -1)]).toEqual(["2d20kh1+2", "2d20kl1-1"]);
});

describe("building from the encounter", () => {
  const row = (quantity: number, index = "goblin") => ({ pack: "srd", index, name: index === "goblin" ? "Goblin" : "Orc", source: "SRD", quantity });

  it("numbers a monster on across its split groups, each group with its own key", () => {
    const list = rosterMonsters([row(2), row(1, "orc"), row(1)]);
    expect(list.map((m) => [m.name, m.group])).toEqual([
      ["Goblin 1", "srd/goblin"],
      ["Goblin 2", "srd/goblin"],
      ["Orc", "srd/orc"],
      ["Goblin 3", "srd/goblin#2"],
    ]);
  });

  it("gives each monster the HP set in Prepare, else none", () => {
    expect(rosterMonsters([{ ...row(3), hp: [12, null] }]).map((m) => m.hp)).toEqual([12, null, null]);
  });
});

describe("linked characters", () => {
  const sheet = (id: string, linked: string | null, extra: Partial<Character> = {}): Character => ({
    id, name: id, player: "", classes: [], maxHp: 30, currentHp: 0, tempHp: null, ac: 15, initiative: 2,
    passivePerception: null, passiveInsight: null, passiveInvestigation: null, onHome: true, createdAt: 0, updatedAt: 0,
    linked, deathSaves: { successes: 1, failures: 2 }, ...extra,
  });

  const all = ["currentHp", "maxHp", "tempHp", "deathSaves"];
  const ownedBySync = (c: Character) => (c.linked === "sync" ? all : []);

  it("follows the fields a loaded addon owns, for its characters only", () => {
    const r = run([fighter("Gylbard", 12), fighter("Mira", 8), fighter("Tavi", 4), goblin("Goblin", 5)]);
    // Tavi is linked to an addon that isn't loaded: it owns nothing, so Tavi fights like any other.
    const next = followLinked(r, [sheet("Gylbard", "sync"), sheet("Mira", null), sheet("Tavi", "gone")], ownedBySync)!;
    expect(next.combatants[0]).toMatchObject({ hp: 0, maxHp: 30, tempHp: 0, deathSuccesses: 1, deathFailures: 2 });
    for (const i of [1, 2, 3]) expect(next.combatants[i]).toBe(r.combatants[i]);
    expect(followLinked(next, [sheet("Gylbard", "sync")], ownedBySync)).toBeNull(); // nothing changed: nothing to save
  });

  it("follows only what is owned", () => {
    const r = run([fighter("Gylbard", 12)]);
    const next = followLinked(r, [sheet("Gylbard", "sync")], () => ["deathSaves"])!;
    expect(next.combatants[0]).toMatchObject({ hp: 10, maxHp: 10, deathSuccesses: 1, deathFailures: 2 });
  });
});
