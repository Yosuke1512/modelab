// 記号の形の伝達関数に各ブロックの式を代入し、SymPy に渡す依頼（構文木と記号表）を組み立てる。
// 記号は内部 ID（x0, x1, ...）に置き換えて渡す。SymPy の予約名（E, I など）や TeX の記号名と衝突しないように。

import { collectBlockExprs, symbolVariable, type ExprProblem } from "../core/expr/blocks";
import type { Expr } from "../core/expr/parse";
import { identifierTex } from "../core/expr/tex";
import type { Poly } from "../core/mason/poly";
import type { Diagram } from "../core/model/types";

export type CasExpr =
  | { type: "num"; value: string }
  | { type: "sym"; id: string }
  | { type: "add"; args: CasExpr[] }
  | { type: "mul"; args: CasExpr[] }
  | { type: "div"; num: CasExpr; den: CasExpr }
  | { type: "pow"; base: CasExpr; exp: CasExpr }
  | { type: "neg"; arg: CasExpr };

export type CasRequest = {
  numerator: CasExpr;
  denominator: CasExpr;
  symbols: { id: string; tex: string }[];
  // ラプラス変数 s の ID（式に s が出てこなければ省略）
  s?: string;
};

export type CasResult = { expanded: string; factored: string | null };

const LAPLACE = "s";

export function buildCasRequest(
  diagram: Diagram,
  numerator: Poly,
  denominator: Poly,
): { request?: CasRequest; problems: ExprProblem[] } {
  const { exprs, problems } = collectBlockExprs(diagram);
  if (problems.length > 0) return { problems };

  // 変数の名前 → ID。ブロックの記号（例: "K_{p}"）と式の中の変数（例: "K_p"）は、同じ名前なら同じ記号として扱う
  const symbols = new Map<string, { id: string; tex: string }>();
  const symbolRef = (name: string, tex: string): CasExpr => {
    let entry = symbols.get(name);
    if (!entry) {
      entry = { id: `x${symbols.size}`, tex };
      symbols.set(name, entry);
    }
    return { type: "sym", id: entry.id };
  };

  const fromExpr = (expr: Expr): CasExpr => {
    switch (expr.type) {
      case "num":
        return expr;
      case "sym":
        return symbolRef(expr.name, identifierTex(expr.name));
      case "add":
      case "mul":
        return { type: expr.type, args: expr.args.map(fromExpr) };
      case "div":
        return { type: "div", num: fromExpr(expr.num), den: fromExpr(expr.den) };
      case "pow":
        return { type: "pow", base: fromExpr(expr.base), exp: fromExpr(expr.exp) };
      case "neg":
        return { type: "neg", arg: fromExpr(expr.arg) };
    }
  };

  // 式のあるブロックは式に置き換え、式のないブロックは記号のまま残す
  const blockValue = (symbol: string): CasExpr => {
    const expr = exprs.get(symbol);
    if (expr) return fromExpr(expr);
    const { name, tex } = symbolVariable(symbol);
    return symbolRef(name, tex);
  };

  const fromPoly = (poly: Poly): CasExpr => ({
    type: "add",
    args: poly.map((term) => ({
      type: "mul",
      args: [
        { type: "num", value: String(term.coef) },
        ...term.factors.map(
          ([symbol, exponent]): CasExpr =>
            exponent === 1 ? blockValue(symbol) : { type: "pow", base: blockValue(symbol), exp: { type: "num", value: String(exponent) } },
        ),
      ],
    })),
  });

  const request: CasRequest = {
    numerator: fromPoly(numerator),
    denominator: fromPoly(denominator),
    symbols: [...symbols.values()],
  };
  const s = symbols.get(LAPLACE);
  if (s) request.s = s.id;
  return { request, problems };
}
