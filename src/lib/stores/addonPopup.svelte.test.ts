// @vitest-environment jsdom
import { expect, it } from "vitest";
import { askPopup, closePopup, popup, showPopup } from "./addonPopup.svelte";

it("loads a page once when it shows, numbers each question, and keeps the page loaded", () => {
  const field = document.createElement("div");
  showPopup("ai", field);
  expect([popup.open, popup.loaded, popup.asked.ai]).toEqual(["ai", ["ai"], undefined]);
  askPopup("ai", field, " ghosts? ");
  const first = popup.asked.ai;
  expect([popup.open, first.text]).toEqual(["ai", "ghosts?"]);
  askPopup("ai", field, "ghosts?");
  expect(popup.asked.ai.id).not.toBe(first.id);
  closePopup();
  expect([popup.open, popup.loaded]).toEqual([null, ["ai"]]);
  showPopup("ai", field);
  expect(popup.open).toBe("ai");
});
