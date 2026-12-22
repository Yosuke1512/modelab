// 式の構文木 → TeX。プロパティパネルで、入力した式をどう読んだかを確認するのに使う。

import type { Expr } from "./parse";

// 変数の正規化した名前 → TeX（"T_12" → "T_{12}"、"\omega_n" → "\omega_{n}"）
export function identifierTex(name: string): string {
  const [base, sub] = name.split("_");
  return sub ? `${base}_{${sub}}` : base;
}

const paren = (tex: string) => `\\left(${tex}\\right)`;

export function exprToTex(expr: Expr): string {
  switch (expr.type) {
    case "num":
      return expr.value;
    case "sym":
      return identifierTex(expr.name);
    case "add":
      return expr.args
        .map((arg, i) => {
          if (arg.type === "neg") return `${i === 0 ? "-" : " - "}${termTex(arg.arg)}`;
          return i === 0 ? termTex(arg) : ` + ${termTex(arg)}`;
        })
        .join("");
    case "mul":
      return expr.args
        .map((arg, i) => {
          const tex = arg.type === "add" || arg.type === "neg" ? paren(exprToTex(arg)) : exprToTex(arg);
          // 数どうしが並ぶと区別できないので \cdot を入れる
          const needsDot = i > 0 && arg.type === "num" && expr.args[i - 1].type === "num";
          return i === 0 ? tex : `${needsDot ? " \\cdot " : " "}${tex}`;
        })
        .join("");
    case "div":
      return `\\frac{${exprToTex(expr.num)}}{${exprToTex(expr.den)}}`;
    case "pow": {
      const base = exprToTex(expr.base);
      const simple = expr.base.type === "num" || expr.base.type === "sym";
      return `${simple ? base : paren(base)}^{${exprToTex(expr.exp)}}`;
    }
    case "neg":
      return `-${termTex(expr.arg)}`;
  }
}

// 和の項として置くときの TeX（和そのものなら括弧で囲む）
const termTex = (expr: Expr) => (expr.type === "add" ? paren(exprToTex(expr)) : exprToTex(expr));
