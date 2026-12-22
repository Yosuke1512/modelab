import { describe, expect, it } from "vitest";
import { add, constant, mul, symbol } from "../core/mason/poly";
import { updateNode } from "../core/model/edit";
import { sampleDiagram } from "../core/model/sample";
import type { Diagram } from "../core/model/types";
import { buildCasRequest, type CasExpr } from "./request";

const G = symbol("G");
const H = symbol("H");
// サンプル図の Y/R = G / (1 + GH)
const numerator = G;
const denominator = add(constant(1), mul(G, H));

const withExpr = (diagram: Diagram, id: string, expr: string) => updateNode(diagram, id, "block", { expr });

// 構文木を読みやすい文字列にする（テスト用）
function show(e: CasExpr, names: Record<string, string>): string {
  switch (e.type) {
    case "num":
      return e.value;
    case "sym":
      return names[e.id];
    case "add":
      return `(${e.args.map((a) => show(a, names)).join(" + ")})`;
    case "mul":
      return e.args.map((a) => show(a, names)).join("*");
    case "div":
      return `${show(e.num, names)}/${show(e.den, names)}`;
    case "pow":
      return `${show(e.base, names)}^${show(e.exp, names)}`;
    case "neg":
      return `-${show(e.arg, names)}`;
  }
}

describe("buildCasRequest", () => {
  it("式のあるブロックは式に置き換え、式のないブロックは記号のまま残す", () => {
    const diagram = withExpr(sampleDiagram, "g", "K/(s(s+1))");
    const { request, problems } = buildCasRequest(diagram, numerator, denominator);
    expect(problems).toEqual([]);
    const names = Object.fromEntries(request!.symbols.map((s) => [s.id, s.tex]));
    expect(show(request!.numerator, names)).toBe("(1*K/s*(s + 1))");
    expect(show(request!.denominator, names)).toBe("(1 + 1*K/s*(s + 1)*H)");
    expect(request!.symbols.map((s) => s.tex)).toEqual(["K", "s", "H"]);
    expect(names[request!.s!]).toBe("s");
  });

  it("記号は内部 ID に置き換え、TeX 表記を対応づける", () => {
    const diagram = withExpr(sampleDiagram, "g", "\\omega_n^2/(s^2+2\\zeta\\omega_n s+\\omega_n^2)");
    const { request } = buildCasRequest(diagram, numerator, denominator);
    expect(request!.symbols).toEqual([
      { id: "x0", tex: "\\omega_{n}" },
      { id: "x1", tex: "s" },
      { id: "x2", tex: "\\zeta" },
      { id: "x3", tex: "H" },
    ]);
  });

  it("ブロックの記号と式の中の変数は、同じ名前なら同じ記号になる", () => {
    // H の記号を K_{p} にすると、G の式の中の K_p と同じ記号になる
    const diagram = updateNode(withExpr(sampleDiagram, "g", "K_p/s"), "h", "block", { symbol: "K_{p}" });
    const { request } = buildCasRequest(diagram, G, add(constant(1), mul(G, symbol("K_{p}"))));
    expect(request!.symbols.map((s) => s.tex)).toEqual(["K_{p}", "s"]);
  });

  it("式に s が出てこなければ s を指定しない", () => {
    const { request } = buildCasRequest(sampleDiagram, numerator, denominator);
    expect(request!.s).toBeUndefined();
  });

  it("読めない式や、同じ記号に違う式があれば、ブロックごとに知らせる", () => {
    const broken = withExpr(sampleDiagram, "g", "K/(s+1");
    expect(buildCasRequest(broken, numerator, denominator)).toEqual({
      problems: [{ blockId: "g", symbol: "G", message: "式を読めません: 閉じ括弧「)」がありません（7 文字目）" }],
    });

    const twoGs = withExpr(updateNode(withExpr(sampleDiagram, "g", "1/s"), "h", "block", { symbol: "G" }), "h", "2/s");
    expect(buildCasRequest(twoGs, numerator, denominator).problems).toEqual([
      { blockId: "h", symbol: "G", message: "式が、同じ記号の別のブロックの式と違います" },
    ]);
  });
});
