// ナイキスト線図のデータと、表示する範囲。

import { logspace } from "./bode";
import * as C from "./complex";

// 1 decade あたりの点の数。減衰の小さい系では共振の近くで位相が急に回るので、ボード線図より細かくする
export const NYQUIST_POINTS_PER_DECADE = 400;

// ω > 0 の T(jω)。ω < 0 の部分は実部が同じで虚部の符号が逆（係数が実数なので共役）
export type NyquistData = { w: number[]; re: number[]; im: number[] };

export function nyquist(response: (w: number) => C.Complex, wMin: number, wMax: number): NyquistData {
  const w = logspace(wMin, wMax, NYQUIST_POINTS_PER_DECADE);
  const values = w.map(response).map((v) => (C.isFinite(v) ? v : undefined));
  return { w, re: values.map((v) => v?.re ?? NaN), im: values.map((v) => v?.im ?? NaN) };
}

export type Extent = { xMin: number; xMax: number; yMin: number; yMax: number };

// 表示範囲に含める大きさの上限は、大きさの中央値のこの倍数まで（積分器で ω → 0 のとき遠くへ伸びる部分などを切る）
const MEDIAN_FACTOR = 3;
// 上限の最小値（-1 の周りは必ず見えるように）
const MIN_LIMIT = 1.5;
const PADDING = 0.1;

// 表示する範囲。-1 と原点を必ず含め、ω < 0 の部分も含める。
// 大きさの上限は「最大値」と「中央値の 3 倍」の小さい方にする。共振のピークのような有限の盛り上がりは全体を含め、
// 無限遠へ伸びる部分だけを切る
export function nyquistExtent(data: NyquistData): Extent {
  const points = data.re.flatMap((re, i) => (Number.isFinite(re) && Number.isFinite(data.im[i]) ? [{ re, im: data.im[i] }] : []));
  const magnitudes = points.map((p) => Math.hypot(p.re, p.im)).sort((a, b) => a - b);
  const median = magnitudes[Math.floor((magnitudes.length - 1) / 2)] ?? 0;
  const limit = Math.max(MIN_LIMIT, Math.min(magnitudes.at(-1) ?? 0, MEDIAN_FACTOR * median));
  const inside = points.filter((p) => Math.hypot(p.re, p.im) <= limit);
  const xs = [-1, 0, ...inside.map((p) => p.re)];
  const ys = [0, ...inside.flatMap((p) => [p.im, -p.im])];
  const [xMin, xMax, yMin, yMax] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const pad = PADDING * Math.max(xMax - xMin, yMax - yMin, 1);
  return { xMin: xMin - pad, xMax: xMax + pad, yMin: yMin - pad, yMax: yMax + pad };
}
