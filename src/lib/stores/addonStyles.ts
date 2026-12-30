// The addons' own styles in the app's window (their manifest's `style`).
import type { AddonSummary } from "$lib/api/addons";

export function applyAddonStyles(list: AddonSummary[]) {
  document.adoptedStyleSheets = list.flatMap(({ styleCss }) => {
    if (!styleCss) return [];
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(styleCss);
    return [sheet];
  });
}
