import { describe, expect, it } from "vitest";
import { add, constant, isOne, isZero, mul, neg, product, symbol } from "./poly";

const G = symbol("G");
const H = symbol("H");

describe("poly", () => {
  it("同類項をまとめ、係数 0 の項を消す", () => {
    expect(add(mul(G, H), mul(H, G))).toEqual([{ coef: 2, factors: [["G", 1], ["H", 1]] }]);
    expect(isZero(add(G, neg(G)))).toBe(true);
  });

  it("同じ記号の積は指数にまとめる", () => {
    expect(mul(G, G)).toEqual([{ coef: 1, factors: [["G", 2]] }]);
  });

  it("次数の低い順に並べる", () => {
    const p = add(mul(G, H), constant(1), G);
    expect(p.map((t) => t.factors.length)).toEqual([0, 1, 2]);
  });

  it("記号は番号を数として並べる（G_2 は G_10 より前）", () => {
    expect(product([symbol("G_10"), symbol("G_2")])[0].factors.map(([s]) => s)).toEqual(["G_2", "G_10"]);
  });

  it("定数の判定", () => {
    expect(isOne(constant(1))).toBe(true);
    expect(isOne(G)).toBe(false);
    expect(isZero(constant(0))).toBe(true);
  });
});
