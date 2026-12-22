import { describe, expect, it } from "vitest";
import { add, constant, mul, neg, symbol } from "../mason/poly";
import { fractionTex, polyToTex } from "./poly";

const G = symbol("G_1");
const H = symbol("H");

describe("polyToTex", () => {
  it("項を符号付きで並べる", () => {
    expect(polyToTex(add(constant(1), mul(G, H)))).toBe("1 + G_{1} H");
    expect(polyToTex(add(constant(1), neg(mul(G, H))))).toBe("1 - G_{1} H");
    expect(polyToTex(neg(mul(G, H)))).toBe("-G_{1} H");
  });

  it("係数と指数を付ける", () => {
    expect(polyToTex(add(G, G))).toBe("2 G_{1}");
    expect(polyToTex(mul(G, G))).toBe("{G_{1}}^{2}");
  });

  it("和や分数を含む記号は括弧で囲む", () => {
    expect(polyToTex(mul(symbol("K+1"), H))).toBe("H \\left(K+1\\right)");
    expect(polyToTex(mul(symbol("\\frac{1}{s}"), symbol("\\frac{1}{s}")))).toBe("{\\left(\\frac{1}{s}\\right)}^{2}");
  });
});

describe("fractionTex", () => {
  it("分母が 1 なら分数にしない", () => {
    expect(fractionTex(G, constant(1))).toBe("G_{1}");
  });

  it("分子が 0 なら 0", () => {
    expect(fractionTex(constant(0), add(constant(1), G))).toBe("0");
  });

  it("分数にする", () => {
    expect(fractionTex(G, add(constant(1), mul(G, H)))).toBe("\\frac{G_{1}}{1 + G_{1} H}");
  });
});
