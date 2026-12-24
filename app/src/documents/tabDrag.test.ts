import { expect, it } from "vitest";
import { dropIndex } from "./tabDrag";

it("タブの行き先は、隣のタブの真ん中を越えたら変わる", () => {
  // 幅 100、40、200
  const tabs = [
    { left: 0, right: 100 },
    { left: 100, right: 140 },
    { left: 140, right: 340 },
  ];
  expect([50, 119, 121, 239, 241, 900].map((x) => dropIndex(tabs, 0, x))).toEqual([0, 0, 1, 1, 2, 2]);
  expect([240, 121, 119, 51, 49, -10].map((x) => dropIndex(tabs, 2, x))).toEqual([2, 2, 1, 1, 0, 0]);
  expect(dropIndex(tabs, 1, 120)).toBe(1);
});
