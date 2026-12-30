<script lang="ts">
  // Around a search field's <input>: at its right end, the button of an addon that searches (AddonSearch). While it's
  // on, the field has the addon's class, and Enter sends the text to the addon instead of what it does otherwise.
  // The global search's text goes to the addon's page in the popup under the field, which the focus shows again.
  // Without such an addon it's just the input. `--field-width` sets its width (else all there is).
  import type { Snippet } from "svelte";
  import { askPopup, closePopup, popup, popupId, showPopup } from "$lib/stores/addonPopup.svelte";
  import type { AddonSearch } from "$lib/stores/addonSearch.svelte";
  import { strings } from "$lib/strings";

  let {
    search,
    text,
    onask = () => void search.ask(text),
    onasked,
    ontoggle,
    quiet = false,
    children,
  }: {
    search: AddonSearch;
    text: string;
    onask?: () => void;
    /** The text went to the addon's popup. */
    onasked?: () => void;
    ontoggle?: (on: boolean) => void;
    /** The screen itself says that it's searching, or what went wrong. */
    quiet?: boolean;
    /** The input, and what goes with it; gets what the addon's button does (on or off). */
    children: Snippet<[toggle: () => void]>;
  } = $props();

  let box: HTMLElement | undefined = $state();
  const addon = $derived(search.addon);
  const popupOpen = $derived(!!box && popup.anchor === box && !!popup.open);
  const badge = $derived(search.popup && !!addon && !!popup.badges[addon.id]);
  const show = () => search.popup && search.on && addon && box && showPopup(addon.id, box);
  $effect(() => {
    const mine = box;
    return () => void (popup.anchor === mine && closePopup()); // the screen it was on is gone
  });

  function onkeydowncapture(event: KeyboardEvent) {
    if (popupOpen && event.target instanceof HTMLInputElement && (event.key === "Escape" || event.key === "ArrowDown")) {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") closePopup();
      else document.getElementById(popupId(popup.open!))?.querySelector("iframe")?.focus();
      return;
    }
    if (event.key !== "Enter" || event.isComposing || !search.on || !text.trim() || !(event.target instanceof HTMLInputElement)) return;
    if (search.answered(text) && !search.error) return; // Enter does what it does in this field
    event.preventDefault();
    event.stopPropagation();
    if (search.popup) {
      askPopup(addon!.id, box!, text);
      onasked?.();
    } else if (!search.asking(text)) onask();
  }

  /** The addon's button: with a dot on it, it shows what's new instead of switching off. */
  function press() {
    if (!search.on || !badge) return toggle();
    box?.querySelector("input")?.focus();
    show(); // the field may have had the focus already
  }

  function toggle() {
    search.on = !search.on;
    ontoggle?.(search.on);
    box?.querySelector("input")?.focus();
    if (search.on) show(); // the field may have had the focus already
    else if (popupOpen) closePopup();
  }
</script>

<!-- An addon's own style (its manifest's `style`) builds on these names: see addons/addons.md. -->
<div class={["search-field", addon && "with-button", search.on && addon?.search?.class]} data-addon={addon?.id}>
  <!-- svelte-ignore a11y_no_static_element_interactions: only listens for Enter from the field in it -->
  <div class="box" bind:this={box} {onkeydowncapture} onfocusin={(e) => e.target instanceof HTMLInputElement && show()}>
    {@render children(toggle)}
    {#if addon?.search}
      <button type="button" class="mode" aria-pressed={search.on} aria-label={badge ? strings.search.unseen(addon.search.label) : addon.search.label} title={addon.search.label} onclick={press}>
        {#if addon.searchIconSvg}
          <!-- As an image: nothing in the file runs. -->
          <img src="data:image/svg+xml,{encodeURIComponent(addon.searchIconSvg)}" alt="" />
        {:else}
          <i class="ti ti-{addon.search.icon}" aria-hidden="true"></i>
        {/if}
        {#if badge}<span class="badge"></span>{/if}
      </button>
    {/if}
  </div>
  {#if !quiet}
    <p class="note" role="status">{search.running ? strings.search.loading : ""}</p>
    {#if search.error}<p class="note error" role="alert">{search.error}</p>{/if}
  {/if}
</div>

<style>
  .search-field {
    flex: 0 1 auto;
    width: var(--field-width, 100%);
    min-width: 0;
  }

  .box {
    position: relative;
  }

  .box > :global(input) {
    width: 100%;
  }

  .with-button > .box > :global(input) {
    padding-right: calc(var(--control-height) + var(--space-1));
  }

  .mode {
    position: absolute;
    top: 50%;
    right: var(--space-1);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--control-height-sm);
    height: var(--control-height-sm);
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--color-text-muted);
    cursor: pointer;
    transform: translateY(-50%);
  }

  .mode:hover {
    background: var(--color-surface-sunken);
  }

  .mode img {
    width: 20px;
    height: 20px;
    filter: grayscale(1);
  }

  .mode:is(:hover, [aria-pressed="true"]) img {
    filter: none;
  }

  .mode[aria-pressed="true"] {
    color: var(--color-accent);
  }

  .badge {
    position: absolute;
    top: 0;
    right: 0;
    width: var(--space-2);
    height: var(--space-2);
    border-radius: 50%;
    background: var(--color-danger);
    box-shadow: 0 0 0 var(--border-width) var(--color-surface);
  }

  /* The class an addon can ask for (its manifest's `search.class`). */
  .search-field:global(.search-accent) > .box > :global(input) {
    border-color: var(--color-accent);
    box-shadow: 0 0 0 var(--border-width) var(--color-accent);
  }

  .search-field:global(.search-accent) > .box > :global(.ti-search) {
    color: var(--color-accent);
  }

  .note {
    margin: 0;
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }

  .note:empty {
    display: none;
  }

  .error {
    color: var(--color-danger);
  }
</style>
