<script lang="ts">
  // The buttons that open and close addons' side panels, right of the global search. None without such an addon.
  import { addons } from "$lib/stores/addons.svelte";
  import { closePanel, openPanel, sidePanel } from "$lib/stores/addonSidePanel.svelte";
</script>

{#each addons.list.filter((a) => a.panel) as addon (addon.id)}
  {@const open = sidePanel.open === addon.id}
  <button class="icon-btn icon-btn-lg" aria-label={addon.panel!.label} aria-pressed={open} onclick={() => (open ? closePanel() : openPanel(addon.id))}>
    <i class="ti ti-{addon.panel!.icon}" aria-hidden="true"></i>
  </button>
{/each}
