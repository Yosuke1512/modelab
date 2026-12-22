// 実数係数の多項式の根（Durand–Kerner 法）と、伝達関数の極。

import * as C from "./complex";
import { degree, trim, type Polynomial, type Rational } from "./rational";

const MAX_ITERATIONS = 2000;

export function polyRoots(polynomial: Polynomial): C.Complex[] {
  const p = trim(polynomial);
  const n = degree(p);
  if (n < 1) return [];
  const a = p.map((c) => c / p[n]); // 最高次の係数を 1 にする
  const f = (z: C.Complex) => a.reduceRight((acc, c) => C.add(C.mul(acc, z), C.complex(c)), C.complex(0));

  // 初期値: 根の大きさの上限（コーシーの評価）の円周上に、対称にならないようにずらして並べる
  const radius = 1 + Math.max(...a.slice(0, n).map(Math.abs));
  let z = Array.from({ length: n }, (_, k) => {
    const angle = (2 * Math.PI * k) / n + 0.4;
    return C.complex(radius * Math.cos(angle), radius * Math.sin(angle));
  });

  for (let iteration = 0; iteration < MAX_ITERATIONS; iteration++) {
    let change = 0;
    z = z.map((zk, k) => {
      const denominator = z.reduce((acc, zj, j) => (j === k ? acc : C.mul(acc, C.add(zk, C.neg(zj)))), C.complex(1));
      const delta = C.div(f(zk), denominator);
      change = Math.max(change, C.abs(delta) / (1 + C.abs(zk)));
      return C.add(zk, C.neg(delta));
    });
    if (change < 1e-15) break;
  }
  // 計算誤差で付いたわずかな虚部は 0 にする
  return z.map((r) => (Math.abs(r.im) < 1e-9 * (1 + Math.abs(r.re)) ? C.complex(r.re) : r));
}

// 伝達関数の極。分子と分母に共通の因子が残っていることがあるので、零点と（ほぼ）一致する極は打ち消す
export function transferPoles(tf: Rational): C.Complex[] {
  const poles = polyRoots(tf.den);
  for (const zero of polyRoots(tf.num)) {
    const tolerance = 1e-5 * (1 + C.abs(zero));
    const i = poles.findIndex((p) => C.abs(C.add(p, C.neg(zero))) < tolerance);
    if (i >= 0) poles.splice(i, 1);
  }
  return poles.sort((a, b) => b.re - a.re || b.im - a.im);
}

// すべての極の実部が負なら安定（漸近安定）
export const isStable = (poles: C.Complex[]) =>
  poles.every((p) => p.re < -1e-9 * (1 + Math.max(1, ...poles.map(C.abs))));
