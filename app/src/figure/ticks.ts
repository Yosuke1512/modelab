// 数の軸の目盛りと、その数値の書き方。画面（uPlot）と SVG の書き出しで同じものを使う。

/** 目盛りの数値の有効数字の、既定と選べる範囲（設定ファイルの [plot] digits） */
export const DEFAULT_DIGITS = 2;
export const DIGIT_CHOICES = [1, 2, 3, 4, 5, 6, 7, 8];

// 1・2・5 × 10^k。2.5 刻みは 12.5 のように桁が増えるので使わない
const STEPS = [1, 2, 5];
export const TICK_STEPS = Array.from({ length: 61 }, (_, i) => i - 30).flatMap((k) => STEPS.map((m) => Number(`${m}e${k}`)));

/** 範囲の中の、step の倍数 */
export function multiples(min: number, max: number, step: number): number[] {
  const ticks: number[] = [];
  // k × step の浮動小数点の誤差（0.6000000000000001 など）は丸める
  for (let k = Math.ceil(min / step - 1e-9); k * step <= max + step * 1e-9; k++) ticks.push(k === 0 ? 0 : Number((k * step).toPrecision(12)));
  return ticks;
}

/** 範囲 [min, max] の中の、きりのよい目盛り（間が 7 つまで） */
export function linearTicks(min: number, max: number): number[] {
  const span = max - min;
  if (!(span > 0) || !Number.isFinite(span)) return [min];
  return multiples(min, max, TICK_STEPS.find((s) => span / s <= 7) ?? span);
}

const superscript = (k: number) => String(k).replace(/[-\d]/g, (c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[Number(c)]));

/**
 * 1 つの軸の目盛りの数値。いちばん大きい目盛りが有効数字 digits 桁になるように、小数点以下の桁を軸の中でそろえる。
 * 隣の目盛りと区別できない・丸めると位置とずれるときは、足りる分だけ桁を増やす。
 * 10 万以上か 0.001 未満の軸は、10ᵏ で割った数値にする。scale はその「×10ᵏ」で、軸の端に 1 度だけ書く（割らなければ空）。
 */
export function tickLabels(ticks: readonly number[], digits: number): { labels: string[]; scale: string } {
  const largest = Math.max(0, ...ticks.map(Math.abs));
  if (largest === 0 || !Number.isFinite(largest)) return { labels: ticks.map((v) => String(v)), scale: "" };
  const exponent = Math.floor(Math.log10(largest) + 1e-12);
  const step = ticks.length > 1 ? Math.min(...ticks.slice(1).map((v, i) => Math.abs(v - ticks[i]))) : largest;
  const write = (power: number) => {
    const scaled = ticks.map((v) => v / 10 ** power);
    const tolerance = (step / 10 ** power) * 1e-3;
    let decimals = Math.max(0, digits - 1 - (exponent - power));
    while (decimals < 12 && scaled.some((v) => Math.abs(Number(v.toFixed(decimals)) - v) > tolerance)) decimals++;
    return { decimals, labels: scaled.map((v) => (v === 0 ? "0" : v.toFixed(decimals))) };
  };
  if (exponent >= 5 || exponent < -3) {
    const scientific = write(exponent);
    // 大きい値の狭い範囲（1000002 と 1000004 など）は、そのまま書く方が短い
    if (exponent < 0 || exponent > 11 || scientific.decimals <= Math.max(4, digits - 1)) return { labels: scientific.labels, scale: `×10${superscript(exponent)}` };
  }
  return { labels: write(0).labels, scale: "" };
}
