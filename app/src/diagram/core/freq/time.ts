// 時間応答（インパルス応答・ステップ応答・ランプ応答）。
// 入力のラプラス変換を掛けた F(s) = T(s) / s^k（インパルス k = 0、ステップ k = 1、ランプ k = 2）の
// インパルス応答 y(t) = C e^{At} B を、状態空間（可制御正準形）で求める。
// 遷移行列 e^{Ah} を一度だけ計算して x_{i+1} = e^{Ah} x_i と進めるので、数値積分の誤差は入らない。

import { degree, normalize, polyAdd, polyScale, type Rational } from "./rational";

export type ResponseKind = "impulse" | "step" | "ramp";

const INPUT_ORDER: Record<ResponseKind, number> = { impulse: 0, step: 1, ramp: 2 };

export type TimeResponse = {
  t: number[];
  y: number[];
  input?: number[]; // 入力 r(t)（インパルスは描かない）
  // t = 0 のインパルス成分 Dδ(t) の大きさ（分子と分母の次数が同じとき）
  impulseWeight: number;
};

export type Matrix = number[][];

const identity = (n: number): Matrix => Array.from({ length: n }, (_, i) => Array.from({ length: n }, (_, j) => (i === j ? 1 : 0)));

function matMul(a: Matrix, b: Matrix): Matrix {
  return a.map((row) => b[0].map((_, j) => row.reduce((sum, x, k) => sum + x * b[k][j], 0)));
}

const matScale = (a: Matrix, c: number): Matrix => a.map((row) => row.map((x) => x * c));
const matAdd = (a: Matrix, b: Matrix): Matrix => a.map((row, i) => row.map((x, j) => x + b[i][j]));

// 行列の指数関数 e^A。ノルムが小さくなるまで 2 で割ってからテイラー展開し、その回数だけ 2 乗する
export function expm(a: Matrix): Matrix {
  const n = a.length;
  const norm = Math.max(0, ...a.map((row) => row.reduce((sum, x) => sum + Math.abs(x), 0)));
  const squarings = norm > 0.5 ? Math.ceil(Math.log2(norm / 0.5)) : 0;
  const m = matScale(a, 1 / 2 ** squarings);
  let result = identity(n);
  let term = identity(n);
  for (let k = 1; k <= 20; k++) {
    term = matScale(matMul(term, m), 1 / k);
    result = matAdd(result, term);
  }
  for (let i = 0; i < squarings; i++) result = matMul(result, result);
  return result;
}

// 可制御正準形 x' = A x + B u, y = C x + D u（B = (0, …, 0, 1)）。D は直達項
export type StateSpace = { a: Matrix; c: number[]; d: number };

// 伝達関数の可制御正準形。分子の次数が分母より高い（プロパーでない）ときは例外を投げる
export function controllableForm(transfer: Rational): StateSpace {
  let { num, den } = normalize(transfer);
  const n = degree(den);
  if (degree(num) > n) throw new Error("分子の次数が分母の次数より高い（プロパーでない）ため、計算できません");

  // 分子と分母の次数が同じなら、定数（直達項）を分けて、残りを真にプロパーにする
  let d = 0;
  if (degree(num) === n && n >= 0) {
    d = num[n];
    num = polyAdd(num, polyScale(den, -d)).slice(0, n);
  }
  const a: Matrix = Array.from({ length: n }, (_, i) =>
    Array.from({ length: n }, (_, j) => (i === n - 1 ? -den[j] : j === i + 1 ? 1 : 0)),
  );
  const c = Array.from({ length: n }, (_, j) => num[j] ?? 0);
  return { a, c, d };
}

export function timeResponse(transfer: Rational, kind: ResponseKind, tEnd: number, points = 601): TimeResponse {
  // 分母に s^k を掛ける（係数を k 個ずらす）
  const shifted = { num: transfer.num, den: [...new Array<number>(INPUT_ORDER[kind]).fill(0), ...transfer.den] };
  const { a, c, d: impulseWeight } = controllableForm(shifted);
  const n = a.length;

  const t = Array.from({ length: points }, (_, i) => (tEnd * i) / (points - 1));
  const input = kind === "step" ? t.map(() => 1) : kind === "ramp" ? t.map((x) => x) : undefined;
  if (n === 0) return { t, y: t.map(() => 0), input, impulseWeight };

  const step = expm(matScale(a, tEnd / (points - 1)));

  const y: number[] = [];
  let x: number[] = Array.from({ length: n }, (_, i) => (i === n - 1 ? 1 : 0)); // x(0) = B
  for (let i = 0; i < points; i++) {
    y.push(c.reduce((sum, ci, j) => sum + ci * x[j], 0));
    x = step.map((row) => row.reduce((sum, v, j) => sum + v * x[j], 0));
  }
  return { t, y, input, impulseWeight };
}
