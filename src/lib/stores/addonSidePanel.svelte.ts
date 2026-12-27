// Addons' side panels (their manifest's `panel`): one shows at a time, over whatever screen is open. A panel opened
// once stays loaded while the app runs, so closing it loses nothing and what it's doing goes on.

export const sidePanel = $state<{ open: string | null; loaded: string[]; asked: Record<string, { id: number; text: string }> }>({ open: null, loaded: [], asked: {} });

let next = 0;
/** What had the focus when the panel opened, to give it back. */
let opener: Element | null = null;

export function openPanel(addon: string) {
  if (!sidePanel.loaded.includes(addon)) sidePanel.loaded.push(addon);
  if (!sidePanel.open) opener = document.activeElement;
  sidePanel.open = addon;
}

export function closePanel() {
  sidePanel.open = null;
  if (opener instanceof HTMLElement) opener.focus();
}

/** Opens the addon's panel with a question typed in the global search (`ask` in its context; a new `id` each time). */
export function askPanel(addon: string, text: string) {
  sidePanel.asked[addon] = { id: ++next, text: text.trim() };
  openPanel(addon);
}
