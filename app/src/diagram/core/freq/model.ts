// 記号の形の伝達関数を、文字パラメータの値を入れて数値で扱えるようにする（ボード線図と時間応答用）。
// SymPy は使わず、各ブロックの式を直接計算する。
//   evaluate: s に複素数を入れた値 T(s)（ボード線図）
//   rational: 係数が数値の、s の多項式の比としての T(s)（時間応答）

import { collectBlockExprs, symbolVariable, variablesOf, type ExprProblem } from "../expr/blocks";
import type { Expr } from "../expr/parse";
import type { Poly } from "../mason/poly";
import type { Diagram } from "../model/types";
import * as C from "./complex";
import * as R from "./rational";

export type Parameter = { name: string; tex: string };

export type FrequencyModel = {
  // 値を決める必要のある文字パラメータ（s 以外の変数と、式のないブロックの記号）
  parameters: Parameter[];
  // T(s)。values にないパラメータは 1 とみなす
  evaluate: (s: C.Complex, values: ReadonlyMap<string, number>) => C.Complex;
  // T(s) を s の多項式の比として求める。s の有理関数で表せない式（s を含む式の整数でない累乗など）では例外を投げる
  rational: (values: ReadonlyMap<string, number>) => R.Rational;
};

export const LAPLACE = "s";

// 式を計算するための演算（複素数と有理関数で共通に使う）
type Arithmetic<T> = {
  constant: (c: number) => T;
  variable: (name: string) => T;
  add: (a: T, b: T) => T;
  mul: (a: T, b: T) => T;
  div: (a: T, b: T) => T;
  neg: (a: T) => T;
  pow: (base: T, exponent: Expr) => T;
  powInt: (base: T, exponent: number) => T;
};

function evalExpr<T>(expr: Expr, ops: Arithmetic<T>): T {
  switch (expr.type) {
    case "num":
      return ops.constant(Number(expr.value));
    case "sym":
      return ops.variable(expr.name);
    case "add":
      return expr.args.map((arg) => evalExpr(arg, ops)).reduce(ops.add);
    case "mul":
      return expr.args.map((arg) => evalExpr(arg, ops)).reduce(ops.mul);
    case "div":
      return ops.div(evalExpr(expr.num, ops), evalExpr(expr.den, ops));
    case "pow":
      return ops.pow(evalExpr(expr.base, ops), expr.exp);
    case "neg":
      return ops.neg(evalExpr(expr.arg, ops));
  }
}

const parameterValue = (values: ReadonlyMap<string, number>, name: string) => values.get(name) ?? 1;

// s に複素数を入れて計算する。s を省略すると、s を含む式は扱えない（累乗の指数の計算用）
function complexOps(values: ReadonlyMap<string, number>, s?: C.Complex): Arithmetic<C.Complex> {
  const ops: Arithmetic<C.Complex> = {
    constant: (c) => C.complex(c),
    variable: (name) => {
      if (name !== LAPLACE) return C.complex(parameterValue(values, name));
      if (!s) throw new Error("累乗の指数に s を含む式は扱えません");
      return s;
    },
    add: C.add,
    mul: C.mul,
    div: C.div,
    neg: C.neg,
    pow: (base, exponent) => C.pow(base, evalExpr(exponent, ops)),
    powInt: (base, exponent) => C.pow(base, C.complex(exponent)),
  };
  return ops;
}

function rationalOps(values: ReadonlyMap<string, number>): Arithmetic<R.Rational> {
  return {
    constant: R.constant,
    variable: (name) => (name === LAPLACE ? R.laplace : R.constant(parameterValue(values, name))),
    add: R.add,
    mul: R.mul,
    div: R.div,
    neg: R.neg,
    pow: (base, exponent) => {
      const e = evalExpr(exponent, complexOps(values));
      if (e.im !== 0) throw new Error("累乗の指数が実数ではありません");
      return R.pow(base, e.re);
    },
    powInt: R.pow,
  };
}

export const compareNames = (a: Parameter, b: Parameter) => a.name.localeCompare(b.name, "en", { numeric: true });

export function buildFrequencyModel(
  diagram: Diagram,
  numerator: Poly,
  denominator: Poly,
): { model?: FrequencyModel; problems: ExprProblem[] } {
  const { exprs, problems } = collectBlockExprs(diagram);
  if (problems.length > 0) return { problems };

  // 各ブロックの記号の値の求め方。式があれば式を計算し、なければ記号そのものをパラメータにする
  const parameters = new Map<string, string>();
  const blocks = new Map<string, { expr: Expr } | { name: string }>();
  for (const term of [...numerator, ...denominator]) {
    for (const [symbol] of term.factors) {
      if (blocks.has(symbol)) continue;
      const expr = exprs.get(symbol);
      if (expr) {
        variablesOf(expr, parameters);
        blocks.set(symbol, { expr });
      } else {
        const { name, tex } = symbolVariable(symbol);
        parameters.set(name, tex);
        blocks.set(symbol, { name });
      }
    }
  }
  parameters.delete(LAPLACE);

  function evalPoly<T>(poly: Poly, ops: Arithmetic<T>): T {
    const block = (symbol: string) => {
      const b = blocks.get(symbol)!;
      return "expr" in b ? evalExpr(b.expr, ops) : ops.variable(b.name);
    };
    return poly.reduce(
      (sum, term) =>
        ops.add(
          sum,
          term.factors.reduce((acc, [symbol, e]) => ops.mul(acc, ops.powInt(block(symbol), e)), ops.constant(term.coef)),
        ),
      ops.constant(0),
    );
  }

  return {
    problems,
    model: {
      parameters: [...parameters].map(([name, tex]) => ({ name, tex })).sort(compareNames),
      evaluate: (s, values) => {
        const ops = complexOps(values, s);
        return C.div(evalPoly(numerator, ops), evalPoly(denominator, ops));
      },
      rational: (values) => {
        const ops = rationalOps(values);
        return R.normalize(R.div(evalPoly(numerator, ops), evalPoly(denominator, ops)));
      },
    },
  };
}
