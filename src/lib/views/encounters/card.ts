// What an encounter card shows (the Encounters screen, and a scene's links in session prep): the monsters strongest
// first (for the collage), how many, difficulty, XP and the party. Allies are the party's: left out of the collage and
// the count, named after the characters in the party line.
import type { CatalogRow } from "$lib/api/catalog";
import type { Character } from "$lib/api/characters";
import type { DifficultyTables, Encounter, RosterEntry } from "$lib/api/encounters";
import { difficultyRules } from "$lib/stores/difficultyRules.svelte";
import { strings } from "$lib/strings";
import { difficulty, monsterXp, rulesets, type Band, type Rules } from "./difficulty";
import { characterLevel, encounterParty, entryKey, rowKeys } from "./roster";

/** Each difficulty's icon. */
export const BAND_ICONS: Record<Band, string> = { trivial: "ti-feather", easy: "ti-shield", medium: "ti-sword", hard: "ti-flame", deadly: "ti-skull" };

export type CardRow = RosterEntry & { key: string; image: string | null };
/** An encounter's band by one ruleset; `label` names the ruleset, only when both are shown. */
export type Rating = { rules: Rules; label: string | null; band: Band | null };
export type EncounterCardData = Encounter & { count: number; ratings: Rating[]; xp: number; partyLine: string; rows: CardRow[] };

const t = strings.encounters;

/** A band by the rulesets shown: "Hard", "High", or "Hard / High" for both. */
export const bandName = (band: Band, rules: Rules[]) => [...new Set(rules.map((r) => t.meter.bands[r][band]))].join(" / ");

/** "Hard", or "2014 Hard" when both rulesets are shown. */
export const ratingText = (r: Rating) => [r.label, r.band ? t.meter.bands[r.rules][r.band] : t.meter.noRating].filter(Boolean).join(" ");

function partyText(ids: string[], characterById: Map<string, Character>) {
  if (ids.length === 0) return t.list.noParty;
  const levels = ids.map((id) => characterLevel(characterById.get(id)?.classes));
  const known = levels.every((l) => l !== null) ? (levels as number[]) : null;
  return t.list.party(ids.length, known && Math.min(...known), known && Math.max(...known));
}

/** The characters, then the allies ("4 × lvl 3 + Wolf ×2"); allies alone without "No party". */
function partyLine(party: string[], characterById: Map<string, Character>, allies: RosterEntry[]) {
  const names = allies.map((m) => t.list.ally(m.name, m.quantity));
  return [...(party.length || !names.length ? [partyText(party, characterById)] : []), ...names].join(" + ");
}

/** `byKey`: the monsters' catalog rows (with `xp`, and `image` for pictures); `characters`: null when not loaded.
 *  Rated by the rules chosen in Settings → Rules. */
export function encounterCard(e: Encounter, byKey: Map<string, CatalogRow>, characters: Character[] | null, tables: DifficultyTables): EncounterCardData {
  const characterById = new Map((characters ?? []).map((c) => [c.id, c]));
  const party = encounterParty(e.partyMode, e.party, characters); // as in Prepare
  const xps = e.monsters.map((m) => monsterXp(byKey.get(entryKey(m))?.fields.xp));
  const levels = party.map((id) => characterLevel(characterById.get(id)?.classes));
  const monsters = e.monsters.map((m, i) => ({ quantity: m.quantity, xp: xps[i], ally: m.ally }));
  const results = rulesets(difficultyRules.choice).map((rules) => ({ rules, ...difficulty(levels, monsters, tables, rules) }));
  const keys = rowKeys(e.monsters); // a split group is its own hexagon
  const rows = e.monsters
    .map((m, i) => {
      const image = byKey.get(entryKey(m))?.fields.image;
      return { row: { ...m, key: keys[i], image: typeof image === "string" ? image : null }, xp: xps[i] ?? 0 };
    })
    .filter(({ row }) => !row.ally)
    .sort((a, b) => b.xp - a.xp) // the strongest goes in the middle, the rest outward
    .map(({ row }) => row);
  return {
    ...e,
    count: e.monsters.reduce((n, m) => n + (m.ally ? 0 : m.quantity), 0),
    ratings: results.map(({ rules, band }) => ({ rules, label: results.length > 1 ? rules : null, band })),
    xp: results[0].total,
    partyLine: partyLine(party, characterById, e.monsters.filter((m) => m.ally)),
    rows,
  };
}
