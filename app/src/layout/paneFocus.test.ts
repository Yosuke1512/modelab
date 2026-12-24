import { expect, it } from "vitest";
import { paneKey } from "./paneFocus";

const key = (key: string, more = {}) => paneKey({ key, ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, isComposing: false, ...more });

it("Ctrl+H・J・K・L と Ctrl+矢印キーだけを、ペインの移動にする", () => {
  expect(["h", "j", "k", "L", "ArrowLeft", "ArrowDown"].map((k) => key(k)?.side)).toEqual(["left", "down", "up", "right", "left", "down"]);
  expect([key("h")?.arrow, key("ArrowUp")?.arrow]).toEqual([false, true]);
  expect([key("a"), key("h", { ctrlKey: false }), key("ArrowLeft", { shiftKey: true }), key("l", { altKey: true }), key("j", { isComposing: true })]).toEqual(Array(5).fill(undefined));
});
