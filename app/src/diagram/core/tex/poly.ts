// 多項式・伝達関数の TeX 表記。

import { isOne, isZero, type Factor, type Poly } from "../mason/poly";
import { labelToTex } from "./label";

function factorTex([symbol, exponent]: Factor): string {
  const tex = labelToTex(symbol);
  // 和や分数を含む記号は、積や累乗の中で紛れないよう括弧で囲む
  const compound = /[+-]/.test(tex) || (exponent > 1 && tex.includes("\\frac"));
  const base = compound ? `\\left(${tex}\\right)` : tex;
  return exponent > 1 ? `{${base}}^{${exponent}}` : base;
}

export function polyToTex(p: Poly): string {
  if (isZero(p)) return "0";
  return p
    .map((term, i) => {
      const body = term.factors.map(factorTex).join(" ");
      const abs = Math.abs(term.coef);
      const magnitude = body ? (abs === 1 ? body : `${abs} ${body}`) : String(abs);
      if (i === 0) return term.coef < 0 ? `-${magnitude}` : magnitude;
      return term.coef < 0 ? ` - ${magnitude}` : ` + ${magnitude}`;
    })
    .join("");
}

export function fractionTex(numerator: Poly, denominator: Poly): string {
  if (isZero(numerator)) return "0";
  if (isOne(denominator)) return polyToTex(numerator);
  return `\\frac{${polyToTex(numerator)}}{${polyToTex(denominator)}}`;
}
