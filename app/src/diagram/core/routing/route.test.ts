import { describe, expect, it } from "vitest";
import type { Point, Side } from "../model/types";
import { routeOrthogonal, simplify, type Rect, type Terminal } from "./route";

const STUB = 10;
const OFFSET: Record<Side, Point> = {
  left: { x: -STUB, y: 0 },
  right: { x: STUB, y: 0 },
  top: { x: 0, y: -STUB },
  bottom: { x: 0, y: STUB },
};
const end = (x: number, y: number, side: Side): Terminal => ({
  side,
  anchor: { x, y },
  stub: { x: x + OFFSET[side].x, y: y + OFFSET[side].y },
});

// すべての区間が水平か垂直で、障害物の内側を通らないこと
function expectOrthogonalAvoiding(points: Point[], obstacles: Rect[]) {
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    expect(a.x === b.x || a.y === b.y).toBe(true);
    const [x1, x2] = [Math.min(a.x, b.x), Math.max(a.x, b.x)];
    const [y1, y2] = [Math.min(a.y, b.y), Math.max(a.y, b.y)];
    for (const o of obstacles) {
      expect(x1 < o.right && x2 > o.left && y1 < o.bottom && y2 > o.top).toBe(false);
    }
  }
}

describe("routeOrthogonal", () => {
  it("向かい合っていれば一直線に引く", () => {
    const route = routeOrthogonal([end(0, 0, "right")], [end(100, 0, "left")], []);
    expect(route.points).toEqual([
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ]);
  });

  it("高さが違えば、中央で折れる Z 字にする", () => {
    const route = routeOrthogonal([end(0, 0, "right")], [end(100, 60, "left")], []);
    expect(route.points).toEqual([
      { x: 0, y: 0 },
      { x: 50, y: 0 },
      { x: 50, y: 60 },
      { x: 100, y: 60 },
    ]);
  });

  it("間にある障害物を避ける", () => {
    const obstacle = { left: 80, right: 120, top: -30, bottom: 30 };
    const route = routeOrthogonal([end(0, 0, "right")], [end(200, 0, "left")], [obstacle]);
    expect(route.points[0]).toEqual({ x: 0, y: 0 });
    expect(route.points.at(-1)).toEqual({ x: 200, y: 0 });
    expectOrthogonalAvoiding(route.points.slice(1, -1), [obstacle]);
  });

  it("出口と入口の向きを守る（右から出て、右側から入る）", () => {
    const route = routeOrthogonal([end(0, 0, "right")], [end(-100, 80, "right")], []);
    const [first, second] = route.points;
    const [beforeLast, last] = route.points.slice(-2);
    expect(second.x).toBeGreaterThan(first.x);
    expect(beforeLast.x).toBeGreaterThan(last.x);
  });

  it("複数の候補の辺から、最も素直な経路になる辺を選ぶ", () => {
    const sources = (["left", "right", "top", "bottom"] as Side[]).map((side) => end(0, 0, side));
    const route = routeOrthogonal(sources, [end(0, 100, "top")], []);
    expect(route.source.side).toBe("bottom");
    expect(route.points).toEqual([
      { x: 0, y: 0 },
      { x: 0, y: 100 },
    ]);
  });

  it("避けようがなければ、障害物を無視して引く", () => {
    // 終点の手前（stub）が障害物の中にある
    const cover = { left: -20, right: 20, top: 30, bottom: 70 };
    const route = routeOrthogonal([end(0, -50, "bottom")], [end(0, 50, "top")], [cover]);
    expect(route.points).toEqual([
      { x: 0, y: -50 },
      { x: 0, y: 50 },
    ]);
  });
});

describe("simplify", () => {
  it("重複点と一直線上の途中の点を取り除く", () => {
    const points = [
      { x: 0, y: 0 },
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 20, y: 0 },
      { x: 20, y: 10 },
    ];
    expect(simplify(points)).toEqual([
      { x: 0, y: 0 },
      { x: 20, y: 0 },
      { x: 20, y: 10 },
    ]);
  });
});
