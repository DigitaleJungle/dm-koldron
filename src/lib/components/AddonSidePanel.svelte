<script lang="ts">
  // Addons' panels at the window's right side (their manifest's `panel`), over the screen: the screens lay themselves
  // out by the window's width, so they can't make room for it. Its page hears the campaign worked in, the packs that
  // leaves out, the theme (it stays open while that changes), and the last question sent to it from the global search.
  import { tick } from "svelte";
  import { goto } from "$app/navigation";
  import { addons } from "$lib/stores/addons.svelte";
  import { closePanel, sidePanel } from "$lib/stores/addonSidePanel.svelte";
  import { campaignPacksOff, campaigns, libraryHome } from "$lib/stores/campaigns.svelte";
  import { theme } from "$lib/stores/theme.svelte";
  import { strings } from "$lib/strings";
  import { entryAddress, sectionAddress } from "$lib/views/library/catalog";
  import AddonFrame from "./AddonFrame.svelte";
  import type { EntryPlace } from "./addonBridge";

  const panels = $derived(addons.list.filter((a) => a.panel && sidePanel.loaded.includes(a.id)));

  /** The page puts the focus in its own field when its frame gets it. */
  function focusPage(node: HTMLElement, _open: boolean) {
    const focus = (now: boolean) => now && node.querySelector("iframe")?.focus();
    // The first time, once its page is there to take it (a load event doesn't bubble, so it's caught on its way down).
    node.addEventListener("load", () => focus(!node.hidden), { capture: true, once: true });
    return { update: (open: boolean) => void tick().then(() => focus(open)) }; // once it shows: a hidden frame takes no focus
  }

  const openEntry = ({ kind, pack, index, chapterIndex }: EntryPlace) =>
    goto(kind === "rule-sections" ? sectionAddress(pack, chapterIndex ?? "", index, libraryHome()) : entryAddress(kind, pack, index, libraryHome()));
</script>

{#each panels as addon (addon.id)}
  {@const open = sidePanel.open === addon.id}
  <aside aria-label={addon.panel!.label} hidden={!open} use:focusPage={open}>
    <header>
      <h2>{addon.panel!.label}</h2>
      <button class="icon-btn" aria-label={strings.addons.close} onclick={closePanel}><i class="ti ti-x" aria-hidden="true"></i></button>
    </header>
    <AddonFrame
      {addon}
      entry={addon.panel!.entry}
      context={{ theme: theme.shown, campaign: campaigns.scope, packsOff: campaignPacksOff(), ask: sidePanel.asked[addon.id] ?? null }}
      onopenentry={openEntry}
    />
  </aside>
{/each}

<style>
  aside {
    position: fixed;
    z-index: var(--z-drawer);
    inset: 0 0 0 auto;
    display: flex;
    flex-direction: column;
    width: var(--side-panel-width);
    border-left: var(--border-width) solid var(--color-border);
    background: var(--color-surface);
    box-shadow: var(--shadow-drawer);
  }

  aside[hidden] {
    display: none;
  }

  header {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-3) var(--space-4);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  h2 {
    font-size: var(--text-lg);
  }

  aside :global(iframe) {
    flex: 1;
    min-height: 0;
  }
</style>
