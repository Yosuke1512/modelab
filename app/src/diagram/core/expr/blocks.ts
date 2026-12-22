// 図の中のブロックの式と、記号の扱い。SymPy での展開とボード線図の計算で共通に使う。

import type { Diagram } from "../model/types";
import { labelToTex } from "../tex/label";
import { ExprError, asIdentifier, parseExpr, type Expr } from "./parse";
import { identifierTex } from "./tex";

// 式を使えないブロック。表示は「ブロック {symbol} の{message}」
export type ExprProblem = { blockId: string; symbol: string; message: string };

// ブロックの記号 → 式。同じ記号のブロックが複数あれば、同じ式であることを求める
export function collectBlockExprs(diagram: Diagram): { exprs: Map<string, Expr>; problems: ExprProblem[] } {
  const found = new Map<string, { text: string; expr: Expr }>();
  const problems: ExprProblem[] = [];
  for (const node of diagram.nodes) {
    const text = node.kind === "block" ? node.expr?.trim() : undefined;
    if (node.kind !== "block" || !text) continue;
    try {
      const expr = parseExpr(text);
      const known = found.get(node.symbol);
      if (known && known.text !== text) {
        problems.push({ blockId: node.id, symbol: node.symbol, message: "式が、同じ記号の別のブロックの式と違います" });
      } else {
        found.set(node.symbol, { text, expr });
      }
    } catch (error) {
      const at = error instanceof ExprError ? `（${error.index + 1} 文字目）` : "";
      problems.push({ blockId: node.id, symbol: node.symbol, message: `式を読めません: ${(error as Error).message}${at}` });
    }
  }
  return { exprs: new Map([...found].map(([symbol, { expr }]) => [symbol, expr])), problems };
}

// 式のないブロックの記号を、変数としてどう扱うか（名前と TeX）。
// 1 つの変数として読める記号（例: "K_{p}"）は、式の中の同じ名前の変数（K_p）と同じものとして扱う
export function symbolVariable(symbol: string): { name: string; tex: string } {
  const name = asIdentifier(symbol);
  return name ? { name, tex: identifierTex(name) } : { name: symbol, tex: labelToTex(symbol) };
}

// 式に出てくる変数（名前 → TeX）
export function variablesOf(expr: Expr, into = new Map<string, string>()): Map<string, string> {
  switch (expr.type) {
    case "num":
      break;
    case "sym":
      into.set(expr.name, identifierTex(expr.name));
      break;
    case "add":
    case "mul":
      for (const arg of expr.args) variablesOf(arg, into);
      break;
    case "div":
      variablesOf(expr.num, into);
      variablesOf(expr.den, into);
      break;
    case "pow":
      variablesOf(expr.base, into);
      variablesOf(expr.exp, into);
      break;
    case "neg":
      variablesOf(expr.arg, into);
      break;
  }
  return into;
}
