# Koldron addons

An addon is code that extends DM's Koldron. It runs in a sandboxed frame inside the app and talks to it through a small message API. It can't reach the app's window, your files or the network except through that API, and only as far as the permissions in its manifest allow.

Content packs are not addons (see `packs/packs.md`). An addon can produce packs, for example an importer.

## Installing

In **Settings → Addons**, **Install addon…** and pick the addon's `.zip`: its files at the top of the zip, or the addon's folder zipped (one folder with `addon.json` in it). The app checks it, shows the permissions it asks for, and installs it when you click **Save**; an addon with the same id is replaced, its saved data kept. It loads after a restart (**Restart now**).

Or put the addon's folder in the app's data folder, `addons/<id>/`, and restart the app. The app creates the empty `addons` folder when it starts:

- Windows: `%APPDATA%\be.digitalejungle.koldron\addons\`
- macOS: `~/Library/Application Support/be.digitalejungle.koldron/addons/`

A development build uses `be.digitalejungle.koldron.dev` instead. Settings → Addons lists the addons, and an invalid one with its errors.

Settings → Addons can also disable, enable and uninstall an addon (on **Save**, taking effect after a restart). Uninstalling, or removing the folder by hand, removes the addon. Data it saved (`addon-data/<id>/`, with `storage.*File` files in `files/`) and packs it installed (`packs/<id>/`) stay, unless you tick **Also delete its saved data and secrets** when uninstalling: then its data folder and the secrets it stored with `secrets.set` go too (packs always stay).

## Updates

An addon whose manifest names its `github` repository gets an **Update to X.Y.Z** button in Settings → Addons when that repository's latest release (not a draft or pre-release) is tagged with a newer version (`v1.3.0` or `1.3.0`; three numbers) and has a `.zip` among its files. The app asks GitHub each time Settings → Addons opens; when it can't (offline, GitHub's hourly limit), it shows nothing. **Update** downloads the release's first `.zip` and goes on as **Install addon…** does: the confirmation (the permissions the installed version didn't have are marked **New**), **Save** and a restart. A `.zip` that holds another addon than the one it updates is refused. With more than one update offered, **Update all** downloads them into one confirmation.

To publish an update: raise `version` in `addon.json`, tag that commit `vX.Y.Z` and publish a GitHub Release with the addon's `.zip`.

## The folder

```
my-importer/
  addon.json        the manifest (required)
  LICENSE.md        shown in Settings → About (or LICENSE, LICENSE.txt)
  ui/settings.html  a page, and whatever scripts, styles and images it loads
