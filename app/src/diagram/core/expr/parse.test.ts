import { describe, expect, it } from "vitest";
import { ExprError, asIdentifier, parseExpr } from "./parse";
import { exprToTex } from "./tex";

const tex = (text: string) => exprToTex(parseExpr(text));

describe("parseExpr", () => {
  it("暗黙の掛け算を読む", () => {
    expect(tex("K/(s(s+1))")).toBe("\\frac{K}{s \\left(s + 1\\right)}");
    expect(tex("2s+1")).toBe("2 s + 1");
    expect(tex("Ts+1")).toBe("T s + 1");
    expect(tex("(s+1)(s+2)")).toBe("\\left(s + 1\\right) \\left(s + 2\\right)");
  });

  it("掛け算・割り算は左結合（1/2s は s/2 の意味）", () => {
    expect(parseExpr("1/2s")).toEqual({
      type: "mul",
      args: [{ type: "div", num: { type: "num", value: "1" }, den: { type: "num", value: "2" } }, { type: "sym", name: "s" }],
    });
  });

  it("添字付きの変数と TeX のコマンドを読む", () => {
    expect(tex("T_1 s + 1")).toBe("T_{1} s + 1");
    expect(tex("K_{p}")).toBe("K_{p}");
    expect(tex("T_12")).toBe("T_{12}");
    expect(tex("K_ps")).toBe("K_{p} s");
    expect(tex("\\omega_n^2/(s^2+2\\zeta\\omega_n s+\\omega_n^2)")).toBe(
      "\\frac{\\omega_{n}^{2}}{s^{2} + 2 \\zeta \\omega_{n} s + \\omega_{n}^{2}}",
    );
  });

  it("\\frac と波括弧、\\cdot を読む", () => {
    expect(tex("\\frac{K}{s+1}")).toBe("\\frac{K}{s + 1}");
    expect(tex("s^{2}")).toBe("s^{2}");
    expect(tex("2\\cdot 3")).toBe("2 \\cdot 3");
  });

  it("符号と累乗", () => {
    expect(tex("-s^2")).toBe("-s^{2}");
    expect(tex("s^-1")).toBe("s^{-1}");
    expect(tex("1 - (s+1)")).toBe("1 - \\left(s + 1\\right)");
    expect(tex("0.5s")).toBe("0.5 s");
  });

  it("読めない式は位置付きのエラーにする", () => {
    const errorOf = (text: string) => {
      try {
        parseExpr(text);
      } catch (e) {
        return e instanceof ExprError ? [e.message, e.index] : e;
      }
    };
    expect(errorOf("K/(s+1")).toEqual(["閉じ括弧「)」がありません", 6]);
    expect(errorOf("K+")).toEqual(["式が途中で終わっています", 2]);
    expect(errorOf("K)")).toEqual(["余分な文字があります", 1]);
    expect(errorOf("K#2")).toEqual(["使えない文字「#」があります", 1]);
  });
});

describe("asIdentifier", () => {
  it("1 つの変数だけなら正規化した名前を返す", () => {
    expect(asIdentifier("K_{p}")).toBe("K_p");
    expect(asIdentifier("G")).toBe("G");
    expect(asIdentifier("\\frac{1}{s}")).toBeUndefined();
    expect(asIdentifier("Kp")).toBeUndefined();
  });
});
