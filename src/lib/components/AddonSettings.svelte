<script lang="ts">
  import { tick } from "svelte";
  import { slide } from "svelte/transition";
  import { moveMotion } from "$lib/motion";
  import { dev } from "$app/environment";
  import { strings } from "$lib/strings";
  import {
    checkAddonUpdates,
    discardStagedAddon,
    installStagedAddon,
    listAddons,
    restartApp,
    setAddonEnabled,
    skipAddonUpdate,
    stageAddon,
    stageAddonUpdate,
    uninstallAddon,
    type AddonSummary,
    type AddonUpdate,
    type StagedAddon,
  } from "$lib/api/addons";
  import { errorMessage } from "$lib/api/storage";
  import Switch from "$lib/components/Switch.svelte";
  import { addonStatus, restartPending } from "$lib/components/addonStatus";
  import { addons as running } from "$lib/stores/addons.svelte";

  // Settings → Addons: the addons in the data folder, installing one from a .zip, enabling, disabling and
  // uninstalling. Changes wait for the dialog's Save (`save`) or are thrown away (`discard`); `dirty` says there's
  // something to save. Updates are the exception: reviewed at the top and installed at once. Either takes effect after
  // a restart, as addons are read once per run.
  // `unsaved`: the dialog has changes not saved yet, which a restart would lose.
  let { dirty = $bindable(false), unsaved }: { dirty?: boolean; unsaved: boolean } = $props();
  const t = strings.settings.addons;
  let addons = $state<AddonSummary[]>();
  let loadError = $state<string>();
  /** A picked .zip being confirmed. */
  let staged = $state<StagedAddon | null>(null);
  /** Waiting for Save: confirmed installs (still unzipped in the staging folder, one slot per id), switches changed
   *  (id → on), and uninstalls (id → also delete its data). */
  let pendingInstall = $state<StagedAddon[]>([]);
  let pendingEnabled = $state<Record<string, boolean>>({});
  let pendingUninstall = $state<Record<string, boolean>>({});
  $effect(() => {
    dirty = pendingInstall.length + Object.keys(pendingEnabled).length + Object.keys(pendingUninstall).length > 0;
  });
  /** The addon whose uninstall is being confirmed. */
  let removing = $state<string | null>(null);
  let deleteData = $state(false);
  let busy = $state(false);
  let error = $state<string>();
  let confirmButton: HTMLButtonElement | undefined = $state();
  let installButton: HTMLButtonElement | undefined = $state();
  let reviewButton: HTMLButtonElement | undefined = $state();
  let restartButton: HTMLButtonElement | undefined = $state();

  const reload = () =>
    listAddons()
      .then((list) => (addons = list))
      .catch((e) => (loadError = errorMessage(e)));

  $effect(() => void reload());

  /** Newer releases in the addons' GitHub repositories, asked once when the panel opens, quietly; each one is
   *  downloaded and staged right away (its staged addon, or why it couldn't be; none yet while downloading), so the
   *  list can say what it asks for and the review is ready. */
  let offers = $state<AddonUpdate[]>([]);
  let downloads = $state<Record<string, StagedAddon | string>>({});
  /** Settings closed: the downloads still to come don't start. */
  let closed = false;
  $effect(() => {
    // Nothing is staged when the panel opens: what an earlier run left (quit before Save, a locked uninstall) goes
    // first, so it can't throw these downloads away.
    discardStagedAddon()
      .catch(() => {})
      .then(checkAddonUpdates)
      .then(async (list) => {
        offers = list;
        for (const u of list) {
          if (closed) break;
          // shortcut: a .zip picked for the same addon while this downloads loses its staging slot; rare, so not guarded.
          if (staged?.id === u.id || pendingInstall.some((p) => p.id === u.id)) continue;
          await stageAddonUpdate(u.id).then(
            (s) => (downloads[u.id] = s),
            (e) => (downloads[u.id] = t.updateError(errorMessage(e))),
          );
        }
      })
      .catch(() => {});
  });

  // Settings closed: what's unzipped but not installed goes.
  $effect(() => () => {
    closed = true;
    if (staged || pendingInstall.length || Object.keys(downloads).length) discardStagedAddon().catch(() => {});
  });

  const nameOf = (id: string) => addons?.find((a) => a.id === id)?.name ?? id;
  const fromOf = (id: string) => addons?.find((a) => a.id === id)?.version ?? "";
  /** Offered: installed, not uninstalled or about to be, and not replaced by a picked .zip. */
  const shownOffers = $derived(
    offers.filter((u) => {
      const a = addons?.find((x) => x.id === u.id);
      return a && !a.removed && !(u.id in pendingUninstall) && staged?.id !== u.id && !pendingInstall.some((p) => p.id === u.id);
    }),
  );
  const downloaded = (u: AddonUpdate) => {
    const d = downloads[u.id];
    return typeof d === "object" ? d : null;
  };
  const ready = $derived(shownOffers.filter(downloaded));

  /** Reviewing the downloaded updates; `skipped`: the ones unticked (left for now). */
  let reviewing = $state(false);
  let skipped = $state<Record<string, boolean>>({});
  let updating = $state(false);
  const chosen = $derived(ready.filter((u) => !skipped[u.id]));

  async function openReview() {
    skipped = {};
    reviewing = true;
    await tick();
    document.querySelector<HTMLInputElement>("#addon-review input")?.focus();
  }

  async function closeReview() {
    reviewing = false;
    await tick();
    reviewButton?.focus();
  }

  function onReviewKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || !reviewing) return;
    event.preventDefault(); // close the review, not the dialog
    closeReview();
  }

  /** Skip version: not offered again; its download goes. */
  async function skip(u: AddonUpdate) {
    error = undefined;
    updating = true; // one at a time: each rewrites the list of skipped versions
    try {
      await skipAddonUpdate(u.id, u.version);
      offers = offers.filter((o) => o.id !== u.id);
      delete downloads[u.id];
      discardStagedAddon(u.id).catch(() => {});
      if (ready.length === 0) closeReview();
    } catch (e) {
      error = t.skipError(errorMessage(e));
    } finally {
      updating = false;
    }
  }

  /** Installs the ticked updates now (not on Save); they load after a restart. What failed stays offered. */
  async function installUpdates() {
    error = undefined;
    updating = true;
    const failed: string[] = [];
    for (const u of chosen) {
      try {
        await installStagedAddon(u.id);
        offers = offers.filter((o) => o.id !== u.id);
        delete downloads[u.id];
      } catch (e) {
        failed.push(t.updateFailed(nameOf(u.id), errorMessage(e)));
      }
    }
    updating = false;
    if (failed.length) error = failed.join(" ");
    await reload();
    reviewing = false;
    laterPressed = false;
    await tick();
    (restartButton ?? reviewButton ?? installButton)?.focus();
  }

  const permission = (p: string) => {
    const [kind, rest] = [p.slice(0, p.indexOf(":")), p.slice(p.indexOf(":") + 1)];
    if (kind === "net" || kind === "links" || kind === "addons") return t[kind](rest);
    return t.permissions[p] ?? p;
  };
  const enabledOf = (a: AddonSummary) => pendingEnabled[a.id] ?? a.enabled;

  const restartNeeded = $derived(addons?.some(restartPending) ?? false);
  /** Later: the banner goes until something else needs the restart. */
  let laterPressed = $state(false);

  function status(a: AddonSummary): string | null {
    const s = addonStatus(a, { enabled: pendingEnabled, uninstall: pendingUninstall });
    return s === "pendingUpdate" ? t.pendingUpdate(a.version) : s && t[s];
  }

  function toggle(a: AddonSummary, on: boolean) {
    if (on === a.enabled) delete pendingEnabled[a.id];
    else pendingEnabled[a.id] = on;
  }

  /** Back to the row's Uninstall (or Undo) button, or Install when the row has none. */
  async function focusRow(id: string) {
    await tick();
    (document.getElementById(`addon-uninstall-${id}`) ?? installButton)?.focus();
  }

  async function askUninstall(id: string) {
    removing = id;
    deleteData = false;
    await tick();
    document.getElementById(`addon-uninstall-cancel-${id}`)?.focus();
  }

  function cancelUninstall(id: string) {
    removing = null;
    focusRow(id);
  }

  function uninstall(id: string) {
    pendingUninstall[id] = deleteData;
    delete pendingEnabled[id];
    removing = null;
    focusRow(id);
  }

  function undoUninstall(id: string) {
    delete pendingUninstall[id];
    focusRow(id);
  }

  function onUninstallKeydown(event: KeyboardEvent, id: string) {
    if (event.key !== "Escape") return;
    event.preventDefault(); // cancel the uninstall, not the dialog
    cancelUninstall(id);
  }

  /** Install addon…: stages the picked .zip for confirming, in place of any being confirmed. */
  async function pick() {
    error = undefined;
    busy = true;
    try {
      const one = await stageAddon();
      if (one) {
        // It took the staging slot for its id: an install waiting or an update downloaded for that addon is gone.
        if (staged && staged.id !== one.id) discardStagedAddon(staged.id).catch(() => {});
        pendingInstall = pendingInstall.filter((p) => p.id !== one.id);
        offers = offers.filter((o) => o.id !== one.id);
        delete downloads[one.id];
        staged = one;
      }
    } catch (e) {
      error = t.installError(errorMessage(e));
    }
    busy = false;
    if (staged) {
      await tick();
      confirmButton?.focus();
    }
  }

  async function confirm() {
    if (!staged) return;
    const one = staged;
    pendingInstall = [...pendingInstall.filter((p) => p.id !== one.id), one];
    staged = null;
    await tick();
    installButton?.focus();
  }

  async function cancel() {
    const id = staged?.id;
    staged = null;
    await tick();
    installButton?.focus();
    if (id) discardStagedAddon(id).catch(() => {}); // what's left is cleared when Settings → Addons opens
  }

  async function undoInstall(id: string) {
    pendingInstall = pendingInstall.filter((p) => p.id !== id);
    await tick();
    installButton?.focus();
    discardStagedAddon(id).catch(() => {});
  }

  function onConfirmKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault(); // cancel the install, not the dialog
    cancel();
  }

  /** The dialog's Save: uninstalls, then switches, then the installs. Throws what went wrong; what was saved stays
   *  saved, what failed stays waiting. */
  export async function save() {
    if (!dirty) return;
    busy = true;
    error = undefined;
    const failed: string[] = [];
    try {
      for (const [id, withData] of Object.entries(pendingUninstall)) {
        try {
          await uninstallAddon(id, withData);
          delete pendingUninstall[id];
          // Its pages are refused from now on: its tab, panels and background page go at once.
          running.list = running.list.filter((a) => a.id !== id);
        } catch (e) {
          failed.push(t.uninstallError(errorMessage(e)));
        }
      }
      for (const [id, on] of Object.entries(pendingEnabled)) {
        try {
          await setAddonEnabled(id, on);
          delete pendingEnabled[id];
        } catch (e) {
          failed.push(t.changeError(errorMessage(e)));
        }
      }
      for (const p of pendingInstall) {
        try {
          await installStagedAddon(p.id);
          pendingInstall = pendingInstall.filter((q) => q.id !== p.id);
        } catch (e) {
          failed.push(t.installError(errorMessage(e)));
        }
      }
    } finally {
      busy = false;
      laterPressed = false;
      await reload();
    }
    if (failed.length) {
      error = failed.join(" ");
      throw new Error(error);
    }
  }

  /** Discarding the dialog's changes: back to what's saved. */
  export function discard() {
    pendingEnabled = {};
    pendingUninstall = {};
    for (const p of pendingInstall) discardStagedAddon(p.id).catch(() => {});
    pendingInstall = [];
  }
