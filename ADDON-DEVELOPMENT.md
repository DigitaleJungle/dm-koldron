# Addon development

This document tells you how to make an addon for DM's Koldron.

The full reference is `addons/addons.md`. It gives all limits, all arguments and all error conditions. If this document and the reference are different, the reference is correct.

## 1. What an addon is

An addon is a folder of web files (HTML, JavaScript, CSS, images). The app shows the pages of the addon in sandboxed frames.

A page cannot get access to the window of the app, to your files or to the network. To do these tasks, a page sends a message to the app. This message is a "call". The app does the call only if the manifest of the addon declares the related permission.

An addon cannot change the core of the app. It can only add pages in the places that the app gives. These places are "contribution points".

Content packs are not addons. A content pack contains only rules data (see `packs/packs.md`). An addon can make and install content packs.

## 2. The minimum files

### 2.1 The folder

Each addon is one folder. The name of the folder is the `id` of the addon.

```
table-notes/
  addon.json      The manifest. Necessary.
  LICENSE.md      The license text. Recommended.
  ui/tab.html     A page. Necessary for each contribution point that you use.
```

Obey these rules:

- Use only plain ASCII characters in file names. Do not use spaces.
- Put all files that a page loads (scripts, styles, images, fonts) in the addon folder.
- Do not use inline scripts. The Content Security Policy blocks them. Put each script in a `.js` file.

The license file can have the name `LICENSE.md`, `LICENSE` or `LICENSE.txt`. Settings → About shows its text.

### 2.2 The smallest valid manifest

The file `addon.json` must contain these five fields:

```json
{
  "api": 1,
  "id": "table-notes",
  "name": "Table notes",
  "version": "1.0.0",
  "license": "MIT"
}
```

This addon is valid, but it does nothing. To show something, add one or more contribution points (section 2.4).

### 2.3 Top-level fields

| Field | Necessary | Type | Description |
|---|---|---|---|
| `api` | Yes | number | The version of the addon API. Use `1`. The app does not load an addon for a different API version. |
| `minApp` | No | string | The oldest Koldron version your addon runs on, like `"1.2.0"` (three numbers). Set it when you use a feature added in that version: older apps refuse to load or install the addon. |
| `id` | Yes | string | The identifier of the addon. Use only lowercase letters, digits and dashes. It must be the same as the folder name. |
| `name` | Yes | string | The name that Settings → Addons shows. Must not be empty. |
| `version` | Yes | string | The version that Settings → Addons shows. Must not be empty. If you use `github`, use three numbers, for example `1.2.0`. |
| `license` | Yes | string | The license name that Settings → Addons shows, for example `MIT`. Must not be empty. |
| `permissions` | No | list of strings | The calls that the addon can do (section 3.1). An unknown permission makes the addon invalid. |
| `github` | No | string | The repository of the addon, `https://github.com/<owner>/<repo>`. The app uses it to find updates (section 6.3). |
| `settings` | No | object or list | One or more panels in the Settings dialog (section 2.5). |
| `background` | No | string | The path of a page that runs hidden while the app is open. |
| `start` | No | string | The path of a page on the Start screen, next to the campaigns. |
| `preview` | No | string | The path of a page that shows a preview of a search result of the addon. |
| `library` | No | object | A tab in the Library. |
| `campaign` | No | object | A screen in the sidebar of each campaign. |
| `home` | No | object | A widget on the Home screen of each campaign. |
| `world` | No | object | A tab in the editor of NPCs and locations. |
| `characters` | No | object | An item in the **Add character** menu. |

The manifest must not contain other fields. An unknown field makes the addon invalid.

### 2.4 Fields of the contribution points

Each `entry` is the path of an `.html` page in the addon folder, for example `ui/tab.html`. The file must exist.

Each `label` must have 1 to 40 characters.

Each `icon` is one of these:

