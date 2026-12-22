// 周波数応答の計算に使う複素数。

export type Complex = { re: number; im: number };

export const complex = (re: number, im = 0): Complex => ({ re, im });

export const add = (a: Complex, b: Complex): Complex => ({ re: a.re + b.re, im: a.im + b.im });
export const neg = (a: Complex): Complex => ({ re: -a.re, im: -a.im });
export const mul = (a: Complex, b: Complex): Complex => ({
  re: a.re * b.re - a.im * b.im,
  im: a.re * b.im + a.im * b.re,
});
export function div(a: Complex, b: Complex): Complex {
  const d = b.re * b.re + b.im * b.im;
  return { re: (a.re * b.re + a.im * b.im) / d, im: (a.im * b.re - a.re * b.im) / d };
}

export const abs = (a: Complex) => Math.hypot(a.re, a.im);
export const arg = (a: Complex) => Math.atan2(a.im, a.re);
export const isFinite = (a: Complex) => Number.isFinite(a.re) && Number.isFinite(a.im);

export function pow(base: Complex, exponent: Complex): Complex {
  // 整数乗は掛け算で求める（誤差が少なく、0 の負の累乗も Infinity になる）
  if (exponent.im === 0 && Number.isInteger(exponent.re)) {
    let result = complex(1);
    let b = base;
    for (let n = Math.abs(exponent.re); n > 0; n >>= 1) {
      if (n & 1) result = mul(result, b);
      b = mul(b, b);
    }
    return exponent.re < 0 ? div(complex(1), result) : result;
  }
  // それ以外は極形式で（主値）
  const r = abs(base);
  if (r === 0) return complex(0);
  const theta = arg(base);
  const logR = Math.log(r);
  const x = exponent.re * logR - exponent.im * theta;
  const y = exponent.re * theta + exponent.im * logR;
  return { re: Math.exp(x) * Math.cos(y), im: Math.exp(x) * Math.sin(y) };
}
