// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";
import type { AddonSummary } from "$lib/api/addons";

const page = vi.hoisted(() => ({ url: new URL("http://x/campaign/c/characters") }));
vi.mock("$app/state", () => ({ page }));
import { registerBackground, respond } from "$lib/stores/addonRequests";
import { addons } from "$lib/stores/addons.svelte";
import { notification } from "$lib/stores/notifications.svelte";
import AddonHeaderButtons from "./AddonHeaderButtons.svelte";

it("shows a button on its screen only, busy until the addon answers, and shows its error", async () => {
  const asked: { id: number; message: unknown }[] = [];
  registerBackground("sync", (e) => asked.push(e as (typeof asked)[number]));
  const button = { id: "refresh", label: "Refresh", icon: "refresh", screen: "characters" };
  addons.list = [{ id: "sync", name: "Sync", header: [button, { ...button, id: "other", label: "Other", screen: "home" }] } as unknown as AddonSummary];
  const component = mount(AddonHeaderButtons, { target: document.body, props: { campaign: "c" } });
  const shown = document.querySelectorAll("button");
  expect([...shown].map((b) => b.ariaLabel ?? b.getAttribute("aria-label"))).toEqual(["Refresh"]);

  shown[0].click();
  shown[0].click();
  flushSync();
  expect(asked.map((a) => a.message)).toEqual([{ type: "header", button: "refresh", campaign: "c" }]);
  expect(shown[0].getAttribute("aria-busy")).toBe("true");

  respond("sync", asked[0].id, null, "Offline.");
  await vi.waitFor(() => expect(shown[0].getAttribute("aria-busy")).toBe("false"));
  expect(notification.current?.message).toBe("Sync: Offline.");
  void unmount(component);
});