```

File names: plain ASCII, no spaces.

## addon.json

```json
{
  "api": 1,
  "id": "my-importer",
  "name": "My importer",
  "version": "1.0.0",
  "license": "MIT",
  "permissions": ["packs:read", "packs:write", "net:api.github.com", "style"],
  "settings": { "section": "rules", "entry": "ui/settings.html" },
  "characters": { "label": "D&D Beyond", "entry": "ui/add.html" },
  "background": "ui/background.html",
  "style": "ui/app.css",
  "library": { "label": "My tab", "entry": "ui/tab.html" },
  "home": { "label": "My widget", "entry": "ui/home.html" },
  "campaign": { "label": "My screen", "icon": "map-2", "entry": "ui/screen.html", "sidebar": true, "visible": true },
  "world": { "label": "My links", "icon": "world", "entry": "ui/world.html" },
  "search": { "label": "Ask my addon", "icon": "sparkles", "class": "search-accent", "entry": "ui/ask.html" },
  "header": [{ "id": "refresh", "label": "Refresh", "icon": "refresh", "screen": "characters" }]
}
```

| Field | |
|---|---|
| `api` | The addon API version it's written for. This app speaks `1`; an addon for another version isn't loaded. |
| `minApp` | Optional. The oldest Koldron version it runs on, three numbers (`1.2.0`, a [SemVer](https://semver.org) version without pre-release or build parts). An older app doesn't load or install it, and Settings → Addons says which version it needs. Apps from before this field refuse a manifest with it (an unknown field makes it invalid), so it holds there too. |
| `id` | Lowercase letters, digits and dashes; the same as the folder name. |
| `name`, `version`, `license` | Required, shown in Settings → Addons. |
| `permissions` | Optional. See below. Unknown permissions make the addon invalid. |
| `settings` | Optional. The addon's panel in a Settings section, `{ section, entry }` (a page), `{ section, groups }` (cards, see Declared settings), `{ section, tabs }` (tabs of cards) or the page over groups or tabs, or a list of them, at most one per section: `rules` (below the pack list), `library` (a Library section) or `integrations` (an Integrations section, for connections to other services). Library and Integrations show only when an addon adds a panel to them. In Library every addon's panel is shown one under another; Integrations shows each panel as a tab named by its optional `label` (at most 40 characters; the addon's name without one), so the panel needs no heading of its own. The addon's `library` page is closed while Settings is open and loads again when it closes. |
| `characters` | Optional. An item labelled `label` (at most 40 characters) in the Characters screen's **Add character** menu, opening the page `entry` in a dialog. Add character is a menu only when an addon adds an item. The same page opens from **Edit link** on the form of a character linked to the addon. `owns`: the fields of the characters it adds that the addon keeps up to date (see below). |
| `background` | Optional. A page that runs hidden for as long as the app is open. |
| `start` | Optional. A page on the Start screen, in a column beside the campaigns (under them in a narrow window). The page sets its own height with `ui.setHeight`; at 0 it's hidden, and the column takes no room until one of its pages is taller than 0. Call `ui.setHeight` once the page has drawn what it shows: until then the frame is 0 tall and out of sight, and the browser doesn't run resize observers in it. From there, `ui.openLibrary` opens the addon's Library tab and `ui.openCampaignScreen` its campaign screen. |
| `preview` | Optional. A page shown in the search screen's preview pane, under the result's name and the app's Open button, for the addon's own search results (`search.setEntries`); without it, the pane shows only those two. Its context says which entry (see Context); the page sets its own height with `ui.setHeight`, and can open the addon's Library tab with `ui.openLibrary` or its campaign screen with `ui.openCampaignScreen`. |
| `library` | Optional. A tab labelled `label` (at most 40 characters) in the app-wide Library, after Catalog unless reordered in Settings → UI, showing the page `entry` across the whole pane (not inside a campaign's Library). The page scrolls itself; keep its bottom-left corner clear, where the Settings gear sits. With `"sidebar": true` the page has a side column: the Library's header then shows a button to hide or show it (remembered per addon on this device), and the page hears which in its context. The addon can hide and show the tab (`library.setVisible`); a hidden tab isn't in the tab bar, and an address to it shows the first tab. |
| `campaign` | Optional. A screen in every campaign's sidebar, labelled `label` (at most 40 characters) with the icon `icon`: a [Tabler icon](https://tabler.io/icons) name, e.g. `map-2`, or an `.svg` file in the addon folder (at most 16 KB, e.g. `ui/mark.svg`), drawn as a mask in the text colour like the app's icons, so only its shape counts (anything else in the file is ignored, and nothing in it runs), after the app's own screens until moved (the sidebar's grip moves it, like the others). Its page `entry` fills the screen below the campaign header and scrolls itself; it hears the campaign in its context. With `"sidebar": true` the page has a side column: the campaign header then shows a button to hide or show it (remembered per addon on this device), and the page hears which in its context. The page is closed while Settings is open and loads again when it closes. The addon can hide and show it per campaign (`campaign.setVisible`); `"visible": false` hides it in every campaign until the addon shows it there. Hidden, or without the addon, the item is gone and its address shows the campaign's Home. |
| `home` | Optional. A widget on every campaign's Home, showing the page `entry`. `label` (at most 40 characters) is its name for screen readers and in **Add widget**. It moves, resizes and comes off Home like the app's own widgets (one column wide at first). The page sets its own height with `ui.setHeight`, hears which campaign and its width in its context, and can open the addon's Library tab with `ui.openLibrary` or its campaign screen with `ui.openCampaignScreen`. |
| `world` | Optional. A tab in the editor of a campaign's NPCs and locations (on the Sessions overview, in Manage locations and Manage NPCs), after the editor's own tabs, with the icon `icon` (a [Tabler icon](https://tabler.io/icons) name, e.g. `world`, or an `.svg` file in the addon folder, as for `campaign`) and `label` (at most 40 characters) as its name for screen readers. Its page `entry` fills the tab's panel and hears the NPC or location in its context; it can open the addon's campaign screen with `ui.openCampaignScreen`. Whatever the addon keeps about an entry it keeps itself (`storage.*`); the app stores nothing for it. |
| `search` | Optional; needs a `background` page. A button at the right end of the app's search fields, shown while the addon says so (`search.setVisible`), one addon's at a time. `label` (at most 40 characters) is its name, and the global search bar's placeholder while the button is on. `icon`: a [Tabler icon](https://tabler.io/icons) name or an `.svg` file in the addon folder (at most 16 KB), shown in its own colours while the button is on and in grey while it's off. `class` (optional; letters, digits, `-` and `_`): a CSS class put on the search field while the button is on. The app has `search-accent` (a border in the accent colour, green); for a look of the addon's own, name a class of its own and style it with `style`. While it's on, Enter sends the text to the addon's background page and the field's list shows what it answers (see Answering a search). `entry` (optional): the addon's page in a popup under the global search, which gets what's typed there; without it, the global search doesn't have the button (see A page under the global search). |
| `header` | Optional; needs a `background` page. A list of small icon buttons in the campaign header, right of the search bar, each on one screen: `screen` is `home`, `characters`, `encounters` or `sessions` (the screen itself, not an encounter or session opened from it). `label` (at most 40 characters) is its name, `icon` a [Tabler icon](https://tabler.io/icons) name, `id` (letters, digits, `-` and `_`) tells the addon's buttons apart. See Answering a header button. Apps older than this field refuse a manifest with it. |
| `style` | Optional; needs the permission `style`. A `.css` file in the addon folder, at most 64 KB, for the app's own window (see Styling the app). Apps older than this field refuse a manifest with it. |
| `github` | Optional. The addon's GitHub repository, `https://github.com/<owner>/<repo>`, for updates (see Updates); `version` is then three numbers (`1.2.0`). Apps older than 1.1.0 refuse a manifest with this field. |

### Answering a search

With the addon's `search` button on, Enter in a search field sends its background page a request, as `addons.request` does but from the app: `{ koldron: 1, event: "request", from: null, id, message }`. Answer with `addons.respond`; an error is shown at the field. `message` is one of:

- `{ type: "search", question, kinds, packsOff }`: a field over pack content. `kinds` are those it searches (e.g. one Catalog category, or `rule-sections`), `packsOff` the packs the open campaign leaves out. Answer with results of `search.query`, best first. Other kinds and packs are dropped.
- `{ type: "search", question, items }`: a campaign's own list (with `search:campaign`), `items` being `[{ id, name, text }]`. Answer with a list of the ids that fit.

A list keeps its own order and filters; the answer only narrows it. The app keeps each field's last answer until it closes, so Back shows it again without asking.

### A page under the global search

The global search has the button only for an addon with a page for it (`search.entry`). Enter there gives that page the text (`ask` in its context) instead of sending a request, and shows it in a popup under the field. The app gives only the empty popup: everything in it, its text, loading and errors too, is the page's.

