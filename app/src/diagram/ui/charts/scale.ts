// グラフの目盛り。

// 目盛りの間隔の候補（小さい順）から、目盛りが maxCount 個以下になる最小の間隔を選び、
// 範囲をその間隔の倍数まで広げる
export function niceTicks(min: number, max: number, steps: readonly number[], maxCount = 6) {
  for (const step of steps) {
    let lo = Math.floor(min / step) * step;
    let hi = Math.ceil(max / step) * step;
    if (hi === lo) {
      lo -= step;
      hi += step;
    }
    if ((hi - lo) / step <= maxCount - 1 || step === steps[steps.length - 1]) {
      const ticks = Array.from({ length: Math.round((hi - lo) / step) + 1 }, (_, i) => lo + i * step);
      return { min: lo, max: hi, ticks };
    }
  }
  throw new Error("steps must not be empty");
}

export const DB_STEPS = [1, 2, 5, 10, 20, 40, 50, 100] as const;
export const DEG_STEPS = [15, 30, 45, 90, 180] as const;
// 1, 2, 5 × 10^k（時間や応答の値の目盛り）
export const GENERIC_STEPS = Array.from({ length: 13 }, (_, i) => i - 5).flatMap((k) => [1, 2, 5].map((m) => m * 10 ** k));

// 10 のべき乗の目盛り（指数）
export function decadeExponents(min: number, max: number): number[] {
  const lo = Math.ceil(Math.log10(min) - 1e-9);
  const hi = Math.floor(Math.log10(max) + 1e-9);
  return Array.from({ length: Math.max(0, hi - lo + 1) }, (_, i) => lo + i);
}

// 10^k の目盛りの表記。0.001〜10000 は小数・整数で、それ以外は 1e5 のように書く
export function formatDecade(k: number): string {
  if (k < -3 || k > 4) return `1e${k}`;
  return k < 0 ? (10 ** k).toFixed(-k) : String(10 ** k);
}

// 有効数字 3 桁
export const formatNumber = (v: number) => String(Number(v.toPrecision(3)));

// パラメータのスライドバー。位置は値の常用対数で、10^LOG_SLIDER.min 〜 10^LOG_SLIDER.max を動かせる
export const LOG_SLIDER = { min: -3, max: 3, step: 0.01 } as const;

// 値 → スライドバーの位置。範囲の外は端に寄せ、0 以下や数値でないものは左端にする
export function toSliderPosition(value: number): number {
  if (!(value > 0)) return LOG_SLIDER.min;
  return Math.min(LOG_SLIDER.max, Math.max(LOG_SLIDER.min, Math.log10(value)));
}

// スライドバーの位置 → 入力欄に入れる文字列（有効数字 3 桁）
export const fromSliderPosition = (position: number) => formatNumber(10 ** position);
