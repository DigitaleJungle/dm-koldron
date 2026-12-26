<script lang="ts">
  import {
    addonSettingsGet,
    addonSettingsSave,
    addonSettingsSecrets,
    panelIn,
    type AddonSummary,
    type SettingsField,
    type SettingsGroup,
  } from "$lib/api/addons";
  import { errorMessage } from "$lib/api/storage";
  import { sendToAddon } from "$lib/stores/addonRequests";
  import { registerPanel, unsavedPanels } from "$lib/stores/settingsPanels.svelte";
  import { strings } from "$lib/strings";
  import AddonFrame from "./AddonFrame.svelte";
  import Segmented from "./Segmented.svelte";
  import SettingsTabs from "./SettingsTabs.svelte";
  import Switch from "./Switch.svelte";

  // An addon's part of a Settings section: its page (`entry`, untitled) over its groups, each a titled card, or over its
  // tabs, each with a page (told `?tab=`) and groups of its own (every tab stays loaded, only the chosen one shows). A declared
  // group's fields are drawn here and wait for the dialog's Save like the core's own; a custom group is the addon's
  // page, told which group it draws (`?group=`) and the declared values as they're edited (`{ settings }` in its context).
  let { addon, section, onpackschange }: { addon: AddonSummary; section: string; onpackschange?: () => void } = $props();
  const t = strings.addons.settings;
  const panel = $derived(panelIn(addon, section)!);
  const fields = $derived([...panel.groups, ...panel.tabs.flatMap((tab) => tab.groups)].flatMap((g) => g.fields ?? []));
  // `#` never appears in an id, so a fallback key can't match a declared one.
  const tabs = $derived(panel.tabs.map((tab, i) => ({ ...tab, key: tab.id ?? `#${i}` })));
  let chosenTab = $state<string | null>(null);
  const currentTab = $derived(tabs.some((tab) => tab.key === chosenTab) ? chosenTab : (tabs[0]?.key ?? null));
  const prefix = $derived(`addon-${addon.id}-${section}`);

  let saved = $state<Record<string, unknown>>({});
  let draft = $state<Record<string, unknown>>({});
  /** Secret fields with a secret saved; changes waiting: a typed new secret, or null to remove it. */
  let secretsSaved = $state<string[]>([]);
  let secretDraft = $state<Record<string, string | null>>({});
  let replacing = $state<Record<string, boolean>>({});
  let loadError = $state<string>();

  $effect(() => {
    if (!fields.length) return;
    Promise.all([addonSettingsGet(addon.id), fields.some((f) => f.type === "secret") ? addonSettingsSecrets(addon.id) : []])
      .then(([values, secrets]) => {
        saved = values;
        draft = { ...values };
        secretsSaved = secrets;
      })
      .catch((e) => (loadError = errorMessage(e)));
  });

  const changed = $derived(Object.keys(draft).filter((id) => draft[id] !== saved[id]));
  const secretsChanged = $derived(Object.entries(secretDraft).filter(([, v]) => v !== ""));
  const key = $derived(`${addon.id}:${section}#fields`);
  $effect(() => {
    if (fields.length) unsavedPanels[key] = changed.length + secretsChanged.length > 0;
  });
  $effect(() => {
    if (fields.length) return registerPanel(key, (action) => (action === "save" ? save() : Promise.resolve(discard())));
  });

  const fmt = (n: number | null) => (n === null ? null : n.toLocaleString());

  async function save() {
    for (const id of changed) {
      const f = fields.find((x) => x.id === id);
      const n = draft[id];
      if (f?.type === "number" && (typeof n !== "number" || (f.min !== null && n < f.min) || (f.max !== null && n > f.max)))
        throw new Error(strings.addons.notice(addon.name, t.invalidNumber(f.label, fmt(f.min), fmt(f.max))));
    }
    const values = Object.fromEntries(changed.map((id) => [id, draft[id]]));
    const secrets = Object.fromEntries(secretsChanged);
    try {
      await addonSettingsSave(addon.id, values, secrets);
    } catch (e) {
      throw new Error(strings.addons.notice(addon.name, errorMessage(e)));
    }
    saved = { ...saved, ...values };
    secretsSaved = [...secretsSaved.filter((id) => !(id in secrets)), ...Object.keys(secrets).filter((id) => secrets[id] !== null)];
    secretDraft = {};
    replacing = {};
    sendToAddon(addon.id, { event: "settings-changed", ids: [...Object.keys(values), ...Object.keys(secrets)] });
  }

  function discard() {
    draft = { ...saved };
    secretDraft = {};
    replacing = {};
  }

  const fieldId = (f: SettingsField) => `addon-setting-${addon.id}-${f.id}`;
  const press = (f: SettingsField) => sendToAddon(addon.id, { event: "settings-button", id: f.id });
  /** The declared values as edited, for the custom groups' pages. */
  const context = $derived(fields.length ? { settings: draft } : undefined);
</script>

