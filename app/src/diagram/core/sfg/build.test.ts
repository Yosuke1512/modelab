import { describe, expect, it } from "vitest";
import { polyToTex } from "../tex/poly";
import { sampleDiagram } from "../model/sample";
import { block, diagramOf, input, output } from "../testing/diagrams";
import { buildSfg } from "./build";

describe("buildSfg", () => {
  it("ブロックと加え合わせ点の入力を、信号の間の枝にする", () => {
    const { sfg, issues } = buildSfg(sampleDiagram);
    expect(issues).toEqual([]);
    expect(sfg.signals).toEqual(["r", "s", "g", "h"]);
    expect(sfg.edges.map((e) => `${e.from}->${e.to}: ${polyToTex(e.gain)}`)).toEqual([
      "r->s: 1",
      "h->s: -1",
      "s->g: G",
      "g->h: H",
    ]);
  });

  it("引き出し点をさかのぼって元の信号を見つけ、たどった線と引き出し点を覚えておく", () => {
    const { sfg } = buildSfg(sampleDiagram);
    const gToH = sfg.edges.find((e) => e.to === "h")!;
    expect(gToH.elements).toEqual({ nodes: ["b", "h"], wires: ["w5", "w3"] });
  });

  it("入力が未接続のノードを指摘する", () => {
    const d = diagramOf([input("r"), block("g", "G"), output("y")], ["r>g"]);
    const { issues } = buildSfg(d);
    expect(issues).toEqual([
      { subject: "出力端子", label: "y", message: "の入力が未接続です", elements: { nodes: ["y"], wires: [] } },
    ]);
  });
});
