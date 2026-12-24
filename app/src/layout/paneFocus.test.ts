import { expect, it } from "vitest";
import { paneKey, splitKey, tabKey } from "./paneFocus";

const key = (key: string, more = {}) => paneKey({ key, ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, isComposing: false, ...more });

it("Ctrl+H・J・K・L と Ctrl+矢印キーだけを、ペインの移動にする", () => {
  expect(["h", "j", "k", "L", "ArrowLeft", "ArrowDown"].map((k) => key(k)?.side)).toEqual(["left", "down", "up", "right", "left", "down"]);
  expect([key("h")?.arrow, key("ArrowUp")?.arrow]).toEqual([false, true]);
  expect([key("a"), key("h", { ctrlKey: false }), key("ArrowLeft", { shiftKey: true }), key("l", { altKey: true }), key("j", { isComposing: true })]).toEqual(Array(5).fill(undefined));
});

it("Ctrl+Tab と Ctrl+Shift+Tab だけを、タブの移動にする", () => {
  const tab = (more = {}) => tabKey({ key: "Tab", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, isComposing: false, ...more });
  expect([tab(), tab({ shiftKey: true })]).toEqual([1, -1]);
  expect([tab({ ctrlKey: false }), tab({ altKey: true }), tab({ key: "a" })]).toEqual(Array(3).fill(undefined));
});

it("Shift も押すと、ペインを分けるキーになる", () => {
  const split = (key: string, more = {}) => splitKey({ key, ctrlKey: true, metaKey: false, altKey: false, shiftKey: true, isComposing: false, ...more });
  expect(["H", "j", "K", "L", "ArrowRight", "ArrowUp"].map((k) => split(k))).toEqual(["left", "down", "up", "right", "right", "up"]);
  expect([split("L", { shiftKey: false }), split("L", { ctrlKey: false }), split("Z")]).toEqual(Array(3).fill(undefined));
});