- The popup is as high as the page asks with `ui.setHeight`, and doesn't show before that or at 0. It takes at most 60% of the window's height, 600 px, and ends above the window's bottom, so the page can be lower than it asked: let it scroll.
- The page loads when the focus first comes in the field with the button on (`ask` is then null) and then stays loaded, also while the popup is closed, until the app closes. While it's closed the page still has its width, so it can measure itself; call `ui.setHeight` when the content changes, as a `ResizeObserver` may be held back then.
- A click or the focus elsewhere and Escape in the field close it; the focus in the field shows it again. Arrow down in the field gives the page's frame the focus. Escape in the page is the page's to handle: `ui.close` closes the popup and gives the field the focus back.
- `ui.openEntry` closes the popup and opens a Library entry, a campaign's character, encounter or session, or a place in another addon; `ui.openSearch` closes it and opens the search screen with a text.
- When something is ready while the popup may be closed (an answer that took a while), call `ui.setBadge`: a dot on the addon's button says so.

### Answering a header button

Pressing a `header` button sends the background page a request from the app: `{ koldron: 1, event: "request", from: null, id, message }` with `message` `{ type: "header", button, campaign }`, the button's id and the open campaign's. Always answer with `addons.respond`: the button shows it's busy, and can't be pressed again, until then. An error is shown in a notification after the addon's name; the answer itself isn't used (say what went well with `ui.notify`).

### Permissions

| Permission | Allows |
|---|---|
| `packs:read` | `packs.list` |
| `packs:write` | `packs.install`, `packs.remove`, `packs.putImages`, `packs.setProgress` |
| `folders:read` | `folders.list`, `folders.add`, `folders.remove`, `folders.scan`, `folders.read`, `folders.hash`, `folders.reveal` |
| `files:read` | `files.open`, `files.read` |
| `folders:write` | `folders.download` (with `folders:read`, and `net:<host>` for the address) |
| `secrets` | `secrets.get`, `secrets.set`, `secrets.delete` |
| `search` | `search.setEntries` |
| `search:read` | `search.query`, `packs.readEntry` |
| `search:campaign` | The `search` button also in a campaign's own lists (characters, encounters, locations, NPCs). On Enter there, the addon gets the texts of what's in that list. |
| `characters:write` | `characters.list`, `characters.save`, `characters.setPicture` |
| `campaigns:read` | `campaigns.list` |
| `campaign:read` | `campaign.read`: all the DM keeps in the open campaign, secrets included |
| `campaigns:content` | `campaign.read` for every other active campaign too, also when none is open. Ask the DM before you send any of it elsewhere. |
| `homebrew` | `homebrew.openDraft`, `homebrew.fill`, `homebrew.setPicture` |
| `world:write` | `world.setPicture` |
| `auth` | `auth.signIn` (with `links:<host>` for the sign-in address), `auth.cancel` |
| `style` | The manifest's `style`: the addon's CSS in the app's own window |
| `addons:<id>` | `addons.request` to the addon with that id (an addon may always ask itself) |
| `net:<host>` | `net.fetch` to `https://<host>/…`, one permission per host name (no port, no wildcards). Every address is checked, redirects included: up to 5 redirects are followed, each to a host the manifest names (list a download's CDN host too, e.g. for GitHub release files). |
| `links:<host>` | `ui.openExternal` to `https://<host>/…`, one permission per host name, as `net:<host>`. |

Placing the folder is the consent: an addon gets exactly what it declares, and every other call is refused.

## The page

Pages are served from `koldron-addon://localhost/<id>/…` (on Windows `http://koldron-addon.localhost/<id>/…`). They run with an opaque origin, so there's no cookies, `localStorage` or IndexedDB: use `storage.*` instead. Their Content Security Policy allows scripts, styles, images, fonts, workers and `fetch` from the addon's own files only (plus `data:`/`blob:` images and `blob:` workers). There's no other network access: use `net.fetch`.

The page's address ends in `?theme=light` or `?theme=dark`, the app's theme when the page opened. Read it in a plain `<script src>` in the `<head>` (not a module, which runs after the first paint) to show the right theme from the start; `ui.theme` gives the same answer later. It also ends in `&motion=reduce` or `&motion=full`, the app's Settings → Animations (which can differ from the system's reduce-motion): skip animations on `reduce`.

Forms work as usual: listen for `submit` and call `preventDefault()`. A form can't be sent anywhere (the policy has `form-action 'none'`).

Run heavy work (unzipping, converting) in a Web Worker so the app's window stays responsive. Start it as a classic worker from a `blob:` URL (fetch the script and wrap it in a `Blob`): a worker from the addon's own URL, or a module worker (`{ type: "module" }`), is refused in the sandboxed frame.

### Styling the app

