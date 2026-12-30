<script module lang="ts">
  /** The addon's search is on in the bar: every screen has a bar of its own, and the next one goes on with it. */
  let addonOn = false;
</script>

<script lang="ts">
  // The global search bar: while typing, a dropdown of the best 8 results. Arrow keys move, Enter opens the
  // highlighted result (or the search screen when none is), Escape closes. A combobox with a listbox (WAI-ARIA).
  // With an addon's search on (SearchField), nothing shows while typing and Enter asks it in the popup with its page (AddonPopup).
  import { goto } from "$app/navigation";
  import { searchAll, type SearchHit } from "$lib/api/search";
  import { errorMessage } from "$lib/api/storage";
  import { AddonSearch } from "$lib/stores/addonSearch.svelte";
  import { campaigns, libraryHome } from "$lib/stores/campaigns.svelte";
  import { strings } from "$lib/strings";
  import { hitAddress, hitMeta, searchAddress } from "$lib/views/search/search";
  import SearchField from "./SearchField.svelte";

  let { large = false }: { large?: boolean } = $props();

  const t = strings.search;
  const id = $props.id();
  let query = $state("");
  let hits = $state<SearchHit[]>([]);
  let error = $state<string | null>(null);
  let open = $state(false);
  let active = $state(-1);
  let asked = 0; // answers to older keystrokes are dropped
  let answered = $state(""); // the text the shown hits are for
  // Inside a campaign (also in the Library opened from it): its characters (and the packs), not other campaigns'.
  const campaign = $derived(campaigns.scope ?? undefined);

  const ask = new AddonSearch(() => "global", () => ({ popup: true }));
  ask.on = addonOn;

  function ontoggle(on: boolean) {
    addonOn = on;
    find();
  }

  async function find() {
    const mine = ++asked;
    active = -1;
    open = !!query.trim() && !ask.on;
    if (!open) return void (hits = []);
    try {
      const found = await searchAll(query, 8, campaign);
      if (mine === asked) [hits, error, answered] = [found, null, query];
    } catch (e) {
      if (mine === asked) [hits, error, answered] = [[], t.error(errorMessage(e)), query];
    }
  }

  function go(address: string) {
    open = false;
    goto(address);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (!open || !hits.length || answered !== query) return; // the hits are for older text
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      active = Math.max(-1, Math.min(hits.length - 1, active + step));
    } else if (event.key === "Enter" && query.trim()) {
      event.preventDefault();
      go(open && active >= 0 ? hitAddress(hits[active], libraryHome()) : searchAddress(query, campaign));
    } else if (event.key === "Escape" && open) {
      event.preventDefault();
      open = false;
    }
  }

  function onfocusout(event: FocusEvent) {
    if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) open = false;
  }
</script>

<div class="search-bar" class:large {onfocusout}>
  <label for="{id}-input" class="sr-only">{t.label}</label>
  <SearchField search={ask} text={query} quiet onasked={() => (query = "")} {ontoggle}>
    {#snippet children(toggle)}
    <!-- Only a picture, until the addon's search is on: then it goes back to the normal search. -->
    <button type="button" class="ti ti-search" disabled={!ask.on} aria-hidden={!ask.on} aria-label={t.classic} title={ask.on ? t.classic : undefined} onclick={toggle}></button>
    <input
      id="{id}-input"
      type="search"
      role="combobox"
      autocomplete="off"
      spellcheck="false"
      placeholder={(ask.on && ask.addon?.search?.label) || t.placeholder}
      aria-autocomplete="list"
      aria-controls="{id}-list"
      aria-expanded={open}
      aria-activedescendant={open && active >= 0 ? `${id}-${active}` : undefined}
      bind:value={query}
      oninput={find}
      onfocus={() => (open = !!query.trim() && !ask.on)}
      {onkeydown}
    />
    {/snippet}
  </SearchField>
  <div class="dropdown" hidden={!open}>
    {#if error}
      <p class="message error" role="alert">{error}</p>
    {:else if answered === query && hits.length === 0}
      <p class="message" role="status">{t.noResults(query.trim())}</p>
    {/if}
    <ul id="{id}-list" role="listbox" aria-label={t.results}>
      {#each hits as hit, i (`${hit.kind}/${hit.pack}/${hit.index}`)}
        <!-- Focus stays in the input (aria-activedescendant); a click opens the result. -->
        <!-- svelte-ignore a11y_click_events_have_key_events: the input's arrow keys and Enter drive the options -->
        <li
          id="{id}-{i}"
          role="option"
          aria-selected={i === active}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => go(hitAddress(hit, libraryHome()))}
          onmousemove={() => (active = i)}
        >
          <span class="name">{hit.name}</span>
          {#if hit.detail}<span class="meta">{hit.detail}</span>{/if}
          <span class="meta">{hitMeta(hit)}</span>
        </li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .search-bar {
    position: relative;
  }

  .ti-search {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: calc(var(--space-3) + var(--space-5));
    padding: 0 0 0 var(--space-3);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--color-text-muted);
    text-align: left;
    cursor: pointer;
  }

  .ti-search:disabled {
    pointer-events: none; /* a click goes to the field under it */
  }

  input {
    width: 100%;
    min-height: var(--control-height);
    padding: 0 var(--space-3) 0 calc(var(--space-3) + var(--space-5));
    border: var(--border-width) solid var(--color-border-strong);
    border-radius: var(--radius-md);
    background: var(--color-surface);
  }

  .large input {
    min-height: var(--control-height-lg);
  }

  input::placeholder {
    color: var(--color-text-muted);
  }

  .dropdown {
    position: absolute;
    z-index: var(--z-menu);
    top: calc(100% + var(--space-1));
    left: 0;
    right: 0;
    padding: var(--space-1);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    box-shadow: var(--shadow-drawer);
  }

  .dropdown[hidden] {
    display: none;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: flex;
    flex-direction: column;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    cursor: pointer;
  }

  li[aria-selected="true"] {
    background: var(--color-accent-soft);
  }

  .name {
    font-weight: var(--weight-medium);
  }

  .meta,
  .message {
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }

  .message {
    margin: 0;
    padding: var(--space-2) var(--space-3);
  }

  .error {
    color: var(--color-danger);
  }
</style>