- The name of a [Tabler icon](https://tabler.io/icons), for example `map-2`. Use only lowercase letters, digits and dashes.
- The path of an `.svg` file in the addon folder, 16 KB or less. The app uses only the shape. It shows the shape in the text color.

**`library`**: a tab in the Library, after the Catalog tab.

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The name of the tab. |
| `entry` | Yes | The page. It fills the pane. |
| `sidebar` | No | `true` if the page has a side column. The header then shows a button that hides or shows that column. Default: `false`. |

**`campaign`**: a screen in the sidebar of each campaign.

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The name of the screen. |
| `icon` | Yes | The icon of the screen. |
| `entry` | Yes | The page. It fills the screen below the campaign header. |
| `sidebar` | No | `true` if the page has a side column, as for `library`. Default: `false`. |
| `visible` | No | `false` hides the screen in all campaigns until the addon shows it (`campaign.setVisible`). Default: `true`. |

**`home`**: a widget on the Home screen of each campaign.

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The name of the widget in **Add widget** and for screen readers. |
| `entry` | Yes | The page. It sets its height with `ui.setHeight`. |

**`world`**: a tab in the editor of an NPC or a location.

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The name of the tab for screen readers. |
| `icon` | Yes | The icon of the tab. |
| `entry` | Yes | The page. It fills the tab. |

**`characters`**: an item in the **Add character** menu. The page opens in a dialog.

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The text of the menu item. |
| `entry` | Yes | The page. |
| `owns` | No | The character fields that the addon keeps up to date. The user cannot change these fields in the app. Permitted values: `name`, `player`, `classes`, `maxHp`, `currentHp`, `tempHp`, `ac`, `initiative`, `passivePerception`, `passiveInsight`, `passiveInvestigation`, `deathSaves`. |

**`background`**, **`start`** and **`preview`** are only a path to a page:

- `background`: the page is hidden. It runs while the app is open. Use it for work that must continue when other pages close, and to answer `addons.request`.
- `start`: the page sets its height with `ui.setHeight`. At height 0, the page is hidden.
- `preview`: the search screen shows the page for the search results that the addon gives (`search.setEntries`).

### 2.5 Fields of a Settings panel

`settings` is one panel, or a list of panels. Each Settings section can have only one panel of the addon.

| Field | Necessary | Description |
|---|---|---|
| `section` | Yes | The Settings section: `rules`, `library` or `integrations`. The Library and Integrations sections show only when an addon adds a panel to them. |
| `label` | No | In Integrations, the name of the tab of the panel. Default: the name of the addon. |
| `entry` | See note | A page of the addon, at the top of the panel. |
| `groups` | See note | A list of groups. Each group is a card with a title (see below). |
| `tabs` | See note | A list of 2 or more tabs. Do not use `groups` together with `tabs`. |

Note: a panel must have an `entry`, `groups` or `tabs`. It can have an `entry` together with `groups` or `tabs`.

**A tab** (in `tabs`):

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The name of the tab. |
| `id` | No | 1 to 64 letters, digits, `-` or `_`. The app adds `&tab=<id>` to the address of the page. Use it when tabs use the same page. |
| `entry` | See note | A page, at the top of the tab. |
| `groups` | See note | A list of groups. |

Note: a tab must have an `entry`, `groups` or the two.

**A group** (in `groups`): one card. A group is "declared" or "custom":

- A declared group has `fields`. The app shows, checks and saves these fields.
- A custom group has an `entry`. Your page shows the content of the card.

| Field | Necessary | Description |
|---|---|---|
| `label` | Yes | The title above the card, in small uppercase letters. |
| `fields` | See note | A list of fields (see below). |
| `entry` | See note | A page. |
| `id` | No | 1 to 64 letters, digits, `-` or `_`. The app adds `&group=<id>` to the address of the page. Use it when groups use the same page. |

Note: a group must have `fields` or an `entry`, not the two.

**A field** (in `fields`):

| Field | Necessary | Description |
|---|---|---|
| `id` | Yes | 1 to 64 letters, digits, `-` or `_`. Each field of the addon must have a different `id`. |
| `type` | Yes | `switch`, `choice`, `number`, `text`, `secret` or `button` (see below). |
| `label` | Yes | The name of the setting. |
| `help` | No | One line of text below the label, 300 characters or less. |
| `info` | No | Text behind an (i) after the label, 300 characters or less. It shows when the user points at the (i), clicks it or moves to it with Tab. |
| `default` | No | The value if the user did not set a value. Not for `secret` and `button`. |
| `options` | For `choice` | A list of 2 or more `{ "value": "...", "label": "..." }`. |
| `min`, `max` | No | For `number`: the lowest and the highest value. |
| `unit` | No | For `number`: a unit after the field, 10 characters or less. |
| `maxLength` | No | For `text`: the maximum length. 2,000 or less. Default: 2,000. |

| `type` | The app shows | The value |
|---|---|---|
| `switch` | A switch. | `true` or `false`. Without a default: `false`. |
| `choice` | Buttons next to each other for 3 options or less. A dropdown for more options. | The `value` of the selected option. Without a default: the first option. |
| `number` | A number field. | A number in the range. Without a default: 0, or the nearest value in the range. |
| `text` | A text field with one line. | The text. |
| `secret` | A password field. After a save, **Replace** and **Remove**. Needs the `secrets` permission. | Kept in the system keychain. Read it with `secrets.get(<id>)`. |
| `button` | A button. | No value. A click sends the event `settings-button` to all open pages of the addon. |

The changes in declared fields wait for **Save** in the Settings dialog. Read the values with `settings.get`.

A custom page must also obey **Save**. Do these steps:

1. When the user changes a value, keep the change in the page. Call `ui.setUnsaved(true)`.
2. Wait for the event `settings`. Its `action` is `"save"` or `"discard"`.
3. Save or discard the changes.
4. Call `ui.settingsDone(id, null)`. If an error occurs, call `ui.settingsDone(id, "<error message>")`.

## 3. The hooks of the app

### 3.1 Permissions

A call that needs a permission fails if the manifest does not declare that permission.

| Permission | Gives access to |
|---|---|
| `packs:read` | `packs.list` |
| `packs:write` | `packs.install`, `packs.remove`, `packs.putImages`, `packs.setProgress` |
| `files:read` | `files.open`, `files.read` |
| `folders:read` | `folders.list`, `folders.add`, `folders.remove`, `folders.scan`, `folders.read`, `folders.hash`, `folders.reveal` |
| `folders:write` | `folders.download` (also needs `folders:read` and `net:<host>`) |
| `secrets` | `secrets.get`, `secrets.set`, `secrets.delete`, and fields of type `secret` |
| `search` | `search.setEntries` |
| `characters:write` | `characters.list`, `characters.save`, `characters.setPicture` |
| `campaigns:read` | `campaigns.list` |
| `homebrew` | `homebrew.openDraft`, `homebrew.fill`, `homebrew.setPicture` |
| `world:write` | `world.setPicture` |
| `auth` | `auth.signIn` (also needs `links:<host>`), `auth.cancel` |
| `addons:<id>` | `addons.request` to the addon with that id |
| `net:<host>` | `net.fetch` to `https://<host>/`. Use one permission for each host. Do not use ports or wildcards. |
| `links:<host>` | `ui.openExternal` to `https://<host>/`. Use one permission for each host. |

The user sees these permissions before installation. Declare only the permissions that the addon uses.

### 3.2 Contribution points

| Manifest field | Place in the app | Notes |
|---|---|---|
| `library` | A tab in the Library | Not in the Library of a campaign. Closed while Settings is open. |
| `campaign` | A screen in each campaign | Closed while Settings is open. |
| `home` | A widget on the Home screen of each campaign | Movable and resizable, as the widgets of the app. |
| `world` | A tab in the editor of an NPC or location | The app does not keep data for this tab. Use `storage.*`. |
| `characters` | An item in **Add character** | Opens in a dialog. Also opens from **Edit link** on a linked character. |
| `start` | The Start screen | Next to the campaigns. |
| `preview` | The search screen | The preview of a search result of the addon. |
| `background` | Hidden | Runs while the app is open. |
| `settings` | Settings → Rules, Library or Integrations | Declared fields and custom pages. |

### 3.3 Events from the app

The app sends events to the page with `postMessage`. Each event is `{ koldron: 1, event: "<name>", ... }`. An event has no answer.

| Event | Sent to | Content |
|---|---|---|
| `context` | All pages | Where the page is. For example, the campaign, the NPC or the state of the tab. The app sends it when the page loads and when the context changes. |
| `settings` | A custom Settings page with changes | `action` (`"save"` or `"discard"`) and `id`. Answer with `ui.settingsDone`. |
| `settings-changed` | All open pages of the addon | `ids`: the declared fields that changed after a save. |
| `settings-button` | All open pages of the addon | `id`: the button field that the user clicked. |
| `request` | The background page | A message from an addon (`addons.request`). Answer with `addons.respond`. |

### 3.4 Calls

The page sends `{ koldron: 1, id, call, args }` to `parent`. The app sends one answer, `{ koldron: 1, id, ok, result }` or `{ koldron: 1, id, ok: false, error }`. Section 4.3 has a helper that does this.

**No permission necessary**

| Call | Function |
|---|---|
| `storage.get`, `storage.set` | Read or write one JSON value of the addon (10 MB or less). |
| `storage.putFile`, `storage.getFile`, `storage.deleteFile`, `storage.listFiles` | Keep files of the addon (50 MB or less each). |
| `settings.get` | Read the declared settings. |
| `settings.set` | Write declared settings, for example to move old values from `storage.*`. |
| `files.pickFile` | The user selects a file. The page gets its content. |
| `files.pickFolder` | The user selects a folder. The page gets the text of its files. |
| `files.saveFile` | The user selects where to save a file that the page gives. |
| `library.setVisible` | Show or hide the Library tab of the addon. |
| `campaign.setVisible` | Show or hide the campaign screen of the addon in one campaign. |
| `ui.setHeight` | Set the height of the frame. |
| `ui.theme` | Get the theme of the app: `"light"` or `"dark"`. |
| `ui.close` | Close the dialog that contains the page. |
| `ui.notify` | Show a short notification. |
| `ui.navigate` | Go to a different state of the Library tab or campaign screen. The Back button returns to the previous state. |
| `ui.openLibrary` | Open the Library tab of the addon. From `start`, `preview` and `home` pages. |
| `ui.openCampaignScreen` | Open the campaign screen of the addon. From `start`, `preview`, `home` and `world` pages. |
| `ui.setSidebarButton` | Show or hide the sidebar button in the header. |
| `ui.setUnsaved`, `ui.settingsDone` | Take part in the **Save** of the Settings dialog. |
| `addons.respond` | Answer a `request` event. From the background page. |

**Permission necessary**

| Call | Permission | Function |
|---|---|---|
| `packs.list` | `packs:read` | Get all content packs. |
| `packs.install` | `packs:write` | Install a content pack. The app validates it fully. |
| `packs.remove` | `packs:write` | Remove a content pack that the addon installed. |
| `packs.putImages` | `packs:write` | Keep images for a content pack that the addon installed. |
| `packs.setProgress` | `packs:write` | Show a progress bar in the row of a content pack in Settings → Rules. |
| `net.fetch` | `net:<host>` | Send an HTTPS `GET` or `POST`. |
| `files.open`, `files.read` | `files:read` | The user selects files. The page reads them in parts. |
| `folders.list`, `folders.add`, `folders.remove` | `folders:read` | Manage the folders that the user gave to the addon. |
| `folders.scan`, `folders.read`, `folders.hash`, `folders.reveal` | `folders:read` | List, read, check and show files in those folders. |
| `folders.download` | `folders:write` | Download a file into one of those folders. |
| `secrets.get`, `secrets.set`, `secrets.delete` | `secrets` | Keep short secrets, for example API keys, in the system keychain. |
| `search.setEntries` | `search` | Give entries to the global search. |
| `characters.list`, `characters.save`, `characters.setPicture` | `characters:write` | Read and write the characters that the addon added. |
| `campaigns.list` | `campaigns:read` | Get the active campaigns. |
| `homebrew.openDraft`, `homebrew.fill`, `homebrew.setPicture` | `homebrew` | Open and fill a Homebrew form next to the Library tab. |
| `world.setPicture` | `world:write` | Set the picture of the NPC or location that the `world` page shows. |
| `auth.signIn`, `auth.cancel` | `auth`, `links:<host>` | Sign in to a service in the browser of the system (OAuth). |
| `ui.openExternal` | `links:<host>` | Open an HTTPS address in the browser of the system. |
| `addons.request` | `addons:<id>` | Send a message to the background page of an addon. |

The app never gives a file path to the addon. It gives only identifiers, names and content.

### 3.5 Style

Link the stylesheet of the app in each page:

```html
<link rel="stylesheet" href="/_koldron/koldron.css" />
```

This stylesheet gives the colors, the spacing and the style of plain HTML. It also gives the classes of the Settings cards: `.settings-section`, `.settings-card`, `.settings-row`, `.settings-name`, `.settings-help`, `.settings-foot`, `.text-btn` and `.info-tip` (an (i) with text). Use them in custom Settings pages. Then your page looks the same as the Settings of the app.

The address of each page contains `?theme=light` or `?theme=dark`, and `&motion=reduce` or `&motion=full`. Set `data-theme` and `data-motion` on `<html>` before the first paint. Do this in a plain script in `<head>`, not in a module.

The page has no cookies, no `localStorage` and no IndexedDB. Use `storage.*`.

## 4. Example: Table notes

This addon adds a **Notes** tab to the Library. The Dungeon Master writes a note in the tab. The addon keeps the note. A declared setting sets the title above the note. The addon needs no permissions.

### 4.1 Files

```
table-notes/
  addon.json
  LICENSE.md
  ui/
    koldron.js
    theme.js
    tab.html
    tab.css
    tab.js
```

### 4.2 addon.json

```json
{
  "api": 1,
  "id": "table-notes",
  "name": "Table notes",
  "version": "1.0.0",
  "license": "MIT",
  "library": { "label": "Notes", "entry": "ui/tab.html" },
  "settings": {
    "section": "library",
    "groups": [
      {
        "label": "Table notes",
        "fields": [
          { "id": "title", "type": "text", "label": "Title", "help": "Shown above the note.", "default": "Session notes", "maxLength": 80 }
        ]
      }
    ]
  }
}
```

### 4.3 ui/koldron.js

This module sends calls to the app and receives the answers and the events. You can use it in all addons.

```js
let next = 0;
const waiting = new Map();
const listeners = [];

addEventListener("message", (event) => {
  if (event.source !== parent || event.data?.koldron !== 1) return;
  if (event.data.event) {
    for (const listener of listeners) listener(event.data);
    return;
  }
  const { id, ok, result, error } = event.data;
  const promise = waiting.get(id);
  if (!promise) return;
  waiting.delete(id);
  if (ok) promise.resolve(result);
  else promise.reject(new Error(error));
});

/** Sends a call to the app. Returns the result, or throws the error. */
export function koldron(call, ...args) {
  return new Promise((resolve, reject) => {
    const id = ++next;
    waiting.set(id, { resolve, reject });
    parent.postMessage({ koldron: 1, id, call, args }, "*");
  });
}

/** Calls the listener for each event from the app. */
export function onEvent(listener) {
  listeners.push(listener);
}
```

### 4.4 ui/theme.js

```js
const query = new URLSearchParams(location.search);
document.documentElement.dataset.theme = query.get("theme") === "dark" ? "dark" : "light";
document.documentElement.dataset.motion = query.get("motion") === "reduce" ? "reduce" : "full";
```

### 4.5 ui/tab.html

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>Notes</title>
    <script src="theme.js"></script>
    <link rel="stylesheet" href="/_koldron/koldron.css" />
    <link rel="stylesheet" href="tab.css" />
    <script type="module" src="tab.js"></script>
  </head>
  <body>
    <main>
      <h1 id="title"></h1>
      <label for="note" class="sr-only">Note</label>
      <textarea id="note" rows="16"></textarea>
      <p id="error" class="error" role="alert" hidden></p>
    </main>
  </body>
</html>
```

### 4.6 ui/tab.css

```css
main {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  max-width: var(--reading-width);
  padding: var(--space-6);
}

h1 {
  font: var(--text-h2);
}
```

### 4.7 ui/tab.js

The Library tab closes while Settings is open. It loads again after Settings closes. For this reason, the page reads the title only when it loads.

```js
import { koldron } from "./koldron.js";

const title = document.getElementById("title");
const note = document.getElementById("note");
const error = document.getElementById("error");

function showError(e) {
  error.textContent = `Cannot save the note. ${e.message}`;
  error.hidden = false;
}

const settings = await koldron("settings.get");
title.textContent = settings.title;

const saved = await koldron("storage.get");
note.value = saved?.note ?? "";

note.addEventListener("input", () => {
  error.hidden = true;
  koldron("storage.set", { note: note.value }).catch(showError);
});
```

### 4.8 Test the example

1. Make the folder `table-notes` with the files above.
2. Put the folder in the `addons` folder of the app data (section 6.1).
3. Restart the app.
4. Open the Library. Make sure that the **Notes** tab shows.
5. Write a note. Restart the app. Make sure that the note is still there.
6. Open Settings → Library. Change **Title**. Click **Save**.
7. Close Settings. Make sure that the tab shows the new title.

If the addon does not load, open Settings → Addons. The list shows the errors of each invalid addon.

## 5. Rules for good addons

- Do heavy work (unzip, convert) in a Web Worker. Start it as a classic worker from a `blob:` URL. The sandbox blocks other workers.
- Keep the work of a Settings page short. The page closes when Settings closes.
- Keep the user's data with `storage.*`. Do not keep secrets in `storage.*`. Use `secrets.*` or a field of type `secret`.
- Show an error message to the user when a call fails. Do not ignore errors.
- Make all controls usable with the keyboard. Give each control a visible label or an `aria-label`.
- Use the colors and spacing of `/_koldron/koldron.css`. Do not use fixed colors.

## 6. Install, distribute and update

### 6.1 Install for development

Put the addon folder in the `addons` folder of the app data. Then restart the app.

| System | Folder |
|---|---|
| Windows | `%APPDATA%\be.digitalejungle.koldron\addons\` |
| macOS | `~/Library/Application Support/be.digitalejungle.koldron/addons/` |

A development build of the app uses `be.digitalejungle.koldron.dev` in place of `be.digitalejungle.koldron`.

### 6.2 Distribute

1. Make a `.zip` file. Put the files of the addon at the top of the zip, or put the addon folder in the zip.
2. Give the `.zip` file to the user.
3. The user clicks **Install addon…** in Settings → Addons and selects the `.zip` file.
4. The app shows the permissions. The user clicks **Install**, then **Save**, then restarts the app.

### 6.3 Updates from GitHub

1. Add `github` to the manifest. Use a version with three numbers.
2. Increase `version` in `addon.json`.
3. Tag the commit `vX.Y.Z`.
4. Publish a GitHub Release for the tag. Attach the `.zip` file of the addon.

When the user opens Settings → Addons, the app looks for a newer release. Then it offers the update. The app does not use drafts or pre-releases.
