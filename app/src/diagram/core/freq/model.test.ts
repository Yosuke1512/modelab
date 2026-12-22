import { describe, expect, it } from "vitest";
import { derive } from "../mason/derive";
import { updateNode } from "../model/edit";
import { sampleDiagram } from "../model/sample";
import type { Diagram } from "../model/types";
import * as C from "./complex";
import { buildFrequencyModel } from "./model";

const modelOf = (diagram: Diagram) => {
  const result = derive(diagram, "r", { kind: "output", nodeId: "y" }).result!;
  return buildFrequencyModel(diagram, result.numerator, result.denominator);
};

describe("buildFrequencyModel", () => {
  // G = K/(s(s+1))、H は式なし
  const diagram = updateNode(sampleDiagram, "g", "block", { expr: "K/(s(s+1))" });

  it("値を決める必要のあるパラメータを並べる（式の中の変数と、式のないブロックの記号）", () => {
    expect(modelOf(diagram).model!.parameters).toEqual([
      { name: "H", tex: "H" },
      { name: "K", tex: "K" },
    ]);
  });

  it("s と パラメータの値から、閉ループ伝達関数の値を求める", () => {
    const { model } = modelOf(diagram);
    const s = C.complex(0, 2);
    const t = model!.evaluate(s, new Map([["K", 3], ["H", 1]]));
    // K / (s^2 + s + K)
    const expected = C.div(C.complex(3), C.add(C.add(C.mul(s, s), s), C.complex(3)));
    expect(t.re).toBeCloseTo(expected.re, 12);
    expect(t.im).toBeCloseTo(expected.im, 12);
  });

  it("値のないパラメータは 1 とみなす", () => {
    const t = modelOf(diagram).model!.evaluate(C.complex(0, 1), new Map());
    // 1 / (s^2 + s + 1) at s = j
    expect(t.re).toBeCloseTo(0, 12);
    expect(t.im).toBeCloseTo(-1, 12);
  });

  it("読めない式があれば、ブロックごとに知らせる", () => {
    const broken = updateNode(sampleDiagram, "g", "block", { expr: "K/(s" });
    expect(modelOf(broken).problems.map((p) => p.blockId)).toEqual(["g"]);
  });
});
