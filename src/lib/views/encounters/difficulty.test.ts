import { describe, expect, it } from "vitest";
import type { DifficultyTables } from "$lib/api/encounters";
import { difficulty, monsterXp } from "./difficulty";

const budgets = [
  { level: 1, low: 50, moderate: 75, high: 100 },
  { level: 3, low: 150, moderate: 225, high: 400 },
];
const table: DifficultyTables = {
  budgets,
  thresholds: [
    { level: 1, easy: 25, medium: 50, hard: 75, deadly: 100 },
    { level: 3, easy: 75, medium: 150, hard: 225, deadly: 400 },
  ],
  multipliers: [
    { party: 1, monsters: 1, multiplier: 1.5 },
    { party: 1, monsters: 2, multiplier: 2 },
    { party: 3, monsters: 1, multiplier: 1 },
    { party: 3, monsters: 2, multiplier: 1.5 },
    { party: 3, monsters: 3, multiplier: 2 },
  ],
};
const goblins = (n: number) => [{ quantity: n, xp: 50 }];

describe("monsterXp", () => {
  it("takes whole XP of zero or more and leaves anything else unknown", () => {
    expect([monsterXp(0), monsterXp(450), monsterXp(-5), monsterXp(1.5), monsterXp("50"), monsterXp(undefined)]).toEqual([0, 450, null, null, null, null]);
  });
});

describe("difficulty", () => {
  const party = [1, 1, 1, 1];
  it("reads the acceptance examples with no multiplier", () => {
    expect(difficulty(party, goblins(3), table, "2024")).toMatchObject({ edges: [100, 200, 300, 400], total: 150, band: "easy" });
    expect(difficulty(party, goblins(6), table, "2024")).toMatchObject({ total: 300, band: "medium" });
    expect(difficulty(party, goblins(8), table, "2024")).toMatchObject({ total: 400, band: "hard" });
    expect(difficulty(party, goblins(9), table, "2024")).toMatchObject({ total: 450, band: "deadly" });
  });
  it("puts exact budgets in the lower band", () => {
    expect(difficulty(party, [{ quantity: 1, xp: 200 }], table, "2024").band).toBe("easy");
    expect(difficulty(party, [{ quantity: 1, xp: 201 }], table, "2024").band).toBe("medium");
    // Trivial ends at half of Low.
    expect(difficulty(party, [{ quantity: 1, xp: 100 }], table, "2024").band).toBe("trivial");
    expect(difficulty(party, [{ quantity: 1, xp: 101 }], table, "2024").band).toBe("easy");
  });
  it("sums a mixed-level party and recalculates when a character leaves", () => {
    expect(difficulty([1, 3], [], table, "2024").edges).toEqual([100, 200, 300, 500]);
    expect(difficulty([1, 3], goblins(5), table, "2024").band).toBe("medium");
    expect(difficulty([1], goblins(5), table, "2024").band).toBe("deadly");
  });
  it("gives no rating while something is missing", () => {
    expect(difficulty([1, null], goblins(1), table, "2024")).toMatchObject({ missingLevels: 1, complete: false, band: null });
    expect(difficulty([1, 2], goblins(1), table, "2024")).toMatchObject({ missingLevels: 1, band: null });
    expect(difficulty([1], [{ quantity: 2, xp: null }, ...goblins(1)], table, "2024")).toMatchObject({ total: 50, unknownXp: 1, band: null });
    expect(difficulty([1], goblins(1), { ...table, budgets: [] }, "2024")).toMatchObject({ complete: false, band: null });
  });
  it("gives no rating without a party or monsters", () => {
    expect(difficulty([], goblins(1), table, "2024").band).toBeNull();
    expect(difficulty(party, [], table, "2024")).toMatchObject({ total: 0, band: null });
  });

  it("scales the budgets up by the allies' XP against Moderate, leaving the encounter's XP alone", () => {
    const wolf = { quantity: 2, xp: 50, ally: true }; // 100 XP on a Moderate of 300: every budget × 4/3
    expect(difficulty(party, [...goblins(6), wolf], table, "2024")).toMatchObject({ edges: [133, 267, 400, 533], total: 300, band: "medium" });
    expect(difficulty(party, goblins(6), table, "2024").band).toBe("medium");
    expect(difficulty(party, [...goblins(8), wolf], table, "2024").band).toBe("medium"); // 400: Hard without the wolves
    expect(difficulty(party, [{ ...wolf, xp: null }, ...goblins(1)], table, "2024")).toMatchObject({ unknownXp: 1, band: null });
  });

  it("multiplies the XP by the number of monsters and the party's size, by the 2014 rules", () => {
    expect(difficulty(party, goblins(1), table, "2014")).toMatchObject({ multiplier: 1, adjusted: 50, band: "trivial" });
    expect(difficulty(party, goblins(2), table, "2014")).toMatchObject({ multiplier: 1.5, adjusted: 150, band: "easy" });
    // The encounter's own XP stays as it is.
    expect(difficulty(party, goblins(6), table, "2014")).toMatchObject({ edges: [100, 200, 300, 400], total: 300, multiplier: 2, adjusted: 600, band: "deadly" });
    expect(difficulty([1, 1], goblins(1), table, "2014").multiplier).toBe(1.5);
    // Allies aren't counted as monsters.
    expect(difficulty(party, [...goblins(2), { quantity: 3, xp: 50, ally: true }], table, "2014").multiplier).toBe(1.5);
    expect(difficulty(party, goblins(2), { ...table, multipliers: [] }, "2014")).toMatchObject({ multiplier: null, complete: false, band: null });
  });

  it("starts a 2014 band at its threshold", () => {
    const band = (xp: number) => difficulty(party, [{ quantity: 1, xp }], table, "2014").band;
    expect([99, 100, 199, 200, 299, 300, 399, 400].map(band)).toEqual(["trivial", "easy", "easy", "medium", "medium", "hard", "hard", "deadly"]);
    expect(difficulty(party, goblins(1), { ...table, thresholds: [] }, "2014")).toMatchObject({ noTable: true, band: null });
  });
});
