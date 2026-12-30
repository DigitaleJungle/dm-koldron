<script lang="ts">
  // The popup under the global search with an addon's page (its manifest's `search.entry`), as high as the page asks
  // (`ui.setHeight`) up to a limit (--popup-max-height, and the window's bottom). Here and not in the search bar, as each screen has its own
  // bar and a frame that moves loads again. Everything in it is the page's own.
  import { goto } from "$app/navigation";
  import { addons, campaignScreenShown } from "$lib/stores/addons.svelte";
  import { closePopup, popup, popupId, setBadge } from "$lib/stores/addonPopup.svelte";
  import { campaignPacksOff, campaigns, libraryHome } from "$lib/stores/campaigns.svelte";
  import { theme } from "$lib/stores/theme.svelte";
  import { hitAddress, searchAddress } from "$lib/views/search/search";
  import AddonFrame from "./AddonFrame.svelte";
  import type { EntryPlace } from "./addonBridge";

  const pages = $derived(addons.list.filter((a) => a.search?.entry && popup.loaded.includes(a.id)));
  const heights = $state<Record<string, number>>({});
  let place = $state({ left: 0, top: 0, width: 0 });

  $effect(() => {
    const { open, anchor } = popup;
    if (!open || !anchor) return;
    const follow = () => {
      const { left, bottom, width } = anchor.getBoundingClientRect();
      place = { left, top: bottom, width };
    };
    follow();
    const size = new ResizeObserver(follow);
    size.observe(anchor);
    addEventListener("resize", follow);
    addEventListener("scroll", follow, true);
    return () => {
      size.disconnect();
      removeEventListener("resize", follow);
      removeEventListener("scroll", follow, true);
    };
  });

  /** A click or the focus somewhere else in the window closes it. */
  function elsewhere(event: Event) {
    const target = event.target as Node;
    if (!popup.open || popup.anchor?.contains(target) || document.getElementById(popupId(popup.open))?.contains(target)) return;
    closePopup();
  }

  /** The page's `ui.close`: the field gets the focus back first, as that alone would show the popup again. */
  function close(addon: string) {
    if (popup.open !== addon) return;
    popup.anchor?.querySelector("input")?.focus();
    closePopup();
  }

  /** Checked before the popup closes, so its page can say what's wrong. */
  async function openEntry(place: EntryPlace) {
    const { kind, pack, campaign } = place;
    if (campaign && !campaigns.list?.campaigns.some((c) => c.id === campaign)) throw new Error("That campaign isn't active.");
    if (kind.startsWith("addon:")) {
      const target = addons.list.find((a) => a.id === pack);
      const shown = target && ((campaign && campaignScreenShown(target, campaign)) || (target.library && target.libraryVisible));
      if (!shown) throw new Error(`${target?.name ?? pack} has no screen to open this in.`);
    }
    closePopup();
    await goto(hitAddress({ ...place, source: "", name: "", chapterName: null, detail: null }, libraryHome()));
  }

  function openSearch(text: string) {
    closePopup();
    return goto(searchAddress(text, campaigns.scope ?? undefined));
  }
</script>

<svelte:document onpointerdowncapture={elsewhere} onfocusin={elsewhere} />

{#each pages as addon (addon.id)}
  {@const shown = popup.open === addon.id && heights[addon.id] > 0}
  <section
    id={popupId(addon.id)}
    aria-label={addon.search!.label}
    class="addon-popup"
    class:shown
    inert={!shown}
    style:--left="{place.left}px"
    style:--top="{place.top}px"
    style:--field="{place.width}px"
  >
    <AddonFrame
      {addon}
      entry={addon.search!.entry!}
      context={{ theme: theme.shown, campaign: campaigns.scope, packsOff: campaignPacksOff(), ask: popup.asked[addon.id] ?? null }}
      onopenentry={openEntry}
      onopensearch={openSearch}
      onbadge={() => setBadge(addon.id)}
      onclose={() => close(addon.id)}
      onheight={(px) => (heights[addon.id] = px)}
    />
  </section>
{/each}

<style>
  section {
    --width: max(var(--field), var(--popup-min-width));
    position: fixed;
    z-index: var(--z-menu);
    top: calc(var(--top) + var(--space-1));
    left: max(var(--space-2), min(var(--left), 100vw - var(--width) - var(--space-2)));
    width: var(--width);
    overflow: hidden;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    box-shadow: var(--shadow-drawer);
    /* Not display: none or visibility: hidden: the webview then pauses the page, which never says how high it is. */
    opacity: 0;
    pointer-events: none;
  }

  .shown {
    opacity: 1;
    pointer-events: auto;
  }

  /* A click in another page's frame never reaches this window: while the popup shows, it falls through and closes it. */
  :global(body:has(.addon-popup.shown) iframe:not(.addon-popup iframe)) {
    pointer-events: none;
  }

  section :global(iframe) {
    display: block;
    min-height: 1px; /* a frame without a size is paused too */
    max-height: min(var(--popup-max-height), 100vh - var(--top) - var(--space-5));
  }
</style>
