// What the app sends an addon that searches (the manifest's `search`, addons/addons.md) and what it takes back.
import type { Character } from "$lib/api/characters";
import type { Encounter } from "$lib/api/encounters";
import type { SearchHit } from "$lib/api/search";
import type { Location, Npc } from "$lib/api/world";
import { classLine } from "$lib/views/characters/characters";

/** One of a campaign's own things to choose from: they're in no index an addon can search. */
export type AskItem = { id: string; name: string; text: string };

/** A rich text note as plain text. */
const plain = (html: string) => html.replace(/<[^>]*>/g, " ").replace(/&nbsp;/g, " ").replace(/\s+/g, " ").trim();
const lines = (parts: Record<string, string>) =>
  Object.entries(parts).filter(([, text]) => plain(text)).map(([name, text]) => `${name}: ${plain(text)}`).join("\n");

export const characterItem = (c: Character): AskItem => ({ id: c.id, name: c.name, text: lines({ Class: classLine(c), Player: c.player, Party: c.onHome ? "yes" : "no" }) });

export const encounterItem = (e: Encounter): AskItem => ({
  id: e.id,
  name: e.name,
  text: lines({ Monsters: e.monsters.map((m) => `${m.name} ×${m.quantity}`).join(", "), Notes: e.notes.description }),
});

export const locationItem = (l: Location): AskItem => ({ id: l.id, name: l.name, text: lines({ Atmosphere: l.atmosphere, Purpose: l.purpose, Secrets: l.secrets }) });

export const npcItem = (n: Npc): AskItem => ({
  id: n.id,
  name: n.name,
  text: lines({ Race: n.race, Gender: n.gender, Age: n.age, Job: n.job, Alignment: n.alignment, Summary: n.summary, Motivation: n.motivation, Traits: n.traits, Backstory: n.backstory }),
});

const MAX_HITS = 300;

/** The addon's answer to a question about pack content: results of `search.query`. What
 *  isn't one of the kinds asked for, or is from a pack the campaign leaves out, is dropped. Null: not a list. */
export function answeredHits(answer: unknown, kinds: string[], packsOff: string[]): SearchHit[] | null {
  if (!Array.isArray(answer)) return null;
  const text = (v: unknown): v is string => typeof v === "string";
  const seen = new Set<string>();
  return answer.slice(0, MAX_HITS).flatMap((h): SearchHit[] => {
    if (!h || ![h.kind, h.pack, h.index, h.name, h.source].every(text) || !kinds.includes(h.kind) || packsOff.includes(h.pack)) return [];
    const section = h.kind === "rule-sections";
    const key = `${h.kind}/${h.pack}/${h.index}`;
    if ((section && !text(h.chapterIndex)) || seen.has(key)) return [];
    seen.add(key);
    return [{
      kind: h.kind,
      pack: h.pack,
      source: h.source,
      index: h.index,
      name: h.name,
      chapterIndex: section ? h.chapterIndex : null,
      chapterName: section && text(h.chapterName) ? h.chapterName : null,
      campaign: null,
      detail: null,
      state: null,
    }];
  });
}

/** The addon's answer to a question about `items`: the ids of those that fit. Null: not a list. */
export const answeredIds = (answer: unknown, items: AskItem[]): string[] | null =>
  Array.isArray(answer) ? items.map((i) => i.id).filter((id) => answer.includes(id)) : null;
