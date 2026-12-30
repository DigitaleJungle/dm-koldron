<script lang="ts">
  import { addonUrl, type AddonSummary } from "$lib/api/addons";
  import { beside, fillBeside, openBeside } from "$lib/stores/homebrewDraft.svelte";
  import { errorMessage } from "$lib/api/storage";
  import { campaignScreenShown, charactersChanged, setCampaignVisible, setLibraryVisible } from "$lib/stores/addons.svelte";
  import { notify } from "$lib/stores/notifications.svelte";
  import { clearProgressOf, packProgress } from "$lib/stores/packProgress.svelte";
  import { registerPanel, unsavedPanels } from "$lib/stores/settingsPanels.svelte";
  import { strings } from "$lib/strings";
  import { registerBackground, registerFrame } from "$lib/stores/addonRequests";
  import { campaigns } from "$lib/stores/campaigns.svelte";
  import { answer, isCall, type EntryPlace } from "./addonBridge";

  // One page of an addon, in a sandboxed frame: scripts run, but with an opaque origin, so it can't reach this window,
  // Tauri or storage. Forms are allowed only so their submit event fires (without allow-forms the browser drops a
  // submit before the event); the page's own CSP has form-action 'none', so a form can't send anything anywhere. It talks to the app only through postMessage calls, answered by `answer`. `context` is sent to
  // the page once it has loaded and again whenever it changes: `{ koldron: 1, event: "context", context }`.
  let {
    addon,
    entry,
    context,
    hidden = false,
    onpackschange,
    onclose,
    onnavigate,
    onsidebarbutton,
    panel,
    onopenlibrary,
    onopencampaignscreen,
    onworldpicture,
    onopenentry,
    onopensearch,
    onbadge,
    onheight,
    besideHomebrew = false,
    group,
    tab,
  }: {
    addon: AddonSummary;
    entry: string;
    context?: Record<string, unknown>;
    /** A background page: kept out of sight (display: none also keeps it out of the Tab order). */
    hidden?: boolean;
    onpackschange?: () => void;
    onclose?: () => void;
    /** Only the addon's Library tab or campaign screen page: `ui.navigate` moves the app to this state of it. */
    onnavigate?: (state: string | null, replace: boolean) => Promise<void>;
    /** Only a Library tab or campaign screen page with `sidebar`: `ui.setSidebarButton` shows or hides the header's
     * sidebar button. */
    onsidebarbutton?: (shown: boolean) => void;
    /** A Settings panel (its section): its changes wait for the dialog's Save (`ui.setUnsaved`, `ui.settingsDone`). */
    panel?: string;
    /** Only the Start screen, search preview and Home widget pages: `ui.openLibrary` opens the addon's Library tab at a state. */
    onopenlibrary?: (state: string | null) => Promise<void>;
    /** Only the Start screen, search preview, Home widget and world pages: `ui.openCampaignScreen` opens the addon's campaign
     * screen in a campaign at a state. */
    onopencampaignscreen?: (campaign: string, state: string | null) => Promise<void>;
    /** Only the world page: `world.setPicture` stores a picture for the NPC or location open. */
    onworldpicture?: (campaign: string, kind: string, id: string, slot: string, bytes: Uint8Array) => Promise<void>;
    /** Only the global search's popup page: `ui.openEntry` opens a pack entry, a campaign's item or an addon's place. */
    onopenentry?: (entry: EntryPlace) => Promise<void>;
    /** Only the global search's popup page: `ui.openSearch` opens the search screen with a text. */
    onopensearch?: (text: string) => Promise<void>;
    /** Only the global search's popup page: `ui.setBadge` puts a dot on the addon's button until the popup shows. */
    onbadge?: () => void;
    /** Hears the height the page asks for (`ui.setHeight`). */
    onheight?: (px: number) => void;
    /** Only the addon's Library tab page: `homebrew.openDraft` opens the form beside it. */
    besideHomebrew?: boolean;
    /** A custom Settings group's id, sent as `?group=`: which part of a shared page to draw. */
    group?: string | null;
    /** An addon Settings tab's id, sent as `?tab=`: which tab of a shared page to draw. */
    tab?: string | null;
  } = $props();
  let frame: HTMLIFrameElement | undefined = $state();
  // This frame's `packs.setProgress` rows, cleared when it closes (its work stops with it).
  // A call still waiting for Rust's check when the frame closes is ignored, so it can't set a bar nothing clears.
  const progressOwner = Symbol("progress");
  let closed = false;
  $effect(() => () => {
    closed = true;
    clearProgressOf(progressOwner);
  });
  let height = $state<number>();
  let loaded = $state(false);

  // A Settings panel saves or discards when the dialog says so, and answers with `ui.settingsDone`.
  // Saving may check something online; discarding only goes back, so closing never waits long on a stuck page.
  const PANEL_ANSWER_MS = { save: 120_000, discard: 10_000 };
  const panelKey = $derived(panel ? `${addon.id}:${panel}` : null);
  let nextRequest = 0;
  const waiting = new Map<number, { done: () => void; failed: (e: Error) => void }>();
  $effect(() => {
    if (!panelKey) return;
    return registerPanel(panelKey, (action) => {
      const id = ++nextRequest;
      return new Promise<void>((done, failed) => {
        const timer = setTimeout(() => {
          waiting.delete(id);
          failed(new Error(strings.addons.noAnswer(addon.name)));
        }, PANEL_ANSWER_MS[action]);
        const stop = () => clearTimeout(timer);
        waiting.set(id, { done: () => (stop(), done()), failed: (e) => (stop(), failed(e)) });
        frame?.contentWindow?.postMessage({ koldron: 1, event: "settings", action, id }, "*");
      });
    });
  });
  // Also in the page's address (?theme=), so the page can show it before its first paint.
  const theme = () => document.documentElement.dataset.theme ?? "light";
  // Settings → Animations (?motion=reduce|full): the frame only sees the OS's reduce-motion otherwise.
  const motion = () => document.documentElement.dataset.motion ?? "full";

  // A background page takes other addons' requests (`addons.request`) once it has loaded.
  $effect(() => {
    if (hidden && loaded && frame) return registerBackground(addon.id, (event) => frame?.contentWindow?.postMessage(event, "*"));
  });

  // Events to the whole addon (its settings saved, a settings button pressed) reach every page of it.
  $effect(() => {
    if (loaded && frame) return registerFrame(addon.id, (event) => frame?.contentWindow?.postMessage(event, "*"));
  });

  $effect(() => {
    const sent = $state.snapshot(context);
    if (loaded && sent) frame?.contentWindow?.postMessage({ koldron: 1, event: "context", context: sent }, "*");
  });

  function onmessage(event: MessageEvent) {
    // Only this frame's own window: the sender decides which addon's permissions apply, never the message.
    if (!frame || event.source !== frame.contentWindow || !isCall(event.data)) return;
    const { id, call, args } = event.data;
    const reply = (message: object, transfer: Transferable[] = []) =>
      frame?.contentWindow?.postMessage({ koldron: 1, id, ...message }, "*", transfer);
    const host = {
      hidden,
      setHeight: (px: number) => {
        height = px;
        onheight?.(px);
      },
      packsChanged: () => onpackschange?.(),
      packProgress: (pack: string, progress: { name: string; fraction: number | null; text: string } | null) => {
        if (closed) return;
        if (progress) packProgress[pack] = { ...progress, owner: progressOwner };
        else if (packProgress[pack]?.owner === progressOwner) delete packProgress[pack];
      },
      charactersChanged,
      theme,
      close: () => onclose?.(),
      // Always says which addon speaks, so its words can't pass for the app's.
      notify: (message: string) => notify(strings.addons.notice(addon.name, message)),
      navigate: async (state: string | null, replace: boolean) => {
        if (!onnavigate) throw new Error("ui.navigate works only from the addon's Library tab or campaign screen.");
        await onnavigate(state, replace);
      },
      libraryVisible: (visible: boolean) => setLibraryVisible(addon.id, visible),
      campaignVisible: (campaign: string, visible: boolean) => setCampaignVisible(addon.id, campaign, visible),
      sidebarButton: (shown: boolean) => {
        if (!onsidebarbutton) throw new Error("ui.setSidebarButton works only from a Library tab or campaign screen with a sidebar.");
        onsidebarbutton(shown);
      },
      openLibrary: async (state: string | null) => {
        if (!onopenlibrary) throw new Error("ui.openLibrary works only from the Start screen, search preview or Home widget page of an addon with a Library tab.");
        await onopenlibrary(state);
      },
      openCampaignScreen: async (campaign: string, state: string | null) => {
        if (!onopencampaignscreen) throw new Error("ui.openCampaignScreen works only from the Start screen, search preview, Home widget or world page.");
        if (!campaignScreenShown(addon, campaign)) throw new Error(`${addon.name}'s campaign screen isn't shown in that campaign.`);
        await onopencampaignscreen(campaign, state);
      },
      worldPicture: async (campaign: string, kind: string, id: string, slot: string, bytes: Uint8Array) => {
        if (!onworldpicture) throw new Error("world.setPicture works only from the world page.");
        await onworldpicture(campaign, kind, id, slot, bytes);
      },
      openCampaign: () => campaigns.scope,
      openEntry: async (entry: EntryPlace) => {
        if (!onopenentry) throw new Error("ui.openEntry works only from the addon's search page.");
        await onopenentry(entry);
      },
      openSearch: async (text: string) => {
        if (!onopensearch) throw new Error("ui.openSearch works only from the addon's search page.");
        await onopensearch(text);
      },
      setBadge: () => {
        if (!onbadge) throw new Error("ui.setBadge works only from the addon's search page.");
        onbadge();
      },
      openHomebrewBeside: (kind: string, draft: Record<string, unknown>) => {
        if (!besideHomebrew) throw new Error("A homebrew form opens beside the addon's Library tab only.");
        openBeside(addon.id, kind, draft);
      },
      homebrewBeside: () => (beside.open?.addon === addon.id ? { book: beside.open.book, kind: beside.open.kind } : null),
      fillHomebrew: (fields: Record<string, unknown>, replace = false) => fillBeside(addon.id, fields, replace),
      unsaved: (has: boolean) => {
        if (!panelKey) throw new Error("ui.setUnsaved works only from a Settings panel.");
        unsavedPanels[panelKey] = has;
      },
      settingsDone: (request: number, error: string | null) => {
        const pending = waiting.get(request);
        waiting.delete(request);
        if (error === null) pending?.done();
        else pending?.failed(new Error(strings.addons.notice(addon.name, error)));
      },
    };
    answer(addon.id, call, args ?? [], host)
      .then((result) => reply({ ok: true, result }, result instanceof ArrayBuffer ? [result] : []))
      .catch((e) => reply({ ok: false, error: errorMessage(e) }));
  }
</script>

<svelte:window {onmessage} />

<iframe
  bind:this={frame}
  src="{addonUrl(addon.id, entry)}?theme={theme()}&motion={motion()}{group ? `&group=${encodeURIComponent(group)}` : ''}{tab ? `&tab=${encodeURIComponent(tab)}` : ''}"
  title={addon.name}
  sandbox="allow-scripts allow-forms"
  class:hidden
  aria-hidden={hidden || undefined}
  onload={() => (loaded = true)}
  style:height={height === undefined ? undefined : `${height}px`}
></iframe>

<style>
  iframe {
    width: 100%;
    border: none;
    background: transparent;
  }

  .hidden {
    display: none;
  }
</style>
