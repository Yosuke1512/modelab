import { describe, expect, it } from "vitest";
import type { Point } from "../model/types";
import { dragSegment, fitWaypoints, orthogonalize, sideToward } from "./manual";

const pts = (...xy: [number, number][]): Point[] => xy.map(([x, y]) => ({ x, y }));

function expectOrthogonal(points: Point[]) {
  for (let i = 0; i + 1 < points.length; i++) {
    expect(points[i].x === points[i + 1].x || points[i].y === points[i + 1].y).toBe(true);
  }
}

describe("dragSegment", () => {
  // Z 字: 右へ → 下へ → 右へ
  const z = pts([0, 0], [50, 0], [50, 60], [100, 60]);

  it("途中の区間を動かすと、前後の区間が伸び縮みする", () => {
    expect(dragSegment(z, 1, 20)).toEqual(pts([0, 0], [70, 0], [70, 60], [100, 60]));
  });

  it("端点につながる区間を動かすと、端点のそばに折れ点を足して出る向きを保つ", () => {
    expect(dragSegment(z, 0, -30)).toEqual(pts([0, 0], [16, 0], [16, -30], [50, -30], [50, 60], [100, 60]));
  });

  it("最後の区間も同じように、入る向きを保つ", () => {
    // フィードバック経路: 引き出し点から下へ → 左へ H に入る。左向きの区間を下へずらす
    const feedback = pts([340, 0], [340, 100], [248, 100]);
    expect(dragSegment(feedback, 1, 40)).toEqual(pts([340, 0], [340, 140], [264, 140], [264, 100], [248, 100]));
  });

  it("一直線の線を動かすと、両端に折れ点を足して迂回する", () => {
    const route = dragSegment(pts([0, 0], [100, 0]), 0, 30);
    expect(route).toEqual(pts([0, 0], [16, 0], [16, 30], [84, 30], [84, 0], [100, 0]));
  });

  it("動かさなければ元の経路に戻る", () => {
    expect(dragSegment(z, 0, 0)).toEqual(z);
  });
});

describe("fitWaypoints", () => {
  const source = { anchor: { x: 0, y: 0 }, side: "right" as const };
  const target = { anchor: { x: 100, y: 60 }, side: "left" as const };

  it("端点が動いていなければ、保存した折れ点のとおりに引く", () => {
    expect(fitWaypoints(source, target, pts([70, 0], [70, 60]))).toEqual(pts([0, 0], [70, 0], [70, 60], [100, 60]));
  });

  it("端点が動いたら、最初と最後の折れ点をずらして、まっすぐ出入りさせる", () => {
    const moved = { anchor: { x: 100, y: 80 }, side: "left" as const };
    expect(fitWaypoints(source, moved, pts([70, 0], [70, 60]))).toEqual(pts([0, 0], [70, 0], [70, 80], [100, 80]));
  });

  it("ずらしても斜めになる区間には、折れ点を足して直角にする", () => {
    // 折れ点が 1 つの L 字のまま、両端とも左右の辺になった
    const route = fitWaypoints(source, target, pts([50, 0]));
    expectOrthogonal(route);
    expect(route[0]).toEqual(source.anchor);
    expect(route.at(-1)).toEqual(target.anchor);
  });
});

describe("orthogonalize", () => {
  it("斜めの区間に、向きが交互になるよう折れ点を足す", () => {
    // 水平 → 垂直 → 水平 → 垂直
    expect(orthogonalize(pts([0, 0], [10, 10], [20, 20]), true)).toEqual(
      pts([0, 0], [10, 0], [10, 10], [20, 10], [20, 20]),
    );
  });
});

describe("sideToward", () => {
  it("離れている向きが大きい方の辺を返す", () => {
    expect(sideToward({ x: 0, y: 0 }, { x: 0, y: 40 })).toBe("bottom");
    expect(sideToward({ x: 0, y: 0 }, { x: -40, y: 10 })).toBe("left");
  });
});
