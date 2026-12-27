Authentication architecture
Plugin SDK
Plugin Marketplace & licensing
A real app icon and favicon (`static/favicon.png` is still the old app's; `src-tauri/icons/source.svg` is a placeholder); delete the unused `Square*Logo.png` / `StoreLogo.png`

Plugins:
- Copy images into a new PDF (copy image from the net, CTRL+V into ) (Expansion from local pdf's)
- Character Builder + Print Layout
- Player facing screen management
- AI Integration (tagging pdf's, enhanced search, Session planning etc...)
- Addressable RGB control
- StreamDeck support
- Importing pdf Rule books (AI to import into something usefull?)
- Advanced Encounters (Phases, Lair effects, Multiple notes)
- bruce_k_logan difficulty rules
- Price calculator Inn counter
- Spelling and grammar checker for the notes editor (Harper: offline, English only; names from the campaign and content packs count as known words). First check what the web view's built-in spelling checker already does

**Addons Settings**
Declared addon settings (the app draws an addon's simple settings itself):
- Why: today an addon's Settings panel is its own page in a frame, so each addon draws, checks and saves its own fields, and only the shared stylesheet (`/_koldron/koldron.css`: `.settings-section`, `.settings-card`, `.settings-row`) keeps it looking like the app. A redesign of Settings then means rewriting every addon's page.
- Manifest: a `settings` entry gets `groups` beside (or instead of) `entry`: `[{ "label": "Connection", "fields": [{ "id": "apiKey", "type": "secret", "label": "API key", "help": "…" }, …] }]`. Field types to start with: `switch`, `choice` (`options`; a segmented choice for up to 3, a dropdown above), `number` (`min`, `max`, `unit`), `text` (`maxLength`), `secret` (stored in the keychain, never sent back to the page), `button` (an action, sent to the addon as an event). Each field may have a `default`. Validated in Rust (`src-tauri/src/addons.rs`) like the rest of the manifest; an invalid one makes the addon invalid.
- Mixing standard and custom: `groups` is one ordered list, and each group is either declared (`fields`) or custom (`"entry": "ui/folders.html"`, the addon's own page in a frame, in the group's place). Every group has a `label`, the uppercase title over its card, set by the addon. Settings draws declared groups as cards of rows with the app's own components (`Switch`, `Segmented`, select, number with unit), the same as the core's sections; a custom group gets the same title and its page draws its card with the shared classes (`.settings-card`, `.settings-row`). Several custom groups may share one page: the frame's address carries `?group=<id>` to say which part to draw. A custom page can read the declared values (`settings.get`) and is told when they change, so a custom part can follow a standard one. The old single `entry` stays valid: it's one custom group without a title.
- Saving: the fields' changes join the dialog's dirty state and wait for Save / Discard like the core's own, together with the custom groups' changes (`ui.setUnsaved` / `ui.settingsDone`, as today), so one Save covers both; Save writes them to the addon's storage (`addon-data/<id>/`, under a `settings` key; secrets via `secrets.set`) and sends the addon a `settings-changed` event with the ids that changed. Declared fields need no `ui.setUnsaved` / `ui.settingsDone`.
- Reading: a new call, `settings.get` (no permission: the addon's own values, defaults filled in, secrets left out; `secrets.get` for those).
- Then: move each addon's simple fields (Kolly AI, LegendKeeper, DriveThruRPG, Local PDF's start screen and page-cache limit) to declared groups, keeping their pages only for the rest; document it in `addons/addons.md` and `docs/SPEC.md`.
