// ボード線図のデータ（ゲイン [dB] と位相 [deg] を、対数間隔の角周波数で求める）。

import * as C from "./complex";

export type BodeData = {
  w: number[]; // 角周波数 [rad/s]
  magnitudeDb: number[]; // 求められない点（極の上など）は NaN
  phaseDeg: number[];
};

// 1 decade あたりの点の数
export const POINTS_PER_DECADE = 80;
// 位相の基準を決めるために、表示範囲より低い周波数側に余分に計算する decade 数
const LEAD_IN_DECADES = 3;

export function logspace(min: number, max: number, perDecade: number): number[] {
  const start = Math.log10(min);
  const count = Math.round((Math.log10(max) - start) * perDecade);
  return Array.from({ length: count + 1 }, (_, i) => 10 ** (start + i / perDecade));
}

// T(jω) の値からボード線図のデータを求める。
// 位相は隣の点との差が ±180° 以内になるようにつなげる（連続にする）。
// 何周目から始めるかは、低い周波数での傾きから決める: ゲインが 20k dB/dec で変わるなら
// T(jω) ≈ c (jω)^k なので、位相は 90k° 付近から始まる（例: 1/s² は +180° ではなく -180°）。
export function bode(response: (w: number) => C.Complex, wMin: number, wMax: number): BodeData {
  const ws = logspace(wMin / 10 ** LEAD_IN_DECADES, wMax, POINTS_PER_DECADE);
  const values = ws.map(response).map((v) => (C.isFinite(v) && C.abs(v) > 0 ? v : undefined));
  const magnitudeDb = values.map((v) => (v ? 20 * Math.log10(C.abs(v)) : NaN));

  const slope = magnitudeDb[POINTS_PER_DECADE] - magnitudeDb[0];
  const order = Number.isFinite(slope) ? Math.round(slope / 20) : 0;

  const phaseDeg: number[] = [];
  let previous: number | undefined;
  for (const v of values) {
    if (!v) {
      phaseDeg.push(NaN);
      continue;
    }
    const raw = (C.arg(v) * 180) / Math.PI;
    let phase: number;
    if (previous === undefined) {
      phase = raw + 360 * Math.round((90 * order - raw) / 360);
    } else {
      const step = raw - previous;
      phase = previous + step - 360 * Math.round(step / 360);
    }
    phaseDeg.push(phase);
    previous = phase;
  }

  const first = LEAD_IN_DECADES * POINTS_PER_DECADE;
  return { w: ws.slice(first), magnitudeDb: magnitudeDb.slice(first), phaseDeg: phaseDeg.slice(first) };
}
