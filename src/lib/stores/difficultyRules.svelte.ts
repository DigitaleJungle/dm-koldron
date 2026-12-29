// Which rules rate an encounter's difficulty (Settings → Rules), saved app-wide.
import { getSettings, type DifficultyRules } from "$lib/api/settings";

export const difficultyRules = $state<{ choice: DifficultyRules }>({ choice: "2024" });

/** Loads the saved choice at startup; unreadable settings leave the default (loading the theme reports them). */
export async function loadDifficultyRules() {
  try {
    difficultyRules.choice = (await getSettings()).difficultyRules;
  } catch {
    // The default stays.
  }
}
