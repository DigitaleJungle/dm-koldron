import { beforeEach, describe, expect, it } from "vitest";
import type { AddonSummary } from "$lib/api/addons";
import { AddonSearch, setSearchVisible } from "./addonSearch.svelte";
import { registerBackground, respond } from "./addonRequests";
import { addons } from "./addons.svelte";

const items = [{ id: "a", name: "Ada", text: "" }, { id: "b", name: "Bo", text: "" }];
let asks: { id: number; message: { question: string } }[] = [];
let field = "";
const search = () => new AddonSearch(() => field, () => ({ items: () => items }));
const found = (s: AddonSearch, text: string) => [...(s.ids(text) ?? ["none"])];

beforeEach(() => {
  asks = [];
  field = `field ${Math.random()}`; // answers are kept per field while the app is open
  addons.list = [{ id: "ai", name: "AI", search: { label: "Ask", icon: "x", class: null, entry: null }, searchCampaign: true } as AddonSummary];
  setSearchVisible("ai", true);
  registerBackground("ai", (e) => asks.push(e as (typeof asks)[number]));
});

describe("AddonSearch", () => {
  it("shows its button only while the addon says so, and in campaign lists only when it may read them", () => {
    const s = search();
    s.on = true;
    expect(s.on).toBe(true);
    addons.list = [{ ...addons.list[0], searchCampaign: false }];
    expect(s.on).toBe(false);
    addons.list = [{ ...addons.list[0], searchCampaign: true }];
    setSearchVisible("ai", false);
    expect(s.on).toBe(false);
  });

  it("shows its button in the global search only for an addon with a page to ask in", () => {
    const s = new AddonSearch(() => field, () => ({ popup: true }));
    expect(s.addon).toBeUndefined();
    addons.list = [{ ...addons.list[0], search: { label: "Ask", icon: "x", class: null, entry: "x.html" } }];
    expect(s.addon?.id).toBe("ai");
  });

  it("takes the answer to the last question only, for the field it was asked in", async () => {
    const s = search();
    s.on = true;
    const first = s.ask("gohst");
    expect([s.asking("gohst "), s.asking("ghost")]).toEqual([true, false]);
    const second = s.ask("ghost");
    respond("ai", asks[1].id, ["b"], null);
    await second;
    respond("ai", asks[0].id, ["a"], null);
    await first;
    expect([found(s, "ghost"), s.answered("ghost"), s.answered("gohst"), s.running]).toEqual([["b"], true, false, false]);
    field += " elsewhere";
    expect(s.ids("ghost")).toBeNull();
  });

  it("comes back with its answer, but not once it was switched off", async () => {
    const s = search();
    s.on = true;
    const asked = s.ask("ghost");
    respond("ai", asks[0].id, ["a"], null);
    await asked;
    const back = search();
    back.restore("ghost");
    expect([back.on, found(back, "ghost")]).toEqual([true, ["a"]]);
    back.on = false;
    const again = search();
    again.restore("ghost");
    expect(again.on).toBe(false);
  });

  it("goes on with its question when it's switched on again, as a step back to the search screen does", async () => {
    const s = search();
    s.on = true;
    const asked = s.ask("ghost");
    s.on = true;
    respond("ai", asks[0].id, ["a"], null);
    await asked;
    expect(found(s, "ghost")).toEqual(["a"]);
  });

  it("says what went wrong", async () => {
    const s = search();
    s.on = true;
    const asked = s.ask("ghost");
    respond("ai", asks[0].id, "a", null);
    await asked;
    expect([s.error, s.running, s.ids("ghost")]).toEqual([expect.stringContaining("AI"), false, null]);
  });
});
