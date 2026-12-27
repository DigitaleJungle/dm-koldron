import { describe, expect, it } from "vitest";
import type { Npc } from "$lib/api/world";
import { answeredHits, answeredIds, npcItem } from "./ask";

const hit = { kind: "monsters", pack: "srd", source: "SRD", index: "ghast", name: "Ghast", excerpt: "x" };

describe("what an addon's search answers", () => {
  it("keeps only results of the kinds and packs asked for, each once", () => {
    const section = { ...hit, kind: "rule-sections", index: "blinded", chapterIndex: "glossary", chapterName: "Glossary" };
    const hits = answeredHits([hit, hit, { ...hit, pack: "off" }, { ...hit, kind: "spells" }, { ...hit, name: null }, null, section, { ...section, index: "b", chapterIndex: null }], ["monsters", "rule-sections"], ["off"]);
    expect(hits?.map((h) => [h.index, h.chapterIndex, h.campaign])).toEqual([["ghast", null, null], ["blinded", "glossary", null]]);
    expect(answeredHits({ hits: [] }, ["monsters"], [])).toBeNull();
  });

  it("keeps only ids that were asked about", () => {
    const items = [{ id: "a", name: "A", text: "" }, { id: "b", name: "B", text: "" }];
    expect(answeredIds(["b", "z", 3], items)).toEqual(["b"]);
    expect(answeredIds("b", items)).toBeNull();
  });

  it("sends an NPC's filled-in fields as plain text, without its stats or picture", () => {
    const npc = { id: "n", name: "Ada", race: "Dwarf", gender: "", age: "", job: "Smith", alignment: "", summary: "<p>Runs the <b>forge</b></p>", motivation: "", traits: "<p></p>", backstory: "", stats: { ac: "10" }, portrait: { path: "C:/x.png" } } as unknown as Npc;
    expect(npcItem(npc)).toEqual({ id: "n", name: "Ada", text: "Race: Dwarf\nJob: Smith\nSummary: Runs the forge" });
  });
});
