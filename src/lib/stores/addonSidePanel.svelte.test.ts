// @vitest-environment jsdom
import { expect, it } from "vitest";
import { askPanel, closePanel, openPanel, sidePanel } from "./addonSidePanel.svelte";

it("keeps an opened panel loaded, numbers each question, and gives the focus back on closing", () => {
  document.body.innerHTML = "<input id='search' /><input id='chat' />";
  const [search, chat] = document.querySelectorAll("input");
  search.focus();
  askPanel("ai", " ghosts? ");
  const first = sidePanel.asked.ai;
  expect(first.text).toBe("ghosts?");
  chat.focus();
  askPanel("ai", "ghosts?"); // already open: the focus still goes back to where it was before
  expect(sidePanel.asked.ai.id).not.toBe(first.id);
  closePanel();
  expect(document.activeElement).toBe(search);
  expect([sidePanel.open, sidePanel.loaded]).toEqual([null, ["ai"]]);
  openPanel("ai");
  expect(sidePanel.loaded).toEqual(["ai"]);
});
