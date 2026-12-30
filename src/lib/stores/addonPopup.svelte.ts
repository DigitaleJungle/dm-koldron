// The popup under the global search with an addon's own page in it (its manifest's `search.entry`): one shows at a time,
// under the field in use. A page shown once stays loaded while the app runs, so closing it loses nothing.

export const popup = $state<{ open: string | null; anchor: HTMLElement | null; loaded: string[]; asked: Record<string, { id: number; text: string }> }>({
  open: null,
  anchor: null,
  loaded: [],
  asked: {},
});

let next = 0;

/** Shows the addon's popup under `anchor`, loading its page the first time. */
export function showPopup(addon: string, anchor: HTMLElement) {
  if (!popup.loaded.includes(addon)) popup.loaded.push(addon);
  [popup.open, popup.anchor] = [addon, anchor];
}

/** Sends the page a text typed in the global search (`ask` in its context; a new `id` each time), and shows it. */
export function askPopup(addon: string, anchor: HTMLElement, text: string) {
  popup.asked[addon] = { id: ++next, text: text.trim() };
  showPopup(addon, anchor);
}

export function closePopup() {
  popup.open = null;
}

export const popupId = (addon: string) => `addon-popup-${addon}`;
