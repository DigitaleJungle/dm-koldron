<script lang="ts">
  // Addons' buttons in the campaign header (their manifest's `header`), on the screen each is for. Pressing one asks
  // the addon's background page; it's busy until that answers.
  import { page } from "$app/state";
  import { errorMessage } from "$lib/api/storage";
  import { sendRequest } from "$lib/stores/addonRequests";
  import { addons } from "$lib/stores/addons.svelte";
  import { notify } from "$lib/stores/notifications.svelte";
  import { strings } from "$lib/strings";

  let { campaign }: { campaign: string } = $props();

  const base = $derived(`/campaign/${campaign}`);
  const buttons = $derived(
    addons.list.flatMap((addon) =>
      addon.header
        .filter((b) => page.url.pathname === (b.screen === "home" ? base : `${base}/${b.screen}`))
        .map((b) => ({ ...b, addon, key: `${addon.id}/${b.id}` })),
    ),
  );

  let busy = $state<Record<string, boolean>>({});

  async function press({ key, addon, id }: (typeof buttons)[number]) {
    if (busy[key]) return;
    busy[key] = true;
    try {
      await sendRequest(null, addon.id, { type: "header", button: id, campaign });
    } catch (e) {
      notify(strings.addons.notice(addon.name, errorMessage(e)));
    } finally {
      busy[key] = false;
    }
  }
</script>

{#each buttons as b (b.key)}
  <button class="icon-btn" aria-label={b.label} aria-busy={busy[b.key]} aria-disabled={busy[b.key]} onclick={() => press(b)}>
    <i class="ti {busy[b.key] ? 'ti-loader-2' : `ti-${b.icon}`}" class:busy={busy[b.key]} aria-hidden="true"></i>
  </button>
{/each}

<style>
  .busy {
    animation: turn 1s linear infinite;
  }

  :global([data-motion="reduce"]) .busy {
    animation: none;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
</style>
