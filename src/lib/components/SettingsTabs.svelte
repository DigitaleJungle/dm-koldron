<script lang="ts">
  // Underlined tabs over part of Settings (Integrations' services, an addon's own tabs). Left/Right, Home and End move
  // between them; only the selected one is in the Tab order. The caller draws each tab's panel with the id
  // `{prefix}-panel-{id}`, labelled by `{prefix}-tab-{id}`.
  let {
    label,
    tabs,
    current,
    prefix,
    onselect,
  }: { label: string; tabs: { id: string; label: string }[]; current: string | null; prefix: string; onselect: (id: string) => void } = $props();

  function onkeydown(event: KeyboardEvent) {
    const n = tabs.length;
    const at = tabs.findIndex((tab) => tab.id === current);
    const to = { ArrowRight: (at + 1) % n, ArrowLeft: (at - 1 + n) % n, Home: 0, End: n - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    onselect(tabs[to].id);
    document.getElementById(`${prefix}-tab-${tabs[to].id}`)?.focus();
  }
</script>

<div class="tabs" role="tablist" aria-label={label}>
  {#each tabs as tab (tab.id)}
    <button
      id="{prefix}-tab-{tab.id}"
      role="tab"
      aria-selected={current === tab.id}
      aria-controls="{prefix}-panel-{tab.id}"
      tabindex={current === tab.id ? 0 : -1}
      onclick={() => onselect(tab.id)}
      {onkeydown}
    >
      {tab.label}
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-6);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  button {
    margin-bottom: calc(-1 * var(--border-width));
    padding: var(--space-2) var(--space-1);
    border: none;
    border-bottom: var(--border-width-thick) solid transparent;
    background: none;
    color: var(--color-text-muted);
    cursor: pointer;
  }

  button:hover {
    color: var(--color-text);
  }

  button[aria-selected="true"] {
    border-bottom-color: var(--color-accent);
    color: var(--color-text);
    font-weight: var(--weight-bold);
  }
</style>
