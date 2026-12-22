// 整数係数の多変数多項式。変数はブロックの記号（"G_1", "H" など）。
// メイソンの公式に出てくる量は、どれも「ブロック記号の積 × 整数」の和なので、この範囲で閉じる。

export type Factor = readonly [symbol: string, exponent: number];
export type Term = { coef: number; factors: readonly Factor[] };
// 正規化済み: 同類項はまとめ、係数 0 の項は除き、次数の低い順に並べる
export type Poly = readonly Term[];

const compareText = (a: string, b: string) => a.localeCompare(b, "en", { numeric: true });
const keyOf = (factors: readonly Factor[]) => factors.map(([s, e]) => `${s}^${e}`).join("\u0000");
const degree = (term: Term) => term.factors.reduce((n, [, e]) => n + e, 0);

function normalize(terms: Iterable<Term>): Poly {
  const byKey = new Map<string, Term>();
  for (const term of terms) {
    const key = keyOf(term.factors);
    byKey.set(key, { coef: (byKey.get(key)?.coef ?? 0) + term.coef, factors: term.factors });
  }
  return [...byKey.values()]
    .filter((term) => term.coef !== 0)
    .sort((a, b) => degree(a) - degree(b) || compareText(keyOf(a.factors), keyOf(b.factors)));
}

function mulFactors(a: readonly Factor[], b: readonly Factor[]): Factor[] {
  const exponents = new Map<string, number>();
  for (const [s, e] of [...a, ...b]) exponents.set(s, (exponents.get(s) ?? 0) + e);
  return [...exponents].sort(([x], [y]) => compareText(x, y));
}

export const constant = (c: number): Poly => normalize([{ coef: c, factors: [] }]);
export const symbol = (name: string): Poly => [{ coef: 1, factors: [[name, 1]] }];

export const add = (...polys: Poly[]): Poly => normalize(polys.flat());
export const neg = (p: Poly): Poly => p.map((term) => ({ ...term, coef: -term.coef }));
export const mul = (a: Poly, b: Poly): Poly =>
  normalize(a.flatMap((x) => b.map((y) => ({ coef: x.coef * y.coef, factors: mulFactors(x.factors, y.factors) }))));
export const product = (polys: Poly[]): Poly => polys.reduce(mul, constant(1));

export const isZero = (p: Poly) => p.length === 0;
export const isOne = (p: Poly) => p.length === 1 && p[0].coef === 1 && p[0].factors.length === 0;
