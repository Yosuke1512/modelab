// ステップ応答の特性値と、定常偏差。
// 特性値は、画面に描く時間の範囲とは別に、極から決めた「十分に整定するまでの時間」を十分細かく計算して求める。

import * as C from "./complex";
import type { Rational } from "./rational";
import { isStable, transferPoles } from "./roots";
import { timeResponse } from "./time";

export type StepCharacteristics = {
  finalValue: number; // y(∞) = T(0)
  delayTime?: number; // 遅れ時間: 定常値の 50% に達するまで
  riseTime?: number; // 立ち上がり時間: 定常値の 10% から 90% まで
  peakTime?: number; // 行き過ぎ時間: 最大値をとるまで（行き過ぎがなければ undefined）
  overshootPercent: number; // 行き過ぎ量 [%]（行き過ぎがなければ 0）
  settlingTime2?: number; // 整定時間: 定常値の ±2% に収まるまで
  settlingTime5?: number; // 整定時間: 定常値の ±5% に収まるまで
};

export type ResponseAnalysis = {
  poles: C.Complex[];
  stable: boolean;
  step?: StepCharacteristics; // 安定なときだけ
  rampError?: number; // ランプ入力の定常偏差 lim (r − y)。安定なときだけ（追従できなければ Infinity）
};

// 整定しきるまでを見る長さ（最も遅い極の時定数の何倍か）
const SETTLE_FACTOR = 25;
// 最も速い極の周期・時定数あたりの点の数
const POINTS_PER_FAST_SCALE = 40;
const MIN_POINTS = 4000;
const MAX_POINTS = 200_000;

// v が level を最初に越える（下から上へ）時刻を、隣り合う点の間で線形補間して求める
function firstCrossing(t: number[], v: number[], level: number): number | undefined {
  for (let i = 1; i < v.length; i++) {
    if (v[i - 1] < level && v[i] >= level) return t[i - 1] + ((level - v[i - 1]) / (v[i] - v[i - 1])) * (t[i] - t[i - 1]);
  }
  return v[0] >= level ? 0 : undefined;
}

// 定常値の ±band の範囲に入ったまま出なくなる時刻
function settlingTime(t: number[], v: number[], band: number): number | undefined {
  let last = -1;
  for (let i = 0; i < v.length; i++) if (Math.abs(v[i] - 1) > band) last = i;
  if (last === v.length - 1) return undefined; // 計算した範囲では整定していない
  if (last < 0) return 0;
  const [a, b] = [Math.abs(v[last] - 1), Math.abs(v[last + 1] - 1)];
  return t[last] + ((a - band) / (a - b)) * (t[last + 1] - t[last]);
}

function stepCharacteristics(tf: Rational, poles: C.Complex[]): StepCharacteristics {
  const finalValue = tf.num[0] / tf.den[0];
  if (Math.abs(finalValue) < 1e-12) return { finalValue: 0, overshootPercent: 0 };

  const slowest = Math.min(...poles.map((p) => -p.re), Infinity);
  const fastest = Math.max(...poles.map(C.abs), 0);
  const horizon = Number.isFinite(slowest) && slowest > 0 ? SETTLE_FACTOR / slowest : 1;
  const points = Math.min(MAX_POINTS, Math.max(MIN_POINTS, Math.ceil((horizon * fastest * POINTS_PER_FAST_SCALE) / (2 * Math.PI))));
  const { t, y } = timeResponse(tf, "step", horizon, points + 1);
  const v = y.map((value) => value / finalValue); // 定常値を 1 とした値

  let peak = 0;
  for (let i = 1; i < v.length; i++) if (v[i] > v[peak]) peak = i;
  // 最大値の位置と値を、前後の点を通る放物線の頂点として、点の間隔より細かく求める
  let peakTime = t[peak];
  let peakValue = v[peak];
  if (peak > 0 && peak < v.length - 1) {
    const [a, b, c] = [v[peak - 1], v[peak], v[peak + 1]];
    const curvature = a - 2 * b + c;
    if (curvature < 0) {
      const shift = (0.5 * (a - c)) / curvature;
      peakTime += shift * (t[1] - t[0]);
      peakValue = b - 0.25 * (a - c) * shift;
    }
  }
  const overshoot = peakValue - 1;
  const t10 = firstCrossing(t, v, 0.1);
  const t90 = firstCrossing(t, v, 0.9);

  return {
    finalValue,
    delayTime: firstCrossing(t, v, 0.5),
    riseTime: t10 !== undefined && t90 !== undefined ? t90 - t10 : undefined,
    peakTime: overshoot > 1e-6 ? peakTime : undefined,
    overshootPercent: Math.max(0, overshoot) * 100,
    settlingTime2: settlingTime(t, v, 0.02),
    settlingTime5: settlingTime(t, v, 0.05),
  };
}

// ランプ入力の定常偏差: lim_{s→0} (1 − T(s)) / s。T(0) ≠ 1 なら偏差は時間とともに増え続ける
function rampError(tf: Rational): number {
  const [n0 = 0, n1 = 0] = tf.num;
  const [d0 = 0, d1 = 0] = tf.den;
  if (Math.abs(d0 - n0) > 1e-9 * Math.max(Math.abs(d0), 1)) return Infinity;
  return (d1 - n1) / d0;
}

export function analyzeResponse(tf: Rational): ResponseAnalysis {
  const poles = transferPoles(tf);
  const stable = isStable(poles);
  if (!stable) return { poles, stable };
  return { poles, stable, step: stepCharacteristics(tf, poles), rampError: rampError(tf) };
}
