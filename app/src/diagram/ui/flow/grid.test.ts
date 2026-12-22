import { describe, expect, it } from "vitest";
import { snapToGrid } from "./grid";

describe("snapToGrid", () => {
  it("中心座標を最も近いグリッドに合わせる", () => {
    expect(snapToGrid({ x: -248, y: 3.5 })).toEqual({ x: -250, y: 0 });
    expect(snapToGrid({ x: 78, y: 6 })).toEqual({ x: 80, y: 10 });
  });
});