{#snippet info(f: SettingsField)}
  {#if f.info}
    <span class="info-tip">
      <button type="button" aria-label={t.infoNamed(f.label)} aria-describedby="{fieldId(f)}-info"></button>
      <span id="{fieldId(f)}-info" role="tooltip">{f.info}</span>
    </span>
  {/if}
{/snippet}

{#snippet name(f: SettingsField, labelled = true)}
  <div class="settings-name">
    {#if labelled}<label for={fieldId(f)}>{f.label}</label>{/if}
    {@render info(f)}
    {#if f.help}<p class="settings-help">{f.help}</p>{/if}
  </div>
{/snippet}

{#snippet secret(f: SettingsField)}
  {@const removing = secretDraft[f.id] === null}
  {#if removing}
    <span class="settings-help">{t.secretRemoved}</span>
    <button class="btn small" aria-label={t.keepNamed(f.label)} onclick={() => delete secretDraft[f.id]}>{t.undo}</button>
  {:else if secretsSaved.includes(f.id) && !replacing[f.id]}
    <span class="settings-help">{t.secretSaved}</span>
    <button class="btn small" aria-label={t.replaceNamed(f.label)} onclick={() => (replacing[f.id] = true)}>{t.replace}</button>
    <button class="btn small" aria-label={t.removeNamed(f.label)} onclick={() => (secretDraft[f.id] = null)}>{t.remove}</button>
  {:else}
    <!-- svelte-ignore a11y_autofocus -->
    <input
      id={fieldId(f)}
      class="text-field"
      type="password"
      autocomplete="off"
      spellcheck="false"
      autofocus={replacing[f.id]}
      value={secretDraft[f.id] ?? ""}
      oninput={(e) => (secretDraft[f.id] = e.currentTarget.value.trim())}
    />
    {#if replacing[f.id]}
      <button
        class="btn small"
        onclick={() => {
          delete secretDraft[f.id];
          replacing[f.id] = false;
        }}>{t.cancel}</button
      >
    {/if}
  {/if}
{/snippet}

{#snippet field(f: SettingsField)}
  {#if f.type === "switch"}
    <div class="settings-name">
      <div class="switch-name">
        <Switch id={fieldId(f)} label={f.label} checked={draft[f.id] === true} onchange={(on) => (draft[f.id] = on)} />
        {@render info(f)}
      </div>
      {#if f.help}<p class="settings-help under-switch">{f.help}</p>{/if}
    </div>
  {:else if f.type === "choice" && f.options}
    {#if f.options.length <= 3}
      <div class="settings-name">
        <span>{f.label}</span>
        {@render info(f)}
        {#if f.help}<p class="settings-help">{f.help}</p>{/if}
      </div>
      <Segmented label={f.label} options={f.options} value={String(draft[f.id] ?? "")} onchange={(v) => (draft[f.id] = v)} />
    {:else}
      {@render name(f)}
      <select id={fieldId(f)} value={draft[f.id]} onchange={(e) => (draft[f.id] = e.currentTarget.value)}>
        {#each f.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
      </select>
    {/if}
  {:else if f.type === "number"}
    {@render name(f)}
    <span class="number">
      <input
        id={fieldId(f)}
        class="text-field"
        type="number"
        min={f.min}
        max={f.max}
        value={draft[f.id]}
        oninput={(e) => (draft[f.id] = Number.isNaN(e.currentTarget.valueAsNumber) ? null : e.currentTarget.valueAsNumber)}
      />
      {#if f.unit}<span class="settings-help">{f.unit}</span>{/if}
    </span>
  {:else if f.type === "text"}
    {@render name(f)}
    <input
      id={fieldId(f)}
      class="text-field"
      type="text"
      maxlength={f.maxLength ?? undefined}
      value={draft[f.id]}
      oninput={(e) => (draft[f.id] = e.currentTarget.value)}
    />
  {:else if f.type === "secret"}
    {@render name(f)}
    {@render secret(f)}
  {:else if f.type === "button"}
    {@render name(f, false)}
    <button class="btn small" onclick={() => press(f)}>{f.label}</button>
  {/if}
{/snippet}

{#snippet groups(list: SettingsGroup[], where: string)}
  {#each list as group, i (i)}
    <section class="settings-section" aria-labelledby="{prefix}-{where}-{i}">
      <h3 class="label" id="{prefix}-{where}-{i}">{group.label}</h3>
      {#if group.fields}
        <div class="settings-card">
          {#if loadError}
            <p class="settings-row error" role="alert">{t.loadError(loadError)}</p>
          {:else}
            {#each group.fields as f (f.id)}
              <div class="settings-row">
                {@render field(f)}
              </div>
            {/each}
          {/if}
        </div>
      {:else if group.entry}
        <AddonFrame {addon} entry={group.entry} panel="{section}:{where}:{group.id ?? `#${i}`}" group={group.id} {context} {onpackschange} />
      {/if}
    </section>
  {/each}
{/snippet}

<div class="addon-panel">
  {#if panel.entry}
    <AddonFrame {addon} entry={panel.entry} panel={section} {context} {onpackschange} />
  {/if}
  {#if tabs.length}
    <SettingsTabs label={panel.label ?? addon.name} {prefix} tabs={tabs.map((tab) => ({ id: tab.key, label: tab.label }))} current={currentTab} onselect={(key) => (chosenTab = key)} />
    {#each tabs as tab (tab.key)}
      <div id="{prefix}-panel-{tab.key}" class="addon-panel" role="tabpanel" aria-labelledby="{prefix}-tab-{tab.key}" hidden={currentTab !== tab.key}>
        {#if tab.entry}
          <AddonFrame {addon} entry={tab.entry} panel="{section}@{tab.key}" tab={tab.id} {context} {onpackschange} />
        {/if}
        {@render groups(tab.groups, tab.key)}
      </div>
    {/each}
  {:else}
    {@render groups(panel.groups, "groups")}
  {/if}
</div>

<style>
  .addon-panel[hidden] {
    display: none;
  }

  .addon-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
  }

  label,
  .settings-name > span:not(.info-tip) {
    font-weight: var(--weight-medium);
  }

  .switch-name {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  /* Under the switch's label, past the switch. */
  .under-switch {
    padding-left: calc(2 * var(--control-height-sm) - 2 * var(--space-1) + var(--space-3));
  }

  .number {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .number input {
    width: 7em;
  }

  .small {
    min-height: var(--control-height-sm);
    padding: 0 var(--space-3);
  }

  .error {
    color: var(--color-danger);
  }
</style>
