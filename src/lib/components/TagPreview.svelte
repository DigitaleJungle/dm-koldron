<script lang="ts">
  // Shown rich text with a preview card for its tags (@ links to a Catalog entry or a character): hovering or focusing a
  // tag shows the entry's facts and text under it; leaving it (and the card) or Escape hides it. The pointer can move
  // into the card to scroll it. Previews are loaded once per tag. With `world`, an NPC's or location's tag shows its
  // card from the trees.
  import type { Snippet } from "svelte";
  import { goto } from "$app/navigation";
  import { tagAddress } from "$lib/components/richtext";
  import { libraryHome } from "$lib/stores/campaigns.svelte";
  import { errorMessage } from "$lib/api/storage";
  import { strings } from "$lib/strings";
  import { loadPreview, type Preview } from "$lib/views/search/preview";
  import { isWorldTag, kindLabel, NPC_TAG } from "$lib/views/search/search";
  import type { World } from "$lib/api/world";
  import WorldEntryCard from "$lib/views/sessions/WorldEntryCard.svelte";

  let { children, world }: { children: Snippet; world?: World } = $props();

  const SHOW_MS = 300;
  const HIDE_MS = 150;
  const id = $props.id();
  let card: HTMLElement | undefined = $state();
  let shown = $state<{ name: string; kind: string; index: string; preview: Preview | null; error: string | null } | null>(null);
  /** The NPC or location a world tag names, while it still exists. */
  const entry = $derived(shown && world ? (shown.kind === NPC_TAG ? world.npcs : world.locations).find((e) => e.id === shown!.index) : undefined);
  let anchor: HTMLAnchorElement | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const cache = new Map<string, Promise<Preview>>();

  const tagOf = (target: EventTarget | null) => (target instanceof Element ? target.closest<HTMLAnchorElement>("a[data-kind]") : null);

  // A tag in a pack's text links to `/tag/<kind>/<pack>/<index>` (Rust's `render` can't know which Library is open):
  // open the entry in the Library worked in. A note's tag already has its own address.
  function openTag(event: MouseEvent) {
    const a = tagOf(event.target);
    if (!a?.getAttribute("href")?.startsWith("/tag/")) return;
    event.preventDefault();
    const { kind = "", pack = "", index = "" } = a.dataset;
    hide(true);
    goto(tagAddress({ kind, pack, index, campaign: null }, libraryHome()));
  }

  function show(a: HTMLAnchorElement) {
    clearTimeout(timer);
    if (a === anchor) return;
    timer = setTimeout(() => {
      anchor = a;
      const { kind = "", pack = "", index = "", campaign } = a.dataset;
      a.setAttribute("aria-describedby", `${id}-card`);
      if (isWorldTag(kind)) return void (shown = { name: a.textContent ?? "", kind, index, preview: null, error: null });
      const key = `${kind}/${pack}/${index}`;
      if (!cache.has(key)) cache.set(key, loadPreview({ kind, pack, index, campaign: campaign ?? null }));
      shown = { name: a.textContent ?? "", kind, index, preview: null, error: null };
      const current = shown; // the state's proxy, to tell later whether this tag is still the one shown
      cache.get(key)!.then(
        (p) => shown === current && (shown.preview = p),
        (e) => {
          cache.delete(key); // tried again next time
          if (shown === current) shown.error = errorMessage(e);
        },
      );
    }, anchor ? 0 : SHOW_MS);
  }

  function hide(now = false) {
    clearTimeout(timer);
    const go = () => {
      anchor?.removeAttribute("aria-describedby");
      anchor = null;
      shown = null;
    };
    if (now) go();
    else timer = setTimeout(go, HIDE_MS);
  }

  // Under the tag, kept inside the window; placed again once the preview has loaded (its size changes).
  $effect(() => {
    void shown?.preview;
    void shown?.error;
    if (!shown || !card || !anchor) return;
    if (!card.matches(":popover-open")) card.showPopover();
    const at = anchor.getBoundingClientRect();
    card.style.top = `${Math.max(8, Math.min(at.bottom + 4, innerHeight - card.offsetHeight - 8))}px`;
    card.style.left = `${Math.max(8, Math.min(at.left, innerWidth - card.offsetWidth - 8))}px`;
  });

  $effect(() => () => clearTimeout(timer));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && shown && hide(true)} onscrollcapture={(e) => shown && !card?.contains(e.target as Node) && hide(true)} />

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events: the tags inside are links (Enter clicks them too); this only watches them -->
<div
  class="tagged"
  onmouseover={(e) => {
    const a = tagOf(e.target);
    if (a) show(a);
  }}
  onmouseout={(e) => tagOf(e.target) && hide()}
  onfocusin={(e) => {
    const a = tagOf(e.target);
    if (a) show(a);
  }}
  onfocusout={() => hide(true)}
  onclick={openTag}
>
  {@render children()}
</div>

{#if shown}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions: hovering keeps it open; a click only opens a tag link inside (Enter clicks it too) -->
  <div bind:this={card} id="{id}-card" popover="manual" class="preview-card" role="tooltip" onmouseenter={() => clearTimeout(timer)} onmouseleave={() => hide()} onclick={openTag}>
    {#if entry && world}
      <WorldEntryCard {entry} {world} />
    {:else if isWorldTag(shown.kind)}
      <header><h3>{shown.name}</h3><p class="muted">{kindLabel(shown.kind)}</p></header>
    {:else}
      <header>
        <h3>{shown.name}</h3>
        <p class="muted">{[kindLabel(shown.kind), shown.preview?.source].filter(Boolean).join(" · ")}</p>
      </header>
      <div class="preview-body prose">
        {#if shown.error}
          <p class="error">{shown.error}</p>
        {:else if !shown.preview}
          <p class="muted" role="status">{strings.preview.loading}</p>
        {:else}
          {#if shown.preview.facts.length}
            <dl class="facts">
              {#each shown.preview.facts as fact (fact.label)}<dt>{fact.label}</dt><dd>{fact.value}</dd>{/each}
            </dl>
          {/if}
          <!-- Rendered in Rust from the pack's text, with raw HTML, links and images removed. -->
          {@html shown.preview.html}
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  /* Only watches the tags inside: it never changes the layout of what it wraps. */
  .tagged {
    display: contents;
  }

  header {
    padding: var(--space-2) var(--space-4);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  header p {
    margin: 0;
  }

  .muted {
    color: var(--color-text-muted);
  }

  .error {
    color: var(--color-danger);
  }
</style>
