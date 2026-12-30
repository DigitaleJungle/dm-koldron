// Searching through an addon (its manifest's `search`): a button in every search field (SearchField) switches it on;
// Enter then sends the text to the addon's background page, and the field's list shows what it answers.
import type { AddonSummary } from "$lib/api/addons";
import type { SearchHit } from "$lib/api/search";
import { errorMessage } from "$lib/api/storage";
import { strings } from "$lib/strings";
import { answeredHits, answeredIds, type AskItem } from "$lib/views/search/ask";
import { addons } from "./addons.svelte";
import { sendRequest } from "./addonRequests";
import { campaignPacksOff } from "./campaigns.svelte";

/** The addons that show their button now (`search.setVisible`); none until they say so. */
const visible = $state<Record<string, boolean>>({});

export function setSearchVisible(addon: string, shown: boolean) {
  visible[addon] = shown;
}

/** What a field searches: kinds of pack content, a list of a campaign's own things, or everything (the global search,
 *  whose text goes to the addon's page in a popup instead: `askPopup`). */
export type AskScope = { kinds: string[] } | { items: () => AskItem[] } | { popup: true };

type Answer = { field: string; question: string; hits: SearchHit[]; ids: Set<string> };

/** Each field's last answer while the app is open, so Back finds it again. */
const kept = new Map<string, Answer>();

/** One search field's state. `field` names the field and what it searches; an answer for another one doesn't count. */
export class AddonSearch {
  #pressed = $state(false);
  #answer = $state.raw<Answer | null>(null);
  #asked = 0;
  #asking = "";
  running = $state(false);
  error = $state<string | null>(null);

  constructor(
    readonly field: () => string,
    readonly scope: () => AskScope,
  ) {}

  // shortcut: one addon's button at a time, the first that shows it; a second searching addon needs a choice.
  get addon(): AddonSummary | undefined {
    const scope = this.scope();
    return addons.list.find((a) => a.search && visible[a.id] && (!("items" in scope) || a.searchCampaign) && (!("popup" in scope) || a.search.entry));
  }

  get popup(): boolean {
    return "popup" in this.scope();
  }

  get on(): boolean {
    return this.#pressed && !!this.addon;
  }

  set on(on: boolean) {
    if (on === this.#pressed) return; // a question on its way goes on
    if (!on) kept.delete(this.field()); // Back doesn't switch it on again
    this.#pressed = on;
    this.#asked++; // an answer still on its way is for nothing
    [this.running, this.error] = [false, null];
  }

  /** Switched on again with the last answer, when the field comes back with that question in it. */
  restore(text: string) {
    const last = kept.get(this.field());
    if (last?.question !== text.trim()) return;
    [this.#answer, this.#pressed] = [last, true];
  }

  /** The text is the question an answer is on its way for. */
  asking(text: string): boolean {
    return this.running && this.#asking === `${this.field()}/${text.trim()}`;
  }

  #current(text: string): Answer | null {
    return this.on && text.trim() && this.#answer?.field === this.field() ? this.#answer : null;
  }

  /** The text is the question already answered. */
  answered(text: string): boolean {
    return this.#current(text)?.question === text.trim();
  }

  /** What was found, best first; null while there's no answer (or the field is empty). */
  hits(text: string): SearchHit[] | null {
    return this.#current(text)?.hits ?? null;
  }

  /** The ids found among the campaign's things; null while there's no answer (or the field is empty). */
  ids(text: string): Set<string> | null {
    return this.#current(text)?.ids ?? null;
  }

  /** The Catalog rows found, in the rows' order; all of them while there's no answer. */
  rows<T extends { pack: string; index: string; kind: string; others: { pack: string; index: string }[] }>(rows: T[], text: string): T[] {
    const hits = this.hits(text);
    if (!hits) return rows;
    const found = new Set(hits.map((h) => `${h.kind}/${h.pack}/${h.index}`));
    return rows.filter((r) => [r, ...r.others].some((v) => found.has(`${r.kind}/${v.pack}/${v.index}`)));
  }

  async ask(text: string): Promise<void> {
    const [addon, scope, field, question] = [this.addon, this.scope(), this.field(), text.trim()];
    if (!addon || !question || "popup" in scope) return;
    const mine = ++this.#asked;
    [this.running, this.error, this.#asking] = [true, null, `${field}/${question}`];
    try {
      const answer: Answer = { field, question, hits: [], ids: new Set() };
      const send = (what: object) => sendRequest(null, addon.id, { type: "search", question, ...what });
      if ("items" in scope) {
        const items = $state.snapshot(scope.items());
        const ids = answeredIds(items.length ? await send({ items }) : [], items);
        if (!ids) throw new Error(strings.search.badAnswer(addon.name));
        answer.ids = new Set(ids);
      } else {
        const packsOff = campaignPacksOff();
        const hits = answeredHits(await send({ kinds: [...scope.kinds], packsOff }), scope.kinds, packsOff);
        if (!hits) throw new Error(strings.search.badAnswer(addon.name));
        answer.hits = hits;
      }
      if (mine !== this.#asked) return;
      kept.set(field, answer);
      this.#answer = answer;
    } catch (e) {
      if (mine === this.#asked) this.error = strings.search.error(errorMessage(e));
    } finally {
      if (mine === this.#asked) this.running = false;
    }
  }
}
