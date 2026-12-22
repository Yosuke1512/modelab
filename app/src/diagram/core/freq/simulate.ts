// 任意の入力信号（CSV で読み込んだ時系列など）に対する応答。
// サンプルの間の入力は直線でつなぎ（一次ホールド）、最初の時刻では静止している（状態 0）として、
// 状態空間（可制御正準形）を区間ごとに厳密に解く。区間の長さが同じなら遷移行列を使い回す。

import type { Rational } from "./rational";
import { controllableForm, expm, type Matrix } from "./time";

// 長さ h の区間で x_{k+1} = Φ x_k + Γ0 u_k + Γ1 (u_{k+1} − u_k) / h
type Discrete = { phi: Matrix; gamma0: number[]; gamma1: number[] };

// M = [[A, B, 0], [0, 0, 1], [0, 0, 0]] とすると、e^{Mh} の右上に Φ = e^{Ah}、
// Γ0 = ∫_0^h e^{A(h−τ)} B dτ、Γ1 = ∫_0^h e^{A(h−τ)} B τ dτ が現れる（u(τ) = u_k + v τ を状態に加えた形）
function discretize(a: Matrix, h: number): Discrete {
  const n = a.length;
  const m: Matrix = Array.from({ length: n + 2 }, (_, i) =>
    Array.from({ length: n + 2 }, (_, j) => {
      if (i < n && j < n) return a[i][j] * h;
      if (i === n - 1 && j === n) return h; // B
      if (i === n && j === n + 1) return h;
      return 0;
    }),
  );
  const e = expm(m).slice(0, n);
  return { phi: e.map((row) => row.slice(0, n)), gamma0: e.map((row) => row[n]), gamma1: e.map((row) => row[n + 1]) };
}

const dot = (a: number[], b: number[]) => a.reduce((sum, x, i) => sum + x * b[i], 0);

// 時刻 t（増える順）での入力 u に対する出力 y
export function simulate(transfer: Rational, t: readonly number[], u: readonly number[]): number[] {
  if (t.length !== u.length) throw new Error("時刻と入力の数が合いません");
  const { a, c, d } = controllableForm(transfer);
  const n = a.length;
  if (n === 0) return u.map((v) => d * v);

  const cache = new Map<string, Discrete>();
  const discreteOf = (h: number) => {
    // 等間隔のサンプルで、計算誤差だけ違う長さを同じものとして扱う
    const key = h.toPrecision(12);
    let result = cache.get(key);
    if (!result) {
      result = discretize(a, h);
      cache.set(key, result);
    }
    return result;
  };

  let x = new Array<number>(n).fill(0);
  const y = u.length > 0 ? [d * u[0]] : [];
  for (let k = 0; k + 1 < t.length; k++) {
    const h = t[k + 1] - t[k];
    if (!(h > 0)) throw new Error("時刻は増える順に並べてください");
    const { phi, gamma0, gamma1 } = discreteOf(h);
    const slope = (u[k + 1] - u[k]) / h;
    x = phi.map((row, i) => dot(row, x) + gamma0[i] * u[k] + gamma1[i] * slope);
    y.push(dot(c, x) + d * u[k + 1]);
  }
  return y;
}
