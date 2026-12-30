<script lang="ts">
  import { afterNavigate, goto } from "$app/navigation";
  import { page } from "$app/state";
  import { catalogRows, type CatalogRow } from "$lib/api/catalog";
  import { errorMessage } from "$lib/api/storage";
  import SearchField from "$lib/components/SearchField.svelte";
  import { AddonSearch } from "$lib/stores/addonSearch.svelte";
  import { gotoReplacing, keepScroll } from "$lib/stores/history.svelte";
  import { campaigns } from "$lib/stores/campaigns.svelte";
  import { strings } from "$lib/strings";
  import type { Snippet } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { CATEGORIES, ENTRY_CATEGORIES, categoryById, entryCategory, filterOptions, selectRows, sourceCounts } from "./catalog";
  import CatalogEntry from "./CatalogEntry.svelte";
  import SideColumn from "./SideColumn.svelte";

  let {
    reloadKey,
    onopensettings,
    collapsed,
    bottom,
  }: {
    reloadKey: number;
    onopensettings: () => void;
    /** The Sources column is hidden. */
    collapsed: boolean;
    /** At the Sources column's foot (the Library's Settings gear). */
    bottom?: Snippet;
  } = $props();

  const t = strings.catalog;
  const PAGE_SIZE = 50;

  // Everything is in the address: ?tab=catalog&cat=…&q=…&sort=[-]column&page=…&f.<filter>=…&src=<pack>…&entry=<pack>/<index>
  const params = $derived(page.url.searchParams);
  const category = $derived(categoryById(params.get("cat")));
  const sortParam = $derived(params.get("sort") ?? "name");
  const sort = $derived(sortParam.replace(/^-/, ""));
  const desc = $derived(sortParam.startsWith("-"));
  const chosen = $derived(Object.fromEntries(category.filters.map((f) => [f.id, params.getAll(`f.${f.id}`)])));
  const entry = $derived(params.get("entry"));
  const sources = $derived(params.getAll("src"));

  // Typed text filters at once; the address follows, so it's kept when coming back from an entry.
  let search = $state(page.url.searchParams.get("q") ?? "");
  // Back (or Forward) can land on another list's address while the Catalog stays on screen: take its search again.
  afterNavigate(({ type }) => {
    if (type !== "popstate") return;
    search = page.url.searchParams.get("q") ?? "";
    ask.restore(search);
  });
  const ask = new AddonSearch(() => `catalog:${category.id}:${campaigns.scope ?? ""}`, () => ({ kinds: category.id === "all" ? ENTRY_CATEGORIES.map((c) => c.id) : [category.id] }));
  ask.restore(page.url.searchParams.get("q") ?? "");
  let rows = $state.raw<CatalogRow[]>();
  let error = $state<string>();

  $effect(() => {
    const { id, fields } = category;
    void reloadKey;
    rows = undefined;
    error = undefined;
    let stale = false;
    // The All tab loads every entry type, with no extra fields.
    const load = id === "all" ? Promise.all(ENTRY_CATEGORIES.map((cat) => catalogRows(cat.id, []))).then((lists) => lists.flat()) : catalogRows(id, fields);
    load
      .then((list) => {
        if (stale) return;
        rows = list;
        for (const r of list) for (const { pack, source } of [r, ...r.others]) sourceNames.set(pack, source);
      })
      .catch((e) => !stale && (error = errorMessage(e)));
    return () => (stale = true);
  });

  // A ticked source stays listed (with 0) in a category it has no entries in, by the name it was last seen with.
  const sourceNames = new SvelteMap<string, string>();
  const sourceList = $derived.by(() => {
    const list = rows ? sourceCounts(rows) : [];
    const missing = sources.filter((p) => !list.some((s) => s.pack === p)).map((pack) => ({ pack, name: sourceNames.get(pack) ?? pack, count: 0 }));
    return [...list, ...missing].sort((a, b) => a.name.localeCompare(b.name));
  });
  const count = new Intl.NumberFormat();

  const filters = $derived(rows ? category.filters.map((f) => ({ ...f, options: filterOptions(rows!, f) })).filter((f) => f.options.length > 1) : []);
  const selected = $derived(rows ? selectRows(ask.rows(rows, search), category, { search: ask.on ? "" : search, filters: chosen, sort, desc, sources }) : []);
  const pages = $derived(Math.max(1, Math.ceil(selected.length / PAGE_SIZE)));
  const pageNumber = $derived(Math.min(pages, Math.max(1, Number(params.get("page")) || 1)));
  const shown = $derived(selected.slice((pageNumber - 1) * PAGE_SIZE, pageNumber * PAGE_SIZE));

  /** The address with these changes; null removes a parameter. Anything but paging starts at page 1 again. */
  function href(changes: Record<string, string | string[] | null>) {
    const next = new URLSearchParams(params);
    next.set("tab", "catalog");
    if (!("page" in changes)) next.delete("page");
    for (const [key, value] of Object.entries(changes)) {
      next.delete(key);
      for (const v of value === null ? [] : Array.isArray(value) ? value : [value]) next.append(key, v);
    }
    return `?${next}`;
  }

  // Search, filters, sort and paging refine the list in place (no Back step), keeping focus in the search box.
  const go = (changes: Record<string, string | string[] | null>) => gotoReplacing(href(changes), { keepFocus: true, noScroll: true });
  // Another page starts at its top (the table, and the whole pane in a narrow window).
  let pane: HTMLElement | undefined = $state();
  let tableWrap: HTMLElement | undefined = $state();
  function toPage(event: MouseEvent, to: number) {
    event.preventDefault();
    go({ page: String(to) }).then(() => {
      pane?.scrollTo({ top: 0 });
      tableWrap?.scrollTo({ top: 0 });
    });
  }

  function toggleOption(filterId: string, option: string) {
    const current = chosen[filterId] ?? [];
    go({ [`f.${filterId}`]: current.includes(option) ? current.filter((o) => o !== option) : [...current, option] });
  }

  function toggleSource(pack: string) {
    go({ src: sources.includes(pack) ? sources.filter((p) => p !== pack) : [...sources, pack] });
  }

  function sortBy(id: string) {
    go({ sort: sort === id && !desc ? `-${id}` : id });
  }

  const ariaSort = (id: string) => (sort === id ? (desc ? "descending" : "ascending") : undefined);
  const entryHref = (row: CatalogRow) => href({ entry: `${row.pack}/${row.index}`, kind: category.id === "all" ? row.kind : null, page: String(pageNumber) });
  const anyFilter = $derived(Object.values(chosen).some((options) => options.length > 0));
  const clearFilters = () => go(Object.fromEntries(category.filters.map((f) => [`f.${f.id}`, null])));
  // A category tab starts without the last one's search, filters or sort, keeping the sources. It takes the current
  // place in the history, as the Library's tabs do, so Back leaves the Catalog instead of stepping through categories.
  const categoryHref = (id: string) => `?${new URLSearchParams([["tab", "catalog"], ["cat", id], ...sources.map((p) => ["src", p])])}`;
  function openCategory(event: MouseEvent, id: string) {
    event.preventDefault();
    search = "";
    gotoReplacing(categoryHref(id));
  }
