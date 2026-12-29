// Encounter difficulty: XP per character against the monsters' total XP. By the 2024 rules that total counts as it is,
// and a budget is the most its band holds. By the 2014 rules it's multiplied first, by how many monsters there are (and
// the party's size), and a threshold is where its band starts. The tables come from the packs, each monster's XP from
// its own entry.
import type { DifficultyTables } from "$lib/api/encounters";
import type { DifficultyRules } from "$lib/api/settings";

export type Rules = Exclude<DifficultyRules, "both">;
export const rulesets = (choice: DifficultyRules): Rules[] => (choice === "both" ? ["2014", "2024"] : [choice]);

/** Named as in 2014; the 2024 rules' Low, Moderate and High are easy, medium and hard (strings has each one's terms). */
export const BANDS = ["trivial", "easy", "medium", "hard", "deadly"] as const;
export type Band = (typeof BANDS)[number];

export type Difficulty = {
  /** The XP between the bands, for the characters with a known level, scaled up by the allies (see `difficulty`):
   *  half of Low, Low, Moderate and High by the 2024 rules; Easy, Medium, Hard and Deadly by the 2014 rules. */
  edges: number[];
  /** The ruleset's XP per level isn't in any pack. */
  noTable: boolean;
  /** The enemies' own XP. */
  total: number;
  /** What `total` is multiplied by: 1 by the 2024 rules, null when the table has no row for it. */
  multiplier: number | null;
  /** `total` multiplied: what's held against the edges. */
  adjusted: number;
  missingLevels: number;
  unknownXp: number;
  complete: boolean;
  /** Only when there's a party, monster XP and nothing missing. */
  band: Band | null;
};

/** A monster entry's XP, or null when it has none usable; unknown XP never becomes zero. */
export const monsterXp = (xp: unknown): number | null => (typeof xp === "number" && Number.isInteger(xp) && xp >= 0 ? xp : null);

/** `levels` per selected character (null when unknown), `monsters` per roster row (xp null when unknown). Allies don't
 *  add to the encounter's XP: they make the party stronger, each edge multiplied by (Moderate + the allies' XP) /
 *  Moderate (Hard, by the 2014 rules), so the bands keep their proportions (our own rule: the tables have none for allies). They
 *  don't count for the multiplier. */
export function difficulty(levels: (number | null)[], monsters: { quantity: number; xp: number | null; ally?: boolean }[], tables: DifficultyTables, rules: Rules): Difficulty {
  const perLevel: { level: number; xp: number[] }[] =
    rules === "2014"
      ? tables.thresholds.map((r) => ({ level: r.level, xp: [r.easy, r.medium, r.hard, r.deadly] }))
      : tables.budgets.map((r) => ({ level: r.level, xp: [r.low / 2, r.low, r.moderate, r.high] }));
  const sums = [0, 0, 0, 0];
  let missingLevels = 0;
  for (const level of levels) {
    const row = perLevel.find((b) => b.level === level);
    if (!row) missingLevels++;
    else row.xp.forEach((xp, i) => (sums[i] += xp));
  }
  const xpOf = (ally: boolean) => monsters.filter((m) => !!m.ally === ally).reduce((sum, m) => sum + (m.xp ?? 0) * m.quantity, 0);
  const allies = xpOf(true);
  const edges = allies > 0 && sums[2] > 0 ? sums.map((xp) => Math.round((xp * (sums[2] + allies)) / sums[2])) : sums;
  const total = xpOf(false);
  const unknownXp = monsters.filter((m) => m.xp === null).length;
  const count = monsters.reduce((n, m) => n + (m.ally ? 0 : m.quantity), 0);
  // Rows come by party, then monsters, so the last that fits is the nearest. An empty side reads as one.
  const fits = tables.multipliers.findLast((m) => m.party <= Math.max(levels.length, 1) && m.monsters <= Math.max(count, 1));
  const multiplier = rules === "2024" ? 1 : (fits?.multiplier ?? null);
  const adjusted = total * (multiplier ?? 1);
  const noTable = perLevel.length === 0;
  const complete = !noTable && multiplier !== null && missingLevels === 0 && unknownXp === 0;
  const edge = edges.findIndex((xp) => (rules === "2014" ? adjusted < xp : adjusted <= xp));
  const band: Band | null = !complete || levels.length === 0 || total === 0 ? null : BANDS[edge === -1 ? 4 : edge];
  return { edges, noTable, total, multiplier, adjusted, missingLevels, unknownXp, complete, band };
}