The manifest's `style` is a CSS file for the app's own window (the addon's pages have styles of their own, see below). It can style anything in it, from the addon's own button to a whole theme, from the next start of the app until the addon is switched off or uninstalled and the app restarts.

- `:root { --color-accent: … }` changes one of the app's tokens, `:root[data-theme="dark"] .x` styles for the dark theme, `:root[data-motion="reduce"] .x` for reduced motion (switch your animations off there).
- While Settings is open, no addon's style is used, so the addon can be switched off there. Never hide or cover the buttons that open Settings.
- Nothing loads from the network and `@import` is ignored; put pictures in it as `data:` addresses.
- Your rules come after the app's, so they win at the same specificity. Keep to your own parts where you can: other addons style the same window.
- Class names in the app can change with any version, except these: a search field is `.search-field[data-addon="<id>"]` while your button is in it, plus your `search.class` while it's on; in it `.box`, and in that the `input`, the magnifier `.ti-search` (not in every field) and your button `.mode` (`aria-pressed`).

### Styling

The app serves its own look at `/_koldron/koldron.css` (`<link rel="stylesheet" href="/_koldron/koldron.css" />`, before the page's own styles): its colour and size tokens (`var(--color-accent)`, `var(--space-3)`…, light and dark by `<html data-theme>`) and styles for plain HTML, so a settings panel looks like the app's own without styles of its own. Its rules are in a CSS layer (`koldron`), so any rule of the page's own wins over them. Set `data-theme` and `data-motion` on `<html>` from the address (see above).

- A Settings panel: `<div class="settings">` around it all. Sections: `<section>` with an `<h3>`, one under another; `<fieldset>` with a `<legend>` for a group of fields.
- Settings cards, the look of the app's own Settings: `<section class="settings-section">` with an `<h3>` (a small uppercase label) over a `<div class="settings-card">` (or `<ul>`) of `.settings-row` lines, divided by a line: its `.settings-name` (with a `<p class="settings-help">` line under the name) on the left, its control on the right. A list ends in a `.settings-foot` with its add button, `class="text-btn"` (a button that reads as text, `+ Add folder`).
- An (i) after a label, its text shown on hover, focus or click: `<span class="info-tip"><button type="button" aria-label="About the method"></button><span role="tooltip">…</span></span>`. The icon and the look come with it. (A declared field has `info` for this.)
- A field: `<div class="field"><label for="key">API key</label><input id="key" type="password" /><p class="hint">…</p></div>`; `<select>` looks like the app's dropdowns; `.error` for what went wrong, `.row` for controls side by side.
- A switch: `<label><input type="checkbox" role="switch" /> Sync on start</label>`; checkboxes and radios the same way.
- Buttons: `class="btn"`, `btn btn-primary` (one per page), `btn btn-danger`, `btn-small`, `btn-icon` (square, an icon and an `aria-label`). An inline [Tabler icon](https://tabler.io/icons): `<svg class="i" viewBox="0 0 24 24">` with its paths.
- Tabs: `<div role="tablist">` of `<button role="tab" aria-selected="true|false">`, each showing a `<div role="tabpanel">`; switching them (with arrow keys too) is the page's.
- A choice of a few: `<div class="segmented" role="radiogroup">` of `<button role="radio" aria-checked="true|false">`.
- A list of things with buttons on each line: `<ul class="list">`, the name first in each `<li>`.

### Context

The app tells a page where it is with a message (not a call, so there's no answer): `{ koldron: 1, event: "context", context }`. It's sent once the page has loaded and again whenever the context changes.

- Background page: `{ campaign, live, turns, screen }`. `campaign` is the open campaign's id, or null. `live` is true while a running encounter or a running session is shown. `turns` goes up by one each time a running encounter moves to the next or previous turn (it counts from the app's start; only a change means something). `screen` is the path of the screen shown, so a new context arrives every time a screen loads.
- `characters` page: `{ campaign, character }`. `character` is the id of the character whose link is being edited, or null when adding one.
- `home` page: `{ campaign, width }`, the campaign whose Home it's on and the widget's width in columns (1 to 3), sent again when it's resized.
- `preview` page: `{ id, state }`, the entry shown: its `id` and `state` as the addon gave them to `search.setEntries`. Sent again when another of the addon's results is picked; the page stays loaded.
- `start` page: `{ tileHeight, tileTop }`, a campaign tile's height and its top measured from the top of the page's column, in pixels (null when there are no campaigns, or when the column is under them in a narrow window), sent again when they change, so the page can line up with the tiles.
- `world` page: `{ campaign, kind, id, name }`: the campaign, `"npc"` or `"location"`, and the entry's id and name, sent again when another entry opens or the name changes.
- `search` page (`search.entry`): `{ theme, campaign, packsOff, ask }`: `"light"` or `"dark"` (it can change while the page is open), the id of the campaign worked in or null, the ids of the packs that campaign leaves out, and the last text sent from the global search, `{ id, text }` (a new `id` each time) or null. Every change sends all of it again, so act on an `ask` once per `id`.
- `campaign` page: `{ campaign, state }`, the campaign shown and the state the page last moved to with `ui.navigate`, as for a `library` page (`?state=` in the address); with `"sidebar": true` also `sidebarHidden`.
- A custom Settings page (a panel's `entry` or a group's) in a panel with declared fields: `{ settings }`, their values as edited (see Declared settings).
- `library` page: `{ state }`, the state the page last moved to with `ui.navigate` (a string), or null; with `"sidebar": true` also `sidebarHidden` (true or false), set by the header's button: hide or show the side column when it changes; while a Homebrew form the page opened is beside it (`homebrew.openDraft`), also `homebrew: { kind }`. It's in the address (`?tab=<id>&state=…`), so Back and Forward send it again as a new context; the page stays loaded and shows that state.

A Settings panel stays loaded while the Settings dialog is open (hidden while another section is shown) and closes with it; its work then stops. A `packs.install` already sent still finishes (or changes nothing). Keep work short, or save progress with `storage.set` so it can pick up again.

### Saving settings

The Settings dialog has one **Save** for all its sections; **Close** (or the ✕, Escape) with changes not saved asks first (Save, Discard or Keep editing). A panel joins in like this:

- When something on it changes, it calls `ui.setUnsaved(true)` and keeps the change to itself (nothing is saved yet); `ui.setUnsaved(false)` when it's back as saved.
- The app then sends `{ koldron: 1, event: "settings", action, id }`: `action` is `"save"` (keep the changes; start what they lead to, or leave that to another page) or `"discard"` (go back to what's saved, and undo what was already done for the changes, such as a folder given with `folders.add`). It is sent only to a panel that said it has unsaved changes.
- The panel answers with `ui.settingsDone(id, null)` when it's done, or `ui.settingsDone(id, "what went wrong")`; the dialog shows that, after the addon's name, and stays open. A panel that doesn't answer within 2 minutes (10 seconds for a discard) counts as failed.

Actions with a button of their own (scan, delete, export…) stay actions: they happen when pressed. A panel that never calls `ui.setUnsaved` keeps saving its changes itself, at once.

### Declared settings

Simple settings need no page: list them in the panel's `groups` and the app draws, checks and saves them, with its own controls, as its own settings. `groups` is an ordered list of cards, each titled by its `label` (at most 40 characters, a small uppercase title over the card), under the panel's `entry` page if it has one. A group is either declared, with `fields`, or custom, with an `entry`: the addon's own page in the group's place, under its title; it draws its card with the shared classes (`.settings-card`, `.settings-row`) and saves as any panel (Saving settings). Several custom groups can share a page: give each an `id` (1–64 letters, digits, `-`, `_`), sent in the page's address as `&group=<id>`, to say which part to draw.

Tabs are optional: in place of `groups`, a panel can have `tabs`, 2 or more, shown as underlined tabs over the cards (Left/Right, Home and End move between them; every tab stays loaded, only the chosen one shows). Each tab has a `label` (at most 40 characters) and, like a panel, an untitled `entry` page, `groups`, or both (the page over the groups). Tabs can share a page too: give each an `id`, sent as `&tab=<id>`. The panel's own `entry`, if any, stays above the tabs.

```json
"settings": { "section": "library", "tabs": [
  { "label": "General", "entry": "ui/settings.html", "groups": [{ "label": "Start screen", "fields": [{ "id": "startScreen", "type": "switch", "label": "Show Continue reading", "default": true }] }] },
  { "id": "ai", "label": "AI", "groups": [{ "label": "Tags", "fields": [{ "id": "maxTags", "type": "number", "label": "Max tags per PDF", "min": 1, "max": 20, "default": 5 }] }] }
] }
```

```json
"settings": { "section": "integrations", "label": "Service", "groups": [
  { "label": "Connection", "fields": [
    { "id": "apiKey", "type": "secret", "label": "API key", "help": "Under Account → Keys on the service's site." },
    { "id": "region", "type": "choice", "label": "Region", "options": [{ "value": "eu", "label": "Europe" }, { "value": "us", "label": "US" }], "default": "eu" }
  ] },
  { "id": "folders", "label": "Folders", "entry": "ui/settings.html" }
] }
```

Each field has an `id` (1–64 letters, digits, `-`, `_`, unique in the addon), a `type`, a `label` (at most 40 characters), and optionally `help` (a line under the label, at most 300 characters), `info` (text behind an (i) after the label, shown on hover, focus or click, at most 300 characters; a line break stays one) and a `default`:

| `type` | Shown as | Its value |
| --- | --- | --- |
| `switch` | a switch | `true` or `false`; `false` without a default |
| `choice` | `options`, a list of `{ value, label }` (2 or more): side by side for up to 3, a dropdown above | the chosen `value`; the first without a default |
| `number` | a number field, with optional `min`, `max` and `unit` (shown after it, at most 10 characters) | a number in range; 0 (or the nearest in range) without a default |
| `text` | a one-line text field; `maxLength` at most 2,000 (the default) | the text |
| `secret` | a password field; once saved, Replace and Remove. Needs the `secrets` permission. No default. | stored in the system keychain under the field's id: read it with `secrets.get(id)`; never shown again |
| `button` | a button labelled `label` (`help` beside it). No default. | none: pressing it sends every open page of the addon `{ koldron: 1, event: "settings-button", id }` (the field's id), so a background page can act on it |

A field's changes wait for the dialog's **Save**, with the rest of Settings (no `ui.setUnsaved` or `ui.settingsDone` for them). Save stores them in the addon's data folder (`addon-data/<id>/settings.json`, apart from `storage.*`) and sends every open page of the addon `{ koldron: 1, event: "settings-changed", ids }`: the ids of the fields that changed. Read the values with `settings.get`. A custom page in the same panel also hears them as they're edited, before Save: `{ settings }` in its context, the declared values (no secrets), so a custom part can follow a declared one.

A value saved for a field the addon has since changed (a choice it no longer offers, a number out of its new range) reads as the field's default.

## The message API

The page sends calls to its parent window, and each one is answered once:

```js
// call:   { koldron: 1, id, call, args }
// answer: { koldron: 1, id, ok: true, result } or { koldron: 1, id, ok: false, error }
let next = 0;
const waiting = new Map();
addEventListener("message", (event) => {
  if (event.source !== parent || event.data?.koldron !== 1) return;
  if (event.data.event) return; // context, settings, request and settings-changed events aren't answers
  const { id, ok, result, error } = event.data;
  waiting.get(id)?.[ok ? 0 : 1](ok ? result : new Error(error));
  waiting.delete(id);
});
function koldron(call, ...args) {
  return new Promise((resolve, reject) => {
    const id = ++next;
    waiting.set(id, [resolve, reject]);
    parent.postMessage({ koldron: 1, id, call, args }, "*");
  });
}
```

| Call | Arguments | Result |
|---|---|---|
| `packs.list` | | Every pack: `{ id, name, version, license, entries, enabled, installed, homebrew, errors }`. `installed` is false for a pack bundled with the app; `homebrew` is true for a book of the Homebrew tab. |
| `packs.readEntry` | kind, pack, index (of a `search.query` result) | `{ pack, source, entry, related }`: the whole entry as its pack has it, and what belongs to it (a class's levels and features, a species' traits). Only from packs that are switched on. |
| `packs.install` | `{ manifest, files, images?, license? }` | The installed pack, as in `packs.list`. |
| `packs.remove` | pack id | `null`. Only a pack this addon installed. Its kept images (`images/<pack>/`) go too, unless a bundled pack with that id comes back. |
| `packs.putImages` | pack id, a list of `{ path, bytes }` (`bytes` an `ArrayBuffer`) | `null`. Keeps the images for a pack this addon installed with `packs.install`, where the app keeps a pack's images. An entry whose `image` is one of those paths (with or without a leading `/`) shows it, without **Enable images**, as long as the pack has no `images.json`. `path`: relative, plain ASCII, no `..`, ending in `.png`, `.jpg`, `.jpeg` or `.webp` (lowercase). At most 100 images and 100 MB per call, 20 MB each; an image with the same path is replaced. Installing the pack again keeps them. |
| `packs.setProgress` | pack id, `{ name, fraction, text }` or `null` | `null`. Shows the addon's work on a pack in its Settings → Rules row: a bar (`fraction` 0–1, or `null` for a moving one) and `text`, in place of its version, entries and license. For a pack not installed yet (its first import), a row with `name` shows until it's installed or cleared. Only for a pack this addon installed, or one that isn't installed. `null` clears it; it also clears when the page that set it closes. Name and text: at most 100 characters. |
| `net.fetch` | `https://` URL, optional `{ method, headers, body, errors }` | The body as an `ArrayBuffer` (at most 200 MB). Redirects are followed to `https://` addresses on its `net:` hosts only (a POST is resent as a POST, with its body, after a 307/308, as a GET after other redirects). `method` is `"GET"` (the default) or `"POST"`; `body` (POST only) is a string (sent as UTF-8) or an `ArrayBuffer`, at most 50 MB; set its `Content-Type` in `headers`. `headers` is an object of names and values (at most 20; not `Host`, `Cookie` or the connection's own). An error status is an error that names it (e.g. `… http status: 401`); with `errors: "return"` every status is an answer instead, `{ status, body }` (`body` an `ArrayBuffer`). A request takes at most 5 minutes, sending and reading included. Messages leave out the address's query. |
| `files.pickFile` | optional list of extensions, e.g. `["zip"]` | The file the user picked, as an `ArrayBuffer`, or `null` if they cancelled (at most 200 MB). |
| `files.open` | optional list of extensions, e.g. `["gz"]` | The files the user picked (several at once): `[{ id, name, size }]`, or `null` if they cancelled. The addon reads them with `files.read` until the app closes. |
| `files.read` | file id from `files.open`, offset, length | Those bytes of the file as an `ArrayBuffer` (fewer at its end; at most 16 MB per call). |
| `files.saveFile` | suggested file name, the file as an `ArrayBuffer` | `true`, or `false` if the user cancelled. The user picks where in the system dialog. |
| `folders.list` | | The folders the user gave the addon: `[{ id, name }]`. |
| `folders.add` | | The folder the user picked, `{ id, name }`, or `null` if they cancelled. The addon may read it from then on. |
| `folders.remove` | folder id | `null`. The addon can't read it any more; its files are never touched. |
| `folders.scan` | folder id | `[{ path, size, modified }]` for every file in the folder and its subfolders (`modified` in ms). |
| `folders.read` | folder id, path, offset, length | Those bytes of the file as an `ArrayBuffer` (fewer at its end; at most 16 MB per call). |
| `folders.hash` | folder id, path | The file's MD5 checksum, lowercase hex. |
| `folders.download` | folder id, path, `https://` URL | The downloaded file's MD5. Downloads the URL (a `net:<host>`; redirects followed to its `net:` hosts only) to that path in the folder (at most 8 GB, 30 minutes), making its folders. It goes to `<path>.download` first and replaces the path only once complete, so a broken download never replaces a good file. A path ending in `.download` is refused, and so is a download of a path another download is still writing. |
| `folders.reveal` | folder id, path | `null`. Shows the file in the system file manager (Explorer, Finder), selected. An error on other systems. |
| `campaign.read` | an active campaign's id, `"characters"`, `"encounters"`, `"sessions"` or `"world"` | What the DM keeps there, as saved but without pictures and their paths: a list, or for `world` `{ locations, npcs, npcGroups, … }`. The open campaign with `campaign:read`; any other one needs `campaigns:content`. Its fields can change between app versions: read them leniently. |
| `campaigns.list` | | The active campaigns, most recently opened first: `[{ id, name }]`. |
| `homebrew.openDraft` | kind, draft (an object) | `null`. From the `library` page only: opens the Homebrew tab's form for a new entry of that kind, filled with the draft (or a new chapter for kind `rules`), in a pane beside the addon's tab, replacing one open there; it stays while the page moves within its tab (another state), and leaving the tab, its ✕ or Back closes it (asking first when it has changes not saved; Back then goes back as usual). The form's **Book** picks the homebrew book, or makes a new one, until it's saved: it starts at the one last picked, else the first. Once saved it's that entry's form. Nothing is saved until the user saves the form. Kinds: `rules`, `spells`, `monsters`, `classes`, `subclasses`, `species`, `magic-items`, `equipment`, `feats`, `backgrounds`, `conditions`. An entry's draft has the pack schema's fields for its type (`packs/packs.md`); a chapter's is `{ name, desc, sections: [{ name, desc }] }`, texts in Markdown. At most 1 MB as JSON. |
| `homebrew.fill` | fields (an object, as a draft) | `null`. Sends fields into the form this addon has open beside its tab: a field still empty takes the value; a text the new one continues (it starts with it) grows to it; a list gets the items it doesn't have (an item with the same name, or without one the same index, or the same proficiency, is merged the same way); what the user typed stays. An error when no form is open there. At most 1 MB as JSON. |
| `homebrew.setPicture` | the picture as an `ArrayBuffer` (PNG, JPEG, WebP or GIF, at most 20 MB) | `null`. Puts the picture in the Picture of the form this addon has open beside its tab, in place of the one there: kept for its book as PNG (larger than 1024 px: shrunk to that), as the form's own Picture keeps one, and part of the entry once it's saved. An error when no form is open there. |
| `characters.list` | campaign id | The campaign's characters linked to this addon. |
| `characters.save` | campaign id, character | The character as saved. Empty `id`: a new character, linked to this addon. Otherwise it must be one linked to this addon. When creating, the addon sets everything. After that it changes only the fields its manifest `owns`; everything else is the app's. |
| `characters.setPicture` | campaign id, character id, image file as `ArrayBuffer` | The character as saved. Only for a character linked to this addon. |
| `world.setPicture` | campaign id, `"npc"` or `"location"`, entry id, slot, the picture as an `ArrayBuffer` (PNG, JPEG, WebP or GIF, at most 20 MB) | `null`. From the `world` page only, and only for the NPC or location its context names. Slot `"portrait"` (an NPC) replaces its portrait; `"image"` (a location) adds it after its images; `"map"` (a location) replaces its map. Stored as one the DM picks (larger than 2048 px: shrunk to that) and shown in the editor at once. |
| `search.setEntries` | a list of `{ id, name, tags?, summary?, text?, keywords?, state?, campaign? }` | `null`. Replaces what the addon makes findable in global search (at most 50,000 entries and 50 MB of text together; `id` 1–200 characters, `name` at most 500, at most 50 tags of 100, `summary` 2,000, `text` 20,000, `keywords` 2,000, `state` 2,000). The app keeps them, so search finds them from the start, inside campaigns too. An entry is found by its name, then its tags, then its summary and text, and last by its `keywords` (a string of words, never shown; an app older than 1.8.0 refuses a list with them); it shows the addon's name and its tags, its preview the addon's `preview` page, and opening it opens the addon's Library tab at `state` (as `ui.navigate`). An entry with a `campaign` (a campaign's id) belongs to that campaign: it's found like that campaign's characters (inside another campaign only with **Search everything**), opens in the addon's `campaign` screen there at `state` while that screen shows in that campaign, and is left out while the campaign isn't active (deleted or archived). Send them again whenever they change. |
| `search.query` | the words to find (a string of at most 2,000 characters; the first 50 words count), optional limit (1–300, default 20), optional kinds (a list; only these) | The rules, Catalog entries and homebrew of the packs that are switched on that match **any** of the words (each also as the start of a word), best first: `[{ kind, pack, source, index, name, chapterIndex, chapterName, excerpt, … }]`. `kind` is `rule-sections` or a Catalog category (`monsters`, `spells`…), `source` the pack's name, `excerpt` the start of its text (at most 400 characters), with what it is first (a monster's size, type and CR, an item's rarity…). It also finds monsters by their type, traits and actions. Never campaign data (characters…) or what addons make findable. |
| `secrets.get` | name | The secret saved under that name, or `null`. Secrets are kept in the system keychain, apart for each addon, never in a file. A name is 1–64 letters, digits, `-`, `_` or `.`. |
| `secrets.set` | name, the secret (a string of 1–2048 bytes) | `null` |
| `secrets.delete` | name | `null`, also when there's none. |
| `settings.get` | | The addon's declared settings (see Declared settings), `{ id: value }`: as saved, else their defaults. Secrets and buttons are left out (`secrets.get` for a secret). |
| `settings.set` | `{ id: value }` | `null`. Saves declared settings itself, for example to carry over values the addon kept in `storage.*` before declaring them; each must be a value its field takes (no secrets or buttons), or nothing is saved. No `settings-changed` event. |
| `storage.get` | | What `storage.set` saved last, or `null`. |
| `storage.set` | any JSON value (at most 10 MB) | `null` |
| `storage.putFile` | file name, the file as an `ArrayBuffer` (at most 50 MB) | `null`. Keeps it as the addon's own file, replacing one with that name. A name is 1–200 ASCII letters, digits, `.`, `_` and `-`, not starting or ending with `.`; not ending in `.tmp`, and not a Windows device name (`con`, `nul.txt`…). |
| `storage.getFile` | file name | The file as an `ArrayBuffer`, or `null` when there's no such file. |
| `storage.deleteFile` | file name | `null`, also when there's no such file. |
| `storage.listFiles` | | `[{ name, size, modified }]`, the addon's files by name (`modified` in ms). |
| `campaign.setVisible` | campaign id, `true` or `false` | `null`. Shows or hides the addon's campaign screen in that campaign, at once and after a restart. Only for an addon with a `campaign` screen. |
| `search.setVisible` | `true` or `false` | `null`. Shows or hides the addon's `search` button in the app's search fields. Hidden until the addon shows it, each time the app starts. |
| `library.setVisible` | `true` or `false` | `null`. Shows or hides the addon's Library tab, at once and after a restart. Only for an addon with a `library` tab. |
| `ui.setHeight` | pixels | `null`. The frame's height, at most 4000. |
| `ui.theme` | | `"light"` or `"dark"`, the app's current theme. |
| `ui.close` | | `null`. Closes the dialog or the global search's popup the page is in. |
| `ui.notify` | message | `null`. Shows the message (at most 200 characters) as the app's notification, after the addon's name. |
| `ui.navigate` | state (a string of at most 2000 characters, or `null`), optional `replace` | `null`. From the `library` or `campaign` page only: moves the app to that state of the tab as a step Back returns from, or in place of the current one with `replace: true`. The page then gets the new context. |
| `ui.openLibrary` | state (a string of at most 2000 characters, or `null`) | `null`. From the `start`, `preview` and `home` pages only, of an addon with a shown `library` tab: opens that tab at the state (as `ui.navigate` moves it), as a step Back returns from. |
| `ui.openEntry` | what to open | `null`. From the `search` page only: closes its popup and opens one of these, as a step Back returns from. A `search.query` result: that entry in the Library (the open campaign's, inside one). `{ kind, campaign, index }` with `kind` `"characters"`, `"encounters"` or `"sessions"`: that item of an active campaign, `index` being its id (as `campaign.read` gives it). `{ kind: "addon:<id>", campaign, state }`: that addon's campaign screen in the campaign, or without one (`null`, or the screen isn't shown there) its Library tab, at the state (a string of at most 2000 characters, or `null`) as that addon's `ui.navigate` moves it; needs `addons:<id>`, and that addon needs a background page. |
| `ui.setBadge` | | `null`. From the `search` page only: puts a red dot on the addon's button in the global search, on every screen, until its popup shows. Does nothing while the popup shows. With the dot on it, pressing the button shows the popup instead of switching the addon's search off. |
| `ui.openSearch` | the text to search (1–2000 characters) | `null`. From the `search` page only: closes its popup and opens the app's search screen with that text (inside the open campaign, when there is one), as a step Back returns from. The page stays loaded, so what it's doing goes on. |
| `ui.openCampaignScreen` | campaign id, state (a string of at most 2000 characters, or `null`) | `null`. From the `start`, `preview`, `home` and `world` pages only, of an addon with a `campaign` screen shown in that campaign (`campaign.setVisible`): opens that screen in the campaign at the state (as `ui.navigate` moves it), as a step Back returns from. |
| `ui.openExternal` | `https://` address (at most 2000 characters, URL characters only) | `null`. Opens it in the system's browser; its host needs a `links:<host>` permission. Not from the `background` page. |
| `auth.signIn` | `https://` address with `{redirect_uri}` in it | `{ redirectUri, params }`. Sign-in for desktop apps (OAuth, RFC 8252): the app listens on `http://127.0.0.1:<free port>/auth/callback`, puts that address in place of `{redirect_uri}` (URL-encoded), opens the address in the system's browser and waits, at most 5 minutes, for the browser to come back there; it then shows "You can close this tab and go back to DM's Koldron." and answers with that address (`redirectUri`, for the token exchange) and the callback's query (`params`). A newer `auth.signIn` of the addon, or `auth.cancel`, stops a waiting one with an error. PKCE, `state`, the token exchange and checking what comes back are the addon's. Not from the `background` page. |
| `auth.cancel` | | `null`. Stops the addon's waiting `auth.signIn`, if any. |
| `addons.request` | addon id, a message (a JSON value, which may hold `ArrayBuffer`s) | What that addon's background page answers with `addons.respond`, or its error. The background page gets `{ koldron: 1, event: "request", from, id, message }`: `from` is the asking addon's id. Fails when the addon isn't installed (or is disabled or invalid) or has no background page; a request sent before the page has loaded waits for it. At most 50 MB per message and per answer; a request not answered within 10 minutes, or whose page closes first, fails. |
| `addons.respond` | the request's `id`, the answer, optional error message | `null`. From the `background` page only: answers a request sent to this addon, with the answer, or with the error (a string) as the asker's error. |
| `ui.setSidebarButton` | `true` or `false` | `null`. From a `library` or `campaign` page with `"sidebar": true` only: shows or hides the header's sidebar button, for while the page has no side column to show (the button's place stays, so the tabs don't move). Each time the tab opens, the button shows. |
| `ui.setUnsaved` | `true` or `false` | `null`. From a Settings panel only: it has (or no longer has) changes waiting for the dialog's Save (see Saving settings). |
| `ui.settingsDone` | the `settings` event's `id`, `null` or an error message | `null`. From a Settings panel only: it saved or discarded as asked, or couldn't. |

### Owned fields

`characters.owns` lists the fields an addon keeps up to date on the characters it added: any of `name`, `player`, `classes`, `maxHp`, `currentHp`, `tempHp`, `ac`, `initiative`, `passivePerception`, `passiveInsight`, `passiveInvestigation`, `deathSaves`. While the addon is installed, those can't be changed in the app (its form shows them locked; in a running encounter, owned HP, temp HP and death saves follow the character and aren't written back at the end). The others are the app's. Without the addon, the character is an ordinary one; putting the addon back picks it up again. The picture is never owned: both the app and `characters.setPicture` can change it.

A character is `{ id, name, player, classes: [{ name, level }], maxHp, currentHp, tempHp, ac, initiative, passivePerception, passiveInsight, passiveInvestigation, deathSaves: { successes, failures } | null, onHome, linked }`. Stats are whole numbers or null.

The picked file's path is never handed over (`files.open` too: ids only, and only the addon that opened a file can read it). A folder from `folders.add` is known to the addon only by its id and name.

### packs.install

`manifest` is the pack's `pack.json`. `files` holds each data file the manifest names, by that path, as JSON. `images` is its `images.json` and `license` its license text (written as `LICENSE.md`). The pack is validated completely, exactly as one loaded from disk. An invalid pack is refused with its errors, and the pack installed before stays.

The pack is installed as `packs/<id>/` in the data folder, replacing the one this addon installed with that id; a pack another addon installed, or one installed by Update rules, is refused. An installed pack with the id of a bundled pack (e.g. `srd`) is used instead of it. Removing it brings the bundled one back. A bundled pack can't be removed. The app's search and Library pick up the change at once.
