import { describe, expect, it } from "vitest";
import { sampleDiagram } from "../model/sample";
import { block, branch, diagramOf, input, output, sum } from "../testing/diagrams";
import { fractionTex, polyToTex } from "../tex/poly";
import { derive, type Derivation } from "./derive";

const toOutput = (nodeId: string) => ({ kind: "output", nodeId }) as const;
const tf = (d: Derivation) => (d.result ? fractionTex(d.result.numerator, d.result.denominator) : d.error);

describe("derive（教科書の例題）", () => {
  it("フィードバック系: Y/R = G/(1+GH)", () => {
    const d = derive(sampleDiagram, "r", toOutput("y"));
    expect(tf(d)).toBe("\\frac{G}{1 + G H}");
    expect(d.result?.paths.map((p) => polyToTex(p.gain))).toEqual(["G"]);
    expect(d.result?.loops.map((l) => polyToTex(l.gain))).toEqual(["-G H"]);
  });

  it("偏差: E/R = 1/(1+GH)（ラベル付きの信号線を出力に選ぶ）", () => {
    expect(tf(derive(sampleDiagram, "r", { kind: "wire", wireId: "w2" }))).toBe("\\frac{1}{1 + G H}");
  });

  it("入れ子のループ: G1G2G3 / (1 + G2H1 + G1G2G3H2)", () => {
    const d = diagramOf(
      [
        input("r"),
        sum("s1", "+-"),
        block("g1", "G_1"),
        sum("s2", "+-"),
        block("g2", "G_2"),
        branch("b2"),
        block("g3", "G_3"),
        branch("b1"),
        output("y"),
        block("h1", "H_1"),
        block("h2", "H_2"),
      ],
      ["r>s1.in0", "s1>g1", "g1>s2.in0", "s2>g2", "g2>b2", "b2>g3", "g3>b1", "b1>y", "b2>h1", "h1>s2.in1", "b1>h2", "h2>s1.in1"],
    );
    const result = derive(d, "r", toOutput("y"));
    expect(tf(result)).toBe("\\frac{G_{1} G_{2} G_{3}}{1 + G_{2} H_{1} + G_{1} G_{2} G_{3} H_{2}}");
    expect(result.result?.nonTouching).toEqual([]);
  });

  it("互いに接しないループ: G1G2 / ((1+G1H1)(1+G2H2)) を展開した形", () => {
    const d = diagramOf(
      [
        input("r"),
        sum("s1", "+-"),
        block("g1", "G_1"),
        branch("b1"),
        block("h1", "H_1"),
        sum("s2", "+-"),
        block("g2", "G_2"),
        branch("b2"),
        block("h2", "H_2"),
        output("y"),
      ],
      ["r>s1.in0", "s1>g1", "g1>b1", "b1>h1", "h1>s1.in1", "b1>s2.in0", "s2>g2", "g2>b2", "b2>h2", "h2>s2.in1", "b2>y"],
    );
    const result = derive(d, "r", toOutput("y"));
    expect(tf(result)).toBe("\\frac{G_{1} G_{2}}{1 + G_{1} H_{1} + G_{2} H_{2} + G_{1} G_{2} H_{1} H_{2}}");
    expect(result.result?.nonTouching.map((c) => c.loops)).toEqual([[0, 1]]);
  });

  it("並列な経路: G1 + G2", () => {
    const d = diagramOf(
      [input("r"), branch("b"), block("g1", "G_1"), block("g2", "G_2"), sum("s", "++"), output("y")],
      ["r>b", "b>g1", "b>g2", "g1>s.in0", "g2>s.in1", "s>y"],
    );
    const result = derive(d, "r", toOutput("y"));
    expect(tf(result)).toBe("G_{1} + G_{2}");
    expect(result.result?.paths).toHaveLength(2);
  });

  describe("外乱のある系", () => {
    const d = diagramOf(
      [
        input("r", "R(s)"),
        input("d", "D(s)"),
        sum("s1", "+-"),
        block("c", "C"),
        sum("s2", "++"),
        block("g", "G"),
        branch("b"),
        output("y", "Y(s)"),
        block("h", "H"),
      ],
      ["r>s1.in0", "s1>c", "c>s2.in0", "d>s2.in1", "s2>g", "g>b", "b>y", "b>h", "h>s1.in1"],
    );

    it("Y/R = CG/(1+CGH)", () => {
      expect(tf(derive(d, "r", toOutput("y")))).toBe("\\frac{C G}{1 + C G H}");
    });

    it("Y/D = G/(1+CGH)（ほかの入力は 0 とみなす）", () => {
      expect(tf(derive(d, "d", toOutput("y")))).toBe("\\frac{G}{1 + C G H}");
    });
  });
});

describe("derive（特殊な場合）", () => {
  it("同じ信号が加え合わせ点の 2 つの入力に入る（並列な枝）と、経路は 2 本", () => {
    const d = diagramOf([input("r"), branch("b"), sum("s", "++"), output("y")], ["r>b", "b>s.in0", "b>s.in1", "s>y"]);
    expect(tf(derive(d, "r", toOutput("y")))).toBe("2");
  });

  it("加え合わせ点の出力が自分の入力に戻る（自己ループ）", () => {
    const d = diagramOf([input("r"), sum("s", "+-"), branch("b"), output("y")], ["r>s.in0", "s>b", "b>y", "b>s.in1"]);
    expect(tf(derive(d, "r", toOutput("y")))).toBe("\\frac{1}{2}");
  });

  it("ループゲインがちょうど 1 なら Δ = 0 として知らせる", () => {
    const d = diagramOf([input("r"), sum("s", "++"), branch("b"), output("y")], ["r>s.in0", "s>b", "b>y", "b>s.in1"]);
    expect(derive(d, "r", toOutput("y")).error).toContain("Δ = 0");
  });

  it("入力から出力へ経路がなければ 0", () => {
    const d = diagramOf([input("r"), input("u"), block("g", "G"), output("y")], ["u>g", "g>y"]);
    const result = derive(d, "r", toOutput("y"));
    expect(tf(result)).toBe("0");
    expect(result.result?.paths).toEqual([]);
  });

  it("出力が未接続ならエラーと、未接続の指摘を返す", () => {
    const d = diagramOf([input("r"), output("y")], []);
    const result = derive(d, "r", toOutput("y"));
    expect(result.error).toContain("つながっていません");
    expect(result.issues).toHaveLength(1);
  });

  it("経路の強調表示には、入力端子から出力端子までの線とノードを含める", () => {
    const path = derive(sampleDiagram, "r", toOutput("y")).result!.paths[0];
    expect(new Set(path.elements.nodes)).toEqual(new Set(["r", "s", "g", "b", "y"]));
    expect(new Set(path.elements.wires)).toEqual(new Set(["w1", "w2", "w3", "w4"]));
  });
});
