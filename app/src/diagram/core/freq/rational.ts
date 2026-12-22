// 実数係数の多項式と有理関数（s の多項式の比）。時間応答の計算で、伝達関数を数値の係数で表すのに使う。

// 係数を s の昇べきに並べる（[a0, a1, a2] は a0 + a1 s + a2 s^2）
export type Polynomial = number[];
export type Rational = { num: Polynomial; den: Polynomial };

// 最大の係数に比べてこれより小さい係数は、計算誤差とみなして 0 にする
const RELATIVE_EPSILON = 1e-12;

const maxAbs = (p: Polynomial) => p.reduce((m, c) => Math.max(m, Math.abs(c)), 0);

// 高次側の（ほぼ）0 の係数を取り除く。0 多項式は [0]
export function trim(p: Polynomial): Polynomial {
  const tolerance = RELATIVE_EPSILON * maxAbs(p);
  let n = p.length;
  while (n > 1 && Math.abs(p[n - 1]) <= tolerance) n--;
  return p.slice(0, Math.max(n, 1));
}

export const degree = (p: Polynomial) => trim(p).length - 1;
export const isZero = (p: Polynomial) => p.every((c) => c === 0);

export function polyAdd(a: Polynomial, b: Polynomial): Polynomial {
  return Array.from({ length: Math.max(a.length, b.length) }, (_, i) => (a[i] ?? 0) + (b[i] ?? 0));
}

export const polyScale = (p: Polynomial, c: number): Polynomial => p.map((x) => x * c);

export function polyMul(a: Polynomial, b: Polynomial): Polynomial {
  const result = new Array<number>(a.length + b.length - 1).fill(0);
  a.forEach((x, i) => b.forEach((y, j) => (result[i + j] += x * y)));
  return result;
}

const polyEqual = (a: Polynomial, b: Polynomial) => a.length === b.length && a.every((x, i) => x === b[i]);

export const constant = (c: number): Rational => ({ num: [c], den: [1] });
export const laplace: Rational = { num: [0, 1], den: [1] };

export function add(a: Rational, b: Rational): Rational {
  // 分母が同じなら通分しない（次数が無駄に上がらないように）
  if (polyEqual(a.den, b.den)) return { num: polyAdd(a.num, b.num), den: a.den };
  return { num: polyAdd(polyMul(a.num, b.den), polyMul(b.num, a.den)), den: polyMul(a.den, b.den) };
}

export const neg = (a: Rational): Rational => ({ num: polyScale(a.num, -1), den: a.den });
export const mul = (a: Rational, b: Rational): Rational => ({ num: polyMul(a.num, b.num), den: polyMul(a.den, b.den) });

export function div(a: Rational, b: Rational): Rational {
  if (isZero(b.num)) throw new Error("0 で割っています");
  return { num: polyMul(a.num, b.den), den: polyMul(a.den, b.num) };
}

export function pow(base: Rational, exponent: number): Rational {
  if (!Number.isInteger(exponent)) throw new Error("s を含む式の整数でない累乗は扱えません");
  const b = exponent < 0 ? div(constant(1), base) : base;
  let result = constant(1);
  for (let i = 0; i < Math.abs(exponent); i++) result = mul(result, b);
  return result;
}

// 計算誤差の係数を取り除き、分子・分母に共通する s のべき（原点の極と零点）を約して、分母の最高次の係数を 1 にする
export function normalize(r: Rational): Rational {
  let num = trim(r.num);
  let den = trim(r.den);
  if (isZero(num)) return { num: [0], den: [1] };
  const lowest = (p: Polynomial) => {
    const tolerance = RELATIVE_EPSILON * maxAbs(p);
    return p.findIndex((c) => Math.abs(c) > tolerance);
  };
  const k = Math.min(lowest(num), lowest(den));
  num = num.slice(k);
  den = den.slice(k);
  const lead = den[den.length - 1];
  return { num: polyScale(num, 1 / lead), den: polyScale(den, 1 / lead) };
}

// s に複素数を入れた値（テストや確認用）
export function evaluate(p: Polynomial, s: { re: number; im: number }) {
  let re = 0;
  let im = 0;
  for (let i = p.length - 1; i >= 0; i--) {
    [re, im] = [re * s.re - im * s.im + p[i], re * s.im + im * s.re];
  }
  return { re, im };
}
