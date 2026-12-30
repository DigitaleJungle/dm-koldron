// @vitest-environment jsdom
import { createRawSnippet, flushSync, mount, unmount } from "svelte";
import { expect, it, vi } from "vitest";

// jsdom has no matchMedia, which the theme store reads on import.
vi.hoisted(() => (window.matchMedia ??= (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as never));
import EditorShell from "./EditorShell.svelte";

it("gives the field in use the focus back after a save", () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} }); // not in jsdom
  const props = $state({
    eyebrow: "", title: "", changed: true, saving: false, saveDisabled: false, error: null, sections: [],
    onsubmit: () => {}, ondiscard: () => {},
    children: createRawSnippet(() => ({ render: () => "<input />" })),
  });
  const component = mount(EditorShell, { target: document.body, props });
  const input = document.querySelector("input")!;
  input.focus();
  props.saving = true;
  flushSync();
  input.blur(); // what the browser does in an inert part, jsdom doesn't
  props.saving = false;
  flushSync();
  expect(document.activeElement).toBe(input);
  void unmount(component);
});
