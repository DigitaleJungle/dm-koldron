<script lang="ts" module>
  import { addonSetWorldPicture, type AddonSummary } from "$lib/api/addons";
  import type { Picture } from "$lib/api/campaigns";
  import { addons } from "$lib/stores/addons.svelte";

  const PREFIX = "addon:";
  /** The editor tabs of the addons with a `world` page, after the editor's own. */
  export const addonTabs = () =>
    addons.list.filter((a) => a.world).map((a) => ({
      id: PREFIX + a.id,
      icon: `ti-${a.world!.icon}`,
      label: a.world!.label,
      mask: a.worldIconSvg ? `url("data:image/svg+xml,${encodeURIComponent(a.worldIconSvg)}")` : undefined,
    }));
  /** The addon whose tab `current` is, if it's one. */
  export const tabAddon = (current: string): AddonSummary | undefined =>
    current.startsWith(PREFIX) ? addons.list.find((a) => a.id === current.slice(PREFIX.length) && a.world) : undefined;
</script>

<script lang="ts" generics="T extends { id: string; name: string }">
  // An addon's `world` page in an NPC's or location's editor, filling the tab's panel; it hears which entry it's on, and
  // can store a picture for that entry only (`world.setPicture`), which `onpicture` puts in the editor.
  import { goto } from "$app/navigation";
  import AddonFrame from "$lib/components/AddonFrame.svelte";
  import { campaigns } from "$lib/stores/campaigns.svelte";
  import { campaignScreenAddress } from "$lib/views/search/search";
  import { trackStoring } from "./worldDraft.svelte";

  let {
    addon,
    kind,
    entry,
    onpicture,
  }: {
    addon: AddonSummary;
    kind: "npc" | "location";
    entry: T;
    /** A picture the addon stored for `entry` (the one open when it asked): `slot` as it asked, `name` the file name (for a location's images). */
    onpicture: (entry: T, slot: string, stored: { name: string; picture: Picture }) => Promise<void> | void;
  } = $props();
  const campaign = campaigns.current!.id;

  async function setPicture(c: string, k: string, id: string, slot: string, bytes: Uint8Array) {
    if (c !== campaign || k !== kind || id !== entry.id) throw new Error("world.setPicture works only for the NPC or location open.");
    const target = entry; // another entry may be open once it's stored
    // Tracked as the editor's own Add image is: leaving waits until the picture is in the draft.
    await trackStoring(addonSetWorldPicture(addon.id, c, k, id, slot, bytes).then((stored) => onpicture(target, slot, stored)));
  }
</script>

<div class="addon-tab">
  <AddonFrame
    {addon}
    entry={addon.world!.entry}
    context={{ campaign, kind, id: entry.id, name: entry.name }}
    onopencampaignscreen={(c, state) => goto(campaignScreenAddress(c, addon.id, state))}
    onworldpicture={setPicture}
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
