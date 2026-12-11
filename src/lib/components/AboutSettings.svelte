<script lang="ts">
  import { strings } from "$lib/strings";
  import { licenseTexts, type LicenseText } from "$lib/api/about";
  import { listAddons, type AddonSummary } from "$lib/api/addons";
  import { errorMessage } from "$lib/api/storage";
  import { installNewVersion, update } from "$lib/stores/updates.svelte";
  import { version } from "../../../package.json";

  // `unsaved`: Settings has changes not saved; Update restarts the app, which would lose them.
  let { unsaved }: { unsaved: boolean } = $props();

  const t = strings.settings.about;
  let texts = $state<LicenseText[]>();
  let error = $state<string>();
  let addons = $state<AddonSummary[]>([]);

  $effect(() => {
    licenseTexts()
      .then((list) => (texts = list))
      .catch((e) => (error = errorMessage(e)));
    listAddons()
      .then((list) => (addons = list))
      .catch(() => {}); // Settings → Addons shows why; the app's own license texts still show
  });
</script>

<section class="settings-section" aria-labelledby="about-app">
  <h3 id="about-app" class="label">{strings.appName}</h3>
  <div class="settings-card">
    <div class="settings-row">
      <p class="settings-name dice">{t.version(version)}</p>
      {#if update.latest}
        <p>{strings.updateAvailable(update.latest)}</p>
        <button
          class="btn btn-primary"
          disabled={update.installing || unsaved}
          aria-describedby={unsaved ? "about-update-unsaved" : undefined}
          onclick={installNewVersion}
        >
          {update.installing ? t.updating : t.update}
        </button>
      {/if}
    </div>
    {#if update.latest && unsaved}<p id="about-update-unsaved" class="settings-row settings-help">{strings.settings.addons.restartUnsaved}</p>{/if}
    {#if update.installError}
      <p class="settings-row error" role="alert">{t.installError(update.installError)}</p>
    {:else if update.checkError}
      <p class="settings-row settings-help">{t.checkError(update.checkError)}</p>
    {/if}
  </div>
</section>

<section class="settings-section" aria-labelledby="about-licenses">
  <h3 id="about-licenses" class="label">{t.licenses}</h3>
  <dl class="settings-card">
    {#each t.licenseList as item (item.part)}
      <div class="settings-row">
        <dt class="settings-name">{item.part}</dt>
        <dd class="settings-help">{item.license}</dd>
      </div>
    {/each}
  </dl>
</section>

<section class="settings-section" aria-labelledby="about-attributions">
  <h3 id="about-attributions" class="label">{t.attributions}</h3>
  <div class="settings-card">
    <p class="settings-row">{t.srdAttribution}</p>
    <p class="settings-row">{t.srdModified}</p>
    <p class="settings-row">{t.srdApi}</p>
    <p class="settings-row">{t.tabler}</p>
  </div>
</section>

<section class="settings-section" aria-labelledby="about-texts">
  <h3 id="about-texts" class="label">{t.texts}</h3>
  {#if error}
    <p class="error" role="alert">{t.loadError(error)}</p>
  {:else if !texts}
    <p class="settings-help" role="status">{t.loading}</p>
  {:else}
    <div class="settings-card">
      {#each texts as license (license.id)}
        <details>
          <summary>{t.textNames[license.id] ?? license.id}</summary>
          <pre>{license.text}</pre>
        </details>
      {/each}
      {#each addons.filter((a) => a.licenseText) as addon (addon.id)}
        <details>
          <summary>{addon.name}</summary>
          <pre>{addon.licenseText}</pre>
        </details>
      {/each}
    </div>
  {/if}
</section>

<style>
  p {
    font-size: var(--text-sm);
    line-height: var(--leading-normal);
    overflow-wrap: anywhere;
  }

  dl,
  dd {
    margin: 0;
  }

  details {
    padding: 0 var(--space-5);
  }

  summary {
    padding: var(--space-3) 0;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  pre {
    margin: 0 0 var(--space-3);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--color-surface-sunken);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .error {
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-danger-soft);
    color: var(--color-danger);
  }
</style>
