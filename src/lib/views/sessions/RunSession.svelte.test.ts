// @vitest-environment jsdom
import { mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";

// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async (original) => ({ ...(await original<object>()), invoke }));
vi.mock("$lib/api/window", () => ({ closeWindow: vi.fn(), onCloseRequested: async () => () => {} }));
vi.mock("$app/navigation", () => ({ beforeNavigate: vi.fn(), afterNavigate: vi.fn(), goto: vi.fn() }));
import { charactersChanged } from "$lib/stores/addons.svelte";
import { campaigns } from "$lib/stores/campaigns.svelte";
import RunSession from "./RunSession.svelte";

it("shows a character's new HP when an addon saves it while the session is open", async () => {
  campaigns.current = { id: "c", name: "Test", createdAt: 0, lastOpenedAt: 0 };
  let currentHp = 20;
  const session = { id: "s", number: 1, title: "One", date: null, time: null, partyNote: "", previously: "", premise: "", summary: "", status: null, started: null, ended: null, pausedAt: null, pausedMs: 0, playedScenes: null, playedSceneIds: [], currentSceneId: null, log: [], logAddedUntil: null, scenes: [], checklist: [], updated: 0 };
  invoke.mockImplementation(async (command: string, args: { session: object }) => {
    if (command === "get_session") return session;
    if (command === "save_session") return args.session;
    if (command === "get_world") return { locations: [], npcGroups: [], npcs: [] };
    if (command === "list_encounters") return { encounters: [], unreadable: [] };
    if (command === "list_characters") return { characters: [{ id: "a", name: "Mira", onHome: true, classes: [], currentHp, maxHp: 20, passivePerception: null, passiveInsight: null, passiveInvestigation: null }], unreadable: [] };
    return [];
  });
  const component = mount(RunSession, { target: document.body, props: { id: "s" } });
  await vi.waitFor(() => expect(document.querySelector(".hp")?.textContent).toContain("20/20"));

  currentHp = 13;
  charactersChanged();
  await vi.waitFor(() => expect(document.querySelector(".hp")?.textContent).toContain("13/20"));

  unmount(component);
  campaigns.current = null;
});
