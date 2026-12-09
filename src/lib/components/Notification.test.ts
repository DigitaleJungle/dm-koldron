// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";
// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
import Notification from "./Notification.svelte";
import { notification, notify } from "$lib/stores/notifications.svelte";

it("clicking a notification closes it and runs its action", () => {
  // jsdom has no popover or Web Animations API (the popup's transitions).
  HTMLElement.prototype.showPopover ??= () => {};
  Element.prototype.animate ??= (() => ({ cancel() {}, finished: Promise.resolve() })) as never;
  const component = mount(Notification, { target: document.body });
  const run = vi.fn();
  notify("Version 9.9.9 is available.", { label: "View update", run });
  flushSync();

  document.querySelector<HTMLButtonElement>("button.popup")!.click();
  flushSync();

  expect(run).toHaveBeenCalledOnce();
  expect(notification.current).toBeNull();
  unmount(component);
});
