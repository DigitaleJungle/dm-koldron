<script lang="ts">
  import { fade, fly } from "svelte/transition";
  import { dismiss, notification } from "$lib/stores/notifications.svelte";
  import { reduceMotion } from "$lib/stores/theme.svelte";
  import { strings } from "$lib/strings";

  // The single notification popup in the bottom-right corner. Clicking it closes it, and runs its action if it has one.
  const motion = () => ({ y: 16, duration: reduceMotion() ? 0 : 200 });
  // Fades out when dismissed or timed out. A replaced one (a new notification is already set)
  // vanishes at once, so there's never two on screen. Params are read when the outro starts.
  const fadeOut = () => ({ duration: reduceMotion() || notification.current ? 0 : 300 });

  // A popover sits in the browser's top layer, so it shows over an open Settings dialog too.
  const topLayer = (node: HTMLElement) => node.showPopover();
</script>

<!-- The live region always exists, so screen readers hear each new message. -->
<div class="region" role="status" aria-live="polite">
  {#if notification.current}
    {#key notification.current.id}
      {@const action = notification.current.action}
      <button
        class="popup"
        popover="manual"
        use:topLayer
        in:fly={motion()}
        out:fade|global={fadeOut()}
        onclick={() => {
          // Before dismiss: `action` is read from the notification, which dismiss clears.
          const run = action?.run;
          dismiss();
          run?.();
        }}
      >
        <span class="message">
          {notification.current.message}
          {#if action}<span class="action">{action.label}</span>{/if}
        </span>
        {#if !action}
          <i class="ti ti-x" aria-hidden="true"></i>
          <span class="sr-only">{strings.notification.dismiss}</span>
        {/if}
      </button>
    {/key}
  {/if}
</div>

<style>
  .popup {
    position: fixed;
    inset: auto var(--space-4) var(--space-4) auto;
    margin: 0;
    width: min(var(--notification-width), calc(100vw - 2 * var(--space-4)));
    overflow: visible;
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--color-border-strong);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    box-shadow: var(--shadow-drawer);
    color: var(--color-text);
    font-size: var(--text-sm);
    line-height: var(--leading-normal);
    text-align: left;
    cursor: pointer;
  }

  .popup:hover {
    background: var(--color-surface-sunken);
  }

  .message {
    flex: 1;
    min-width: 0;
  }

  .action {
    color: var(--color-accent);
    font-weight: var(--weight-medium);
    text-decoration: underline;
  }

  .ti {
    flex: none;
    font-size: var(--space-4);
    margin-top: calc(var(--space-1) / 2);
    color: var(--color-text-muted);
  }
</style>