</script>

{#snippet versions(from: string, to: string)}
  <span class="dice versions">{from} → <span class="to">{to}</span></span>
{/snippet}

{#snippet permissionList(list: string[])}
  <ul class="permissions">
    {#each list as p (p)}
      <li>{permission(p)}</li>
    {/each}
  </ul>
{/snippet}

<section>
  {#if staged}
    {@const s = staged}
    <div class="confirm" role="alertdialog" aria-labelledby="addon-install-text" tabindex="-1" onkeydown={onConfirmKeydown}>
      <p id="addon-install-text" class="name">
        {s.replaces === null ? t.confirmInstall(s.name, s.version) : t.confirmUpdate(s.name, s.replaces, s.version)}
      </p>
      {#if s.permissions.length}
        <p>{t.permissionsIntro}</p>
        <ul class="permissions">
          {#each s.permissions as p (p)}
            <li>{permission(p)}{#if s.added.includes(p)} <span class="new">{t.newPermission}</span>{/if}</li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{t.noPermissions}</p>
      {/if}
      <div class="actions">
        <button class="btn small" disabled={busy} onclick={cancel}>{t.cancel}</button>
        <button bind:this={confirmButton} class="btn btn-primary small" disabled={busy} onclick={confirm}>{t.confirm}</button>
      </div>
    </div>
  {:else}
    <div class="top">
      <button bind:this={installButton} class="btn" disabled={busy || updating} onclick={pick}>{t.install}</button>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if restartNeeded && !laterPressed && !reviewing}
    <div class="banner" role="status">
      <i class="ti ti-refresh" aria-hidden="true"></i>
      <p class="name">{t.restartToApply}</p>
      {#if dev}
        <!-- A restart would leave `tauri dev`: it stops the dev server when this process quits, so the new one can't load. -->
        <p class="muted">{t.restartDev}</p>
      {:else}
        <button class="btn small" onclick={() => (laterPressed = true)}>{t.later}</button>
        <button
          bind:this={restartButton}
          class="btn btn-primary small"
          disabled={unsaved}
          aria-describedby={unsaved ? "addon-restart-unsaved" : undefined}
          onclick={() => restartApp()}>{t.restart}</button
        >
      {/if}
    </div>
    {#if unsaved && !dev}<p id="addon-restart-unsaved" class="muted">{t.restartUnsaved}</p>{/if}
  {/if}

  {#if shownOffers.length}
    <div
      id="addon-review"
      class="updates"
      role={reviewing ? "dialog" : "group"}
      aria-labelledby="addon-updates-title"
      tabindex="-1"
      onkeydown={onReviewKeydown}
    >
      <div class="head">
        <h3 id="addon-updates-title">{reviewing ? t.reviewTitle(ready.length) : t.updatesReady(shownOffers.length)}</h3>
        {#if !reviewing}
          <button bind:this={reviewButton} class="btn btn-primary small" disabled={ready.length === 0 || busy} onclick={openReview}>{t.reviewUpdates}</button>
        {/if}
      </div>
      <ul>
        {#each shownOffers as u (u.id)}
          {@const s = downloaded(u)}
          {@const failed = typeof downloads[u.id] === "string" ? (downloads[u.id] as string) : null}
          <li class="offer">
            {#if reviewing && s}
              <label class="pick">
                <input type="checkbox" checked={!skipped[u.id]} disabled={updating} onchange={(e) => (skipped[u.id] = !e.currentTarget.checked)} />
                <span class="name">{s.name}</span>
                {@render versions(s.replaces ?? "", s.version)}
              </label>
            {:else}
              <div class="pick">
                <span class="name">{nameOf(u.id)}</span>
                {@render versions(fromOf(u.id), u.version)}
                {#if failed}
                  <span class="why bad">{failed}</span>
                {:else if !s}
                  <span class="why muted" role="status">{t.downloading}</span>
                {:else if reviewing}
                  <!-- downloaded during the review: the details follow below -->
                {:else if s.added.length}
                  <span class="why warn"><i class="ti ti-alert-triangle" aria-hidden="true"></i>{t.asksNew(s.added.length)}</span>
                {:else}
                  <span class="why ok"><i class="ti ti-check" aria-hidden="true"></i>{t.noNewPermissions}</span>
                {/if}
              </div>
            {/if}
            {#if reviewing && s}
              {@const kept = s.permissions.filter((p) => !s.added.includes(p))}
              <div class="details" transition:slide={moveMotion()}>
                {#if u.notes.trim()}
                  <div>
                    <h4 class="label">{t.whatsNew}</h4>
                    <!-- shortcut: GitHub's Markdown shows as plain text; render it once the app has a Markdown renderer. -->
                    <p class="notes">{u.notes.trim()}</p>
                  </div>
                {/if}
                {#if s.added.length}
                  <div class="asks">
                    <h4><i class="ti ti-alert-triangle" aria-hidden="true"></i>{t.wantsTo(s.name)}</h4>
                    {@render permissionList(s.added)}
                  </div>
                {:else}
                  <p class="ok"><i class="ti ti-check" aria-hidden="true"></i>{t.noNewPermissions}</p>
                {/if}
                {#if kept.length}
                  <details>
                    <summary>{t.alreadyCan}</summary>
                    {@render permissionList(kept)}
                  </details>
                {/if}
                <div><button class="text-btn" disabled={updating} onclick={() => skip(u)}>{t.skipVersion(u.version)}</button></div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
      {#if reviewing}
        <div class="actions" transition:slide={moveMotion()}>
          <button class="btn small" disabled={updating} onclick={closeReview}>{t.cancel}</button>
          <button class="btn btn-primary small" disabled={updating || chosen.length === 0} onclick={installUpdates}>{t.updateCount(chosen.length)}</button>
        </div>
      {/if}
    </div>
  {/if}
</section>

<section>
  {#if loadError}
    <p class="error" role="alert">{t.loadError(loadError)}</p>
  {:else if addons?.length === 0 && !pendingInstall.length}
    <p class="muted">{t.none}</p>
  {:else if addons}
    {#if shownOffers.length || restartNeeded}<h3 class="label">{t.installed}</h3>{/if}
    <ul class="addons">
      {#each addons as addon (addon.id)}
        {@const note = status(addon)}
        {@const uninstalling = addon.id in pendingUninstall}
        {@const switchable = addon.errors.length === 0 && !addon.removed && !uninstalling}
        <li>
          {#if removing === addon.id}
            <div class="confirm danger" role="alertdialog" aria-labelledby="addon-uninstall-text-{addon.id}" tabindex="-1" onkeydown={(e) => onUninstallKeydown(e, addon.id)}>
              <p id="addon-uninstall-text-{addon.id}">{t.confirmUninstall(addon.name)}</p>
              <label class="check">
                <input type="checkbox" bind:checked={deleteData} />
                {t.deleteData}
              </label>
              <div class="actions">
                <button id="addon-uninstall-cancel-{addon.id}" class="btn small" onclick={() => cancelUninstall(addon.id)}>{t.cancel}</button>
                <button class="btn btn-danger small" onclick={() => uninstall(addon.id)}>{t.uninstall}</button>
              </div>
            </div>
          {:else}
            <div class="row">
              <div class="info" class:switchable>
                {#if switchable}
                  <Switch id="addon-{addon.id}" label={addon.name} checked={enabledOf(addon)} disabled={busy} onchange={(on) => toggle(addon, on)} />
                {:else}
                  <p class="name">{addon.name}</p>
                {/if}
                {#if addon.errors.length === 0}
                  <p class="muted">{enabledOf(addon) ? t.details(addon.version, addon.license) : `${t.details(addon.version, addon.license)} · ${t.disabled}`}</p>
                {:else}
                  <p class="invalid">{t.invalid}</p>
                  <ul class="errors">
                    {#each addon.errors as problem, i (i)}
                      <li>{problem}</li>
                    {/each}
                  </ul>
                {/if}
                {#if note}<p class="note">{note}</p>{/if}
              </div>
              {#if uninstalling}
                <button id="addon-uninstall-{addon.id}" class="btn small" disabled={busy} onclick={() => undoUninstall(addon.id)}>{t.undo}</button>
              {:else if !addon.removed}
                <button id="addon-uninstall-{addon.id}" class="icon-btn" aria-label={t.uninstallName(addon.name)} disabled={busy} onclick={() => askUninstall(addon.id)}>
                  <i class="ti ti-trash" aria-hidden="true"></i>
                </button>
              {/if}
            </div>
          {/if}
        </li>
      {/each}
      {#each pendingInstall as p (p.id)}
        <li>
          <div class="row">
            <div class="info">
              <p class="name">{p.name}</p>
              <p class="muted">{p.version}</p>
              <p class="note">{p.replaces === null ? t.onSaveInstall : t.onSaveUpdate}</p>
            </div>
            <button class="btn small" disabled={busy} onclick={() => undoInstall(p.id)}>{t.undo}</button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  p {
    font-size: var(--text-sm);
    line-height: var(--leading-normal);
    overflow-wrap: anywhere;
  }

  h3 {
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }

  h3.label {
    font: var(--text-label);
  }

  .muted {
    color: var(--color-text-muted);
  }

  ul {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .top {
    display: flex;
    justify-content: flex-end;
  }

  .updates {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .offer {
    display: flex;
    flex-direction: column;
    padding: var(--space-2) 0;
    border-top: var(--border-width) solid var(--color-border);
  }

  .versions {
    color: var(--color-text-muted);
  }

  .to {
    color: var(--color-text);
  }

  .why {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-success);
  }

  .warn {
    color: var(--color-warning);
  }

  .bad {
    color: var(--color-danger);
  }

  .pick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-4);
    min-height: var(--control-height-sm);
    font-size: var(--text-sm);
  }

  .pick .name {
    flex: 1;
  }

  /* Under the name, past the checkbox. */
  .details {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-2) 0 var(--space-1) calc(var(--space-4) + 1rem);
  }

  .notes {
    white-space: pre-line;
  }

  .asks {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: var(--border-width) solid var(--color-warning);
    border-radius: var(--radius-md);
  }

  .asks h4 {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-warning);
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
  }

  summary {
    font-size: var(--text-sm);
    color: var(--color-link);
    cursor: pointer;
  }

  details > .permissions {
    margin-top: var(--space-1);
  }

  .text-btn {
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-link);
    font-size: var(--text-sm);
    text-decoration: underline;
    cursor: pointer;
  }

  .text-btn:disabled {
    color: var(--color-text-muted);
    cursor: default;
  }

  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--color-accent);
    border-radius: var(--radius-md);
  }

  .banner .ti {
    color: var(--color-accent);
  }

  .banner .name {
    flex: 1;
  }

  .addons > li {
    padding: var(--space-3) 0;
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .addons > li:first-child {
    padding-top: 0;
  }

  .row {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  /* Under the switch's label, past the switch. */
  .switchable > p {
    padding-left: calc(2 * var(--control-height-sm) - 2 * var(--space-1) + var(--space-3));
  }

  .note {
    color: var(--color-accent);
  }

  /* A permission the addon it updates didn't have. */
  .new {
    color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }

  .name {
    font-weight: var(--weight-medium);
  }

  .invalid {
    color: var(--color-danger);
    font-weight: var(--weight-medium);
  }

  .errors,
  .permissions {
    gap: var(--space-1);
    padding-left: var(--space-5);
    list-style: disc;
    font-size: var(--text-sm);
  }

  .errors {
    color: var(--color-text-muted);
  }

  .confirm {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface-sunken);
  }

  .confirm.danger {
    border-color: var(--color-danger);
    background: var(--color-danger-soft);
  }

  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  .small {
    min-height: var(--control-height-sm);
    padding: 0 var(--space-3);
  }

  .error {
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-danger-soft);
    color: var(--color-danger);
  }
</style>
