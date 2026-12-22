import { describe, expect, it } from "vitest";
import { portDirection, portSide, portsOf } from "./ports";
import type { BlockNode, SumNode } from "./types";

const block = (flipped: boolean): BlockNode => ({
  id: "g",
  kind: "block",
  symbol: "G",
  flipped,
  position: { x: 0, y: 0 },
});

const sum: SumNode = {
  id: "s",
  kind: "sum",
  inputs: [
    { side: "left", sign: "+" },
    { side: "bottom", sign: "-" },
  ],
  outputSide: "right",
  position: { x: 0, y: 0 },
};

describe("portsOf", () => {
  it("加え合わせ点は入力ごとのポートと出力を持つ", () => {
    expect(portsOf(sum)).toEqual([
      { id: "in0", direction: "in" },
      { id: "in1", direction: "in" },
      { id: "out", direction: "out" },
    ]);
  });

  it("存在しないポートの向きは undefined", () => {
    expect(portDirection(sum, "in2")).toBeUndefined();
    expect(portDirection(sum, "in1")).toBe("in");
  });
});

describe("portSide", () => {
  it("ブロックは左右反転で入出力の辺が入れ替わる", () => {
    expect([portSide(block(false), "in"), portSide(block(false), "out")]).toEqual(["left", "right"]);
    expect([portSide(block(true), "in"), portSide(block(true), "out")]).toEqual(["right", "left"]);
  });

  it("加え合わせ点は入力ごとに設定した辺を使う", () => {
    expect(portSide(sum, "in1")).toBe("bottom");
    expect(portSide(sum, "out")).toBe("right");
  });

  it("引き出し点は辺が決まっていない", () => {
    expect(portSide({ id: "b", kind: "branch", position: { x: 0, y: 0 } }, "out")).toBeUndefined();
  });
});