</script>

{#if entry}
  {@const [pack, ...rest] = entry.split("/")}
  <CatalogEntry category={category.id === "all" ? entryCategory(params.get("kind") ?? "") : category} {pack} index={rest.join("/")} {reloadKey} />
{:else}
  <div class="body">
  <SideColumn id="catalog-sources" {collapsed} {bottom}>
    <div class="sources-head">
      <h2 class="label" id="sources-title">{t.sources}</h2>
      {#if sources.length}<button class="btn small" onclick={() => go({ src: null })}>{t.clearSources}</button>{/if}
    </div>
    <ul class="sources" aria-labelledby="sources-title">
      {#each sourceList as source (source.pack)}
        <li>
          <label class="source">
            <input type="checkbox" checked={sources.includes(source.pack)} onchange={() => toggleSource(source.pack)} />
            <span class="source-name">{source.name}</span>
            <span class="muted count">{count.format(source.count)}</span>
          </label>
        </li>
      {/each}
    </ul>
  </SideColumn>
  <div class="catalog" bind:this={pane} use:keepScroll={{ id: "catalog", url: page.url.href, ready: !!rows }}>
    <nav class="categories" aria-label={t.categoriesLabel}>
      {#each CATEGORIES as cat (cat.id)}
        <a href={categoryHref(cat.id)} onclick={(e) => openCategory(e, cat.id)} aria-current={cat.id === category.id ? "page" : undefined}>{cat.label}</a>
      {/each}
    </nav>

    <div class="tools">
      <label for="catalog-search" class="sr-only">{t.search(category.label)}</label>
      <SearchField search={ask} text={search} --field-width="min(100%, var(--select-width))">
        <input id="catalog-search" class="text-field" type="search" placeholder={t.search(category.label)} bind:value={search} oninput={() => go({ q: search || null })} />
      </SearchField>
      {#each filters as filter (filter.id)}
        <fieldset class="filter">
          <legend class="label">{filter.label}</legend>
          {#each filter.options as option (option)}
            <button class="chip" aria-pressed={chosen[filter.id]?.includes(option) ?? false} onclick={() => toggleOption(filter.id, option)}>{option}</button>
          {/each}
        </fieldset>
      {/each}
      {#if anyFilter}
        <button class="btn clear" onclick={clearFilters}>
          <i class="ti ti-x" aria-hidden="true"></i>
          {t.clearFilters}
        </button>
      {/if}
    </div>

    {#if error}
      <p class="message error" role="alert">{t.loadError(error)}</p>
    {:else if !rows}
      <p class="message" role="status">{t.loading}</p>
    {:else if rows.length === 0}
      {#if category.id === "all"}
        <!-- Nothing in any category: no pack with entries is on. -->
        <div class="empty">
          <h1>{strings.library.empty}</h1>
          <button class="btn btn-primary" onclick={onopensettings}>{strings.library.openSettings}</button>
        </div>
      {:else}
        <p class="message">{t.empty(category.label)}</p>
      {/if}
    {:else if selected.length === 0}
      <p class="message">{t.noMatches}</p>
    {:else}
      <!-- The table scrolls here; in a narrow window the whole pane above does. Both come back to where they were. -->
      <div class="table-wrap" bind:this={tableWrap} use:keepScroll={{ id: "catalog-table", url: page.url.href, ready: !!rows }}>
        <table>
          <thead>
            <tr>
              {#each [{ id: "name", label: t.columns.name }, ...category.columns, { id: "source", label: t.columns.source }] as col (col.id)}
                <th aria-sort={ariaSort(col.id)}>
                  <button class="sort" onclick={() => sortBy(col.id)}>
                    {col.label}
                    {#if sort === col.id}<i class="ti {desc ? 'ti-chevron-down' : 'ti-chevron-up'}" aria-hidden="true"></i>{/if}
                  </button>
                </th>
              {/each}
            </tr>
          </thead>
          <tbody>
            <!-- The type is in the key: an index is only unique within its type (All has the shield spell and the shield). -->
            {#each shown as row (`${row.kind}/${row.pack}/${row.index}`)}
              <!-- The name is the link (keyboard); the whole row is clickable for the mouse. -->
              <!-- A click on the link itself is the link's: stopping it there would also stop the app's own
                   navigation, and the whole page would load again (losing the list's scroll position). -->
              <tr onclick={(e) => !(e.target as Element).closest("a") && goto(entryHref(row))}>
                <td class="name"><a href={entryHref(row)}>{row.name}</a></td>
                {#each category.columns as col (col.id)}
                  <td>{col.value(row)}</td>
                {/each}
                <td class="muted">{[row.source, ...row.others.map((o) => o.source)].join(", ")}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      {#if pages > 1}
        <div class="paging">
          <a class="btn" href={href({ page: String(pageNumber - 1) })} onclick={(e) => toPage(e, pageNumber - 1)} aria-label={t.previous} aria-disabled={pageNumber === 1} class:disabled={pageNumber === 1}>
            <i class="ti ti-chevron-left" aria-hidden="true"></i>
          </a>
          <span role="status">{t.range((pageNumber - 1) * PAGE_SIZE + 1, Math.min(pageNumber * PAGE_SIZE, selected.length), selected.length)}</span>
          <a class="btn" href={href({ page: String(pageNumber + 1) })} onclick={(e) => toPage(e, pageNumber + 1)} aria-label={t.next} aria-disabled={pageNumber === pages} class:disabled={pageNumber === pages}>
            <i class="ti ti-chevron-right" aria-hidden="true"></i>
          </a>
        </div>
      {/if}
    {/if}
  </div>
  </div>
{/if}

<style>
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .sources-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--control-height-sm);
    margin-bottom: var(--space-2);
  }

  .sources {
    display: flex;
    flex-direction: column;
    list-style: none;
  }

  .source {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) 0;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .source input {
    margin: 0;
    accent-color: var(--color-accent);
  }

  .source-name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .count {
    font-variant-numeric: tabular-nums;
  }

  .small {
    min-height: var(--control-height-sm);
    padding: 0 var(--space-3);
  }

  .catalog {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-4) var(--space-6) var(--corner-clearance);
  }

  .categories {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .categories a {
    padding: var(--space-2) var(--space-3);
    border-bottom: var(--space-1) solid transparent;
    color: var(--color-text-muted);
    font-weight: var(--weight-medium);
    text-decoration: none;
  }

  .categories a[aria-current="page"] {
    border-bottom-color: var(--color-accent);
    color: var(--color-text);
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-3) var(--space-5);
  }

  .filter {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    border: none;
  }

  .filter legend {
    float: left;
    margin-right: var(--space-2);
  }

  .table-wrap {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }

  th {
    position: sticky;
    top: 0;
    padding: 0;
    border-bottom: var(--border-width) solid var(--color-border-strong);
    background: var(--color-bg);
    text-align: left;
  }

  .sort {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    width: 100%;
    padding: var(--space-2);
    border: none;
    background: transparent;
    font-weight: var(--weight-semibold);
    text-align: left;
    cursor: pointer;
  }

  td {
    padding: var(--space-2);
    border-bottom: var(--border-width) solid var(--color-border);
    vertical-align: top;
  }

  tbody tr {
    cursor: pointer;
  }

  tbody tr:hover {
    background: var(--color-surface-sunken);
  }

  .name a {
    font-weight: var(--weight-medium);
    text-decoration: none;
  }

  .muted {
    color: var(--color-text-muted);
  }

  .paging {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    font-size: var(--text-sm);
  }

  .paging .btn {
    color: var(--color-text);
    text-decoration: none;
  }

  .paging .disabled {
    opacity: 0.4;
    pointer-events: none;
  }

  .message {
    color: var(--color-text-muted);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
  }

  .empty h1 {
    font-size: var(--text-xl);
    font-weight: var(--weight-bold);
  }

  .message.error {
    color: var(--color-danger);
  }

  @media (max-width: 720px) {
    .body {
      flex-direction: column;
    }

    .catalog {
      padding: var(--space-3) var(--space-4) var(--corner-clearance);
    }
  }
</style>
