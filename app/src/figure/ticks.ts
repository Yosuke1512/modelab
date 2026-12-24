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

const DEFAULT_PRECISION = 6;

// C の printf の %e（指数は 2 桁以上）
const exponential = (v: number, precision: number) => v.toExponential(precision).replace(/e([+-])(\d)$/, "e$10$2");

// %g: 有効数字 precision 桁で、短い方の形
function general(v: number, precision: number, keepZeros: boolean): string {
  const p = precision || 1;
  if (v === 0) return keepZeros ? v.toFixed(p - 1) : "0";
  const exponent = Number(v.toExponential(p - 1).split("e")[1]);
  const text = exponent < -4 || exponent >= p ? exponential(v, p - 1) : v.toFixed(Math.max(0, p - 1 - exponent));
  return keepZeros ? text : text.replace(/\.?0+(?=e|$)/, (zeros) => (zeros.startsWith(".") || text.split("e")[0].includes(".") ? "" : zeros));
}

const CONVERSION = /%(?:%|([-+ 0#,]*)(\d*)(?:\.(\d*))?([difgGeE]))/g;

/** printf の書式（xtickformat・ytickformat）で 1 つの数を書く。書式は Rust の側で確かめてある */
export function formatValue(format: string, value: number): string {
  return format.replace(CONVERSION, (whole, flags: string, width: string, precision: string | undefined, type: string | undefined) => {
    if (!type) return whole === "%%" ? "%" : whole;
    const digits = precision === undefined ? DEFAULT_PRECISION : Number(precision);
    const v = Math.abs(value);
    const integer = type === "d" || type === "i";
    let text: string;
    if (type === "f" && v < 1e21) text = v.toFixed(digits);
    else if (type === "e" || type === "E") text = exponential(v, digits);
    // 整数でない値の %d は、%g で書く
    else text = integer && Number.isInteger(v) && v < 1e21 ? v.toFixed(0) : general(v, integer ? DEFAULT_PRECISION : digits, flags.includes("#"));
    if (type === "E" || type === "G") text = text.toUpperCase();
    if (flags.includes(",")) text = text.replace(/^\d+/, (n) => n.replace(/\B(?=(\d{3})+$)/g, ","));
    // 丸めて 0 になった値に「-」は付けない
    const sign = value < 0 && /[1-9]/.test(text) ? "-" : flags.includes("+") ? "+" : flags.includes(" ") ? " " : "";
    const size = Number(width);
    if (flags.includes("-")) return (sign + text).padEnd(size);
    return flags.includes("0") ? sign + text.padStart(size - sign.length, "0") : (sign + text).padStart(size);
  });
}

// ×10ᵏ でまとめると意味がなくなる書式（整数、指数、桁区切り）。値をそのまま書く
const writesWholeValue = (format: string) => [...format.matchAll(CONVERSION)].some(([, flags, , precision, type]) => type && (/[dieE]/.test(type) || flags.includes(",") || (type === "f" && precision !== undefined && Number(precision) === 0)));

/**
 * 1 つの軸の目盛りの数値。いちばん大きい目盛りが有効数字 digits 桁になるように、小数点以下の桁を軸の中でそろえる。
 * 隣の目盛りと区別できない・丸めると位置とずれるときは、足りる分だけ桁を増やす。
 * format（xtickformat・ytickformat）があれば、桁数の代わりにその書式で書く。
 * 10 万以上か 0.001 未満の軸は、10ᵏ で割った数値にする。scale はその「×10ᵏ」で、軸の端に 1 度だけ書く（割らなければ空）。
 */
export function tickLabels(ticks: readonly number[], digits: number, format: string | null = null): { labels: string[]; scale: string } {
  if (format && writesWholeValue(format)) return { labels: ticks.map((v) => formatValue(format, v)), scale: "" };
  const largest = Math.max(0, ...ticks.map(Math.abs));
  if (largest === 0 || !Number.isFinite(largest)) return { labels: ticks.map((v) => (format ? formatValue(format, v) : String(v))), scale: "" };
  const exponent = Math.floor(Math.log10(largest) + 1e-12);
  const step = ticks.length > 1 ? Math.min(...ticks.slice(1).map((v, i) => Math.abs(v - ticks[i]))) : largest;
  const write = (power: number) => {
    const scaled = ticks.map((v) => v / 10 ** power);
    const tolerance = (step / 10 ** power) * 1e-3;
    let decimals = Math.max(0, digits - 1 - (exponent - power));
    while (decimals < 12 && scaled.some((v) => Math.abs(Number(v.toFixed(decimals)) - v) > tolerance)) decimals++;
    return { decimals, labels: format ? scaled.map((v) => formatValue(format, v)) : scaled.map((v) => (v === 0 ? "0" : v.toFixed(decimals))) };
  };
  if (exponent >= 5 || exponent < -3) {
    const scientific = write(exponent);
    // 大きい値の狭い範囲（1000002 と 1000004 など）は、そのまま書く方が短い
    if (exponent < 0 || exponent > 11 || scientific.decimals <= Math.max(4, digits - 1)) return { labels: scientific.labels, scale: `×10${superscript(exponent)}` };
  }
  return { labels: write(0).labels, scale: "" };
}
