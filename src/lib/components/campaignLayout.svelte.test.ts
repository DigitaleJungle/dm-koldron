// @vitest-environment jsdom
import { createRawSnippet, flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";

vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
vi.mock("$app/state", () => {
  const page = $state({ params: { id: "c1" }, url: new URL("http://x/campaign/c1") });
  return { page };
});
vi.mock("$app/navigation", () => ({ goto: vi.fn(), afterNavigate() {}, beforeNavigate() {}, onNavigate() {} }));
vi.mock("$lib/api/campaigns", async (original) => ({ ...(await original<object>()), openCampaign: vi.fn(async (id: string) => ({ id, name: id })), listCampaigns: vi.fn(async () => ({ campaigns: [] })) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []), convertFileSrc: (path: string) => path }));
import { page } from "$app/state";
import { campaigns } from "$lib/stores/campaigns.svelte";
import Layout from "../../routes/campaign/[id]/+layout.svelte";

it("shows a screen only with its own campaign loaded, also when going from one campaign to another", async () => {
  const startedIn: string[] = [];
  const children = createRawSnippet(() => ({ render: () => "<p>screen</p>", setup: () => void startedIn.push(campaigns.current!.id) }));
  const component = mount(Layout, { target: document.body, props: { children } });
  await vi.waitFor(() => (flushSync(), expect(startedIn).toEqual(["c1"])));
  page.params.id = "c2";
  flushSync();
  expect(document.body.textContent).not.toContain("screen");
  await vi.waitFor(() => (flushSync(), expect(startedIn).toEqual(["c1", "c2"])));
  void unmount(component);
});
