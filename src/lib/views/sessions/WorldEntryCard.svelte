<script lang="ts">
  // What a location or NPC is, in a preview card: the trees' eye card and a tag's hover card in a scene's text.
  import { pictureSrc } from "$lib/api/campaigns";
  import type { Location, Npc, World } from "$lib/api/world";
  import { cleanHtml, isEmpty } from "$lib/components/richtext";
  import "$lib/styles/prose.css";
  import { strings } from "$lib/strings";
  import { ancestors, npcSpecs } from "./sessions";

  let { entry, world }: { entry: Location | Npc; world: World } = $props();

  const w = strings.sessions.world;
  const lf = strings.sessions.locationFields;
  const e = strings.entry;
  const m = strings.sessions.manage;
</script>

{#if "atmosphere" in entry}
  <!-- A location: its first image (or its map) across the top, then what it's like and who's there. -->
  {@const path = ancestors(world.locations, entry.id).map((a) => a.name || m.unnamedLocation)}
  {@const banner = entry.pictures?.[0] ?? entry.map}
  {@const here = entry.npcIds.map((id) => world.npcs.find((n) => n.id === id)).filter((n) => !!n)}
  {#if banner}<img class="banner" src={pictureSrc(banner)} alt="" />{/if}
  <header>
    <h3>{entry.name || m.unnamedLocation}</h3>
    {#if path.length}<p class="muted">{path.join(" › ")}</p>{/if}
  </header>
  <div class="preview-body">
    {#each [[lf.atmosphere, entry.atmosphere], [lf.purpose, entry.purpose]] as [label, text] (label)}
      {#if !isEmpty(text)}
        <section>
          <h4 class="small-label">{label}</h4>
          <div class="prose text-block">{@html cleanHtml(text)}</div>
        </section>
      {/if}
    {/each}
    {#if here.length}
      <p><span class="small-label">{lf.npcs}:</span> {here.map((n) => n.name || m.unnamedNpc).join(", ")}</p>
    {/if}
    {#if isEmpty(entry.atmosphere) && isEmpty(entry.purpose) && !here.length}<p class="muted">{w.nothingYet}</p>{/if}
  </div>
{:else}
  <!-- An NPC: the portrait beside who they are, then their stats, summary and motivation. -->
  {@const path = ancestors([...world.npcGroups, ...world.npcs], entry.id).map((a) => a.name || m.unnamedNpc)}
  {@const stats = [[e.ac, entry.stats.ac], [e.hp, entry.stats.hp], [e.speed, entry.stats.speed], [e.cr, entry.stats.cr]].filter(([, v]) => v.trim())}
  <header class="npc-head">
    {#if entry.portrait}<img class="portrait" src={pictureSrc(entry.portrait)} alt="" />{/if}
    <div>
      <h3>{entry.name || m.unnamedNpc}</h3>
      {#if npcSpecs(entry)}<p>{npcSpecs(entry)}</p>{/if}
      {#if path.length}<p class="muted">{path.join(" › ")}</p>{/if}
    </div>
  </header>
  <div class="preview-body">
    {#if stats.length}
      <p class="stats">
        {#each stats as [label, value], i (label)}{#if i}<span class="dot" aria-hidden="true">·</span>{/if}<span><strong>{label}</strong> {value}</span>{/each}
      </p>
    {/if}
    {#if !isEmpty(entry.summary)}<div class="prose text-block">{@html cleanHtml(entry.summary)}</div>{/if}
    {#if !isEmpty(entry.motivation)}
      <section>
        <h4 class="small-label">{strings.sessions.npcFields.motivation}</h4>
        <div class="prose text-block">{@html cleanHtml(entry.motivation)}</div>
      </section>
    {/if}
    {#if !stats.length && isEmpty(entry.summary) && isEmpty(entry.motivation)}<p class="muted">{w.nothingYet}</p>{/if}
  </div>
{/if}

<style>
  header {
    padding: var(--space-2) var(--space-4);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  header p,
  .preview-body p {
    margin: 0;
  }

  .preview-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .text-block {
    white-space: pre-line;
  }

  /* .prose centres itself at a reading width; in the card it fills the width, from the left. */
  .preview-body .prose {
    max-width: none;
    margin: 0;
    font-size: inherit; /* the card's size, as the rest of it */
  }

  .preview-body section {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  /* A location's picture across the top of the card. */
  .banner {
    display: block;
    width: 100%;
    height: var(--location-thumb-size);
    object-fit: cover;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
  }

  /* An NPC's portrait beside their name. */
  .npc-head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .portrait {
    flex: none;
    width: var(--control-height-xl);
    height: var(--control-height-xl);
    object-fit: cover;
    border-radius: var(--radius-md);
  }

  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-2);
  }

  .dot {
    color: var(--color-text-muted);
  }

  .small-label {
    margin: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
  }

  .muted {
    color: var(--color-text-muted);
  }
</style>
