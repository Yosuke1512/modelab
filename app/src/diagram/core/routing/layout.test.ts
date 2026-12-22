import { describe, expect, it } from "vitest";
import { moveNodes, updateWire } from "../model/edit";
import { sampleDiagram } from "../model/sample";
import { labelPosition, routeDiagram, type Sizes } from "./layout";

const sizes: Sizes = {
  r: { width: 40, height: 24 },
  s: { width: 28, height: 28 },
  g: { width: 56, height: 40 },
  b: { width: 12, height: 12 },
  y: { width: 40, height: 24 },
  h: { width: 56, height: 40 },
};

describe("routeDiagram", () => {
  const routes = routeDiagram(sampleDiagram, sizes);

  it("横に並んだ要素の間は一直線に引く", () => {
    expect(routes.get("w2")).toEqual([
      { x: 104, y: 0 },
      { x: 192, y: 0 },
    ]);
  });

  it("フィードバック経路は、引き出し点から下に出て H の右側に入る", () => {
    expect(routes.get("w5")).toEqual([
      { x: 340, y: 0 },
      { x: 340, y: 100 },
      { x: 248, y: 100 },
    ]);
  });

  it("H の出力（左）から、加え合わせ点の下の入力に入る", () => {
    expect(routes.get("w6")).toEqual([
      { x: 192, y: 100 },
      { x: 90, y: 100 },
      { x: 90, y: 14 },
    ]);
  });

  it("引き出し点では、入ってきた線と同じ辺から出る線を出さない", () => {
    // G を下にずらすと、G → 引き出し点の線は下から入ってくるので、H への線は下以外から出る
    const moved = moveNodes(sampleDiagram, new Map([["g", { x: 220, y: 60 }]]));
    const movedRoutes = routeDiagram(moved, sizes);
    const into = movedRoutes.get("w3")!;
    const out = movedRoutes.get("w5")!;
    const arrivesFromBelow = into.at(-2)!.y > into.at(-1)!.y;
    const leavesDownward = out[1].y > out[0].y;
    expect(arrivesFromBelow && leavesDownward).toBe(false);
  });

  describe("手動で調整した経路", () => {
    // フィードバック経路（w5）の H に入る区間を 40 下げた経路
    const waypoints = [
      { x: 340, y: 140 },
      { x: 264, y: 140 },
      { x: 264, y: 100 },
    ];
    const manual = updateWire(sampleDiagram, "w5", { waypoints });

    it("保存した折れ点のとおりに引く", () => {
      expect(routeDiagram(manual, sizes).get("w5")).toEqual([
        { x: 340, y: 0 },
        ...waypoints,
        { x: 248, y: 100 },
      ]);
    });

    it("ノードを動かすと、端の折れ点をずらしてポートにまっすぐ入る", () => {
      const moved = moveNodes(manual, new Map([["h", { x: 220, y: 120 }]]));
      expect(routeDiagram(moved, sizes).get("w5")).toEqual([
        { x: 340, y: 0 },
        { x: 340, y: 140 },
        { x: 264, y: 140 },
        { x: 264, y: 120 },
        { x: 248, y: 120 },
      ]);
    });

    it("引き出し点に手動の経路で入ってきたら、その辺から出る線は自動配線で使わない", () => {
      // G → 引き出し点の線を、引き出し点の下側から入るように調整する
      const fromBelow = updateWire(sampleDiagram, "w3", {
        waypoints: [
          { x: 300, y: 0 },
          { x: 300, y: 60 },
          { x: 340, y: 60 },
        ],
      });
      const routes = routeDiagram(fromBelow, sizes);
      const out = routes.get("w5")!;
      expect(out[1].y > out[0].y).toBe(false);
    });
  });

  it("サイズが未計測のノードにつながる線は含めない", () => {
    const partial = routeDiagram(sampleDiagram, { ...sizes, h: undefined });
    expect(partial.has("w5")).toBe(false);
    expect(partial.has("w2")).toBe(true);
  });
});

describe("labelPosition", () => {
  it("水平な線では、線の上の中央に置く", () => {
    const p = labelPosition(
      [
        { x: 0, y: 0 },
        { x: 100, y: 0 },
      ],
      { width: 20, height: 10 },
    );
    expect(p).toEqual({ x: 40, y: -14 });
  });

  it("いちばん長い区間に置き、垂直なら線の右に置く", () => {
    const p = labelPosition(
      [
        { x: 0, y: 0 },
        { x: 10, y: 0 },
        { x: 10, y: 100 },
      ],
      { width: 20, height: 10 },
    );
    expect(p).toEqual({ x: 14, y: 45 });
  });
});
