<script lang="ts" module>
  import type { AddonSummary } from "$lib/api/addons";
  import { addons } from "$lib/stores/addons.svelte";

  const PREFIX = "addon:";
  /** The editor tabs of the addons with a `world` page, after the editor's own. */
  export const addonTabs = () =>
    addons.list.filter((a) => a.world).map((a) => ({ id: PREFIX + a.id, icon: `ti-${a.world!.icon}`, label: a.world!.label }));
  /** The addon whose tab `current` is, if it's one. */
  export const tabAddon = (current: string): AddonSummary | undefined =>
    current.startsWith(PREFIX) ? addons.list.find((a) => a.id === current.slice(PREFIX.length) && a.world) : undefined;
</script>

<script lang="ts">
  // An addon's `world` page in an NPC's or location's editor, filling the tab's panel; it hears which entry it's on.
  import { goto } from "$app/navigation";
  import AddonFrame from "$lib/components/AddonFrame.svelte";
  import { campaigns } from "$lib/stores/campaigns.svelte";
  import { campaignScreenAddress } from "$lib/views/search/search";

  let { addon, kind, entry }: { addon: AddonSummary; kind: "npc" | "location"; entry: { id: string; name: string } } = $props();
  const campaign = campaigns.current!.id;
</script>

<div class="addon-tab">
  <AddonFrame
    {addon}
    entry={addon.world!.entry}
    context={{ campaign, kind, id: entry.id, name: entry.name }}
    onopencampaignscreen={(c, state) => goto(campaignScreenAddress(c, addon.id, state))}
  />
</div>

<style>
  .addon-tab {
    flex: 1;
    display: flex;
    min-height: 0;
  }

  .addon-tab :global(iframe) {
    flex: 1;
    height: auto;
  }
</style>
