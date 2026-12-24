// 1 つの軸（subplot の 1 つ）のデータから、uPlot の設定とデータを作る。
// どの線も x が増える順に並んでいれば、時系列向けの描き方（mode 1。点が多いと画素ごとに間引いて描く）にする。
// そうでない線（plot(cos(t), sin(t)) の円など）があれば、点を並んだ順につなぐ描き方（mode 2）にする。
// 対数の軸では、0 以下の値は描かない（MATLAB と同じ）。

import uPlot from "uplot";
import type { Axes, LineStyle } from "../backend";
import { degreeTicks, equalRanges } from "./extras";
import { DEFAULT_DIGITS, formatValue, linearTicks, multiples, TICK_STEPS, tickLabels } from "./ticks";
import { MARKER_RADIUS, markerPaths, markerShape } from "./markers";

// MATLAB の既定の色の順番
export const COLOR_ORDER = ["#0072BD", "#D95319", "#EDB120", "#7E2F8E", "#77AC30", "#4DBEEE", "#A2142F"];

const NAMED_COLORS: Record<string, string> = {
  r: "#FF0000",
  g: "#00FF00",
  b: "#0000FF",
  c: "#00FFFF",
  m: "#FF00FF",
  y: "#FFFF00",
  k: "#000000",
  w: "#FFFFFF",
};

export const DASHES: Record<string, number[] | undefined> = { "-": undefined, "--": [8, 5], ":": [2, 4], "-.": [8, 4, 2, 4] };

const LINE_WIDTH = 1.5;
// 題の高さ（styles.css の .u-title と合わせる）。軸の名前は uPlot の高さの中に入る
const TITLE_HEIGHT = 20;
// 軸の目盛りの数と名前の高さ。文書の領域が低くても、グラフを広く描けるように詰める
const X_AXIS_SIZE = 26;
const LABEL_SIZE = 18;
// 横軸の「×10ᵏ」の段の高さ
const SCALE_HEIGHT = 14;
const LEGEND_HEIGHT = 30;

export function strictlyIncreasing(xs: readonly (number | null)[]): boolean {
  for (let i = 0; i < xs.length; i++) {
    const x = xs[i];
    if (x === null || (i > 0 && x <= (xs[i - 1] as number))) return false;
  }
  return true;
}

// 色: MATLAB の 1 文字の名前か #RRGGBB（伝達関数の図で、系ごとに色をそろえるときに使う）。なければ色の順番
export function colorOf(style: LineStyle, index: number): string {
  const c = style.color;
  if (c && NAMED_COLORS[c]) return NAMED_COLORS[c];
  if (c && /^#[0-9a-fA-F]{6}$/.test(c)) return c;
  return COLOR_ORDER[index % COLOR_ORDER.length];
}

export function seriesLabel(axes: Axes, index: number): string {
  return axes.series[index].label ?? `data${index + 1}`;
}

// 対数の軸では 0 以下を描かない
const visible = (v: number | null, log: boolean): number | null => (v === null || (log && v <= 0) ? null : v);

/** stem: 各点から 0（対数の軸なら下端）まで縦の線を引く */
export const stemPaths: uPlot.Series.PathBuilder = (u, seriesIdx, idx0, idx1) => {
  const stroke = new Path2D();
  const data = u.data as unknown as (number | null)[][] | (number | null)[][][];
  // mode 2 では、線ごとに [x の列, y の列] を持つ
  const mode2 = Array.isArray((data[seriesIdx] as unknown[] | null)?.[0]);
  const xs = (mode2 ? (data[seriesIdx] as (number | null)[][])[0] : data[0]) as (number | null)[];
  const ys = (mode2 ? (data[seriesIdx] as (number | null)[][])[1] : data[seriesIdx]) as (number | null)[];
  const yScale = u.scales.y;
  const baseValue = Math.min(Math.max(yScale.distr === 3 ? (yScale.min ?? 1) : 0, yScale.min ?? 0), yScale.max ?? 0);
  const base = u.valToPos(baseValue, "y", true);
  for (let i = idx0; i <= idx1; i++) {
    const x = xs[i];
    const y = ys[i];
    if (x == null || y == null) continue;
    const px = u.valToPos(x, "x", true);
    stroke.moveTo(px, base);
    stroke.lineTo(px, u.valToPos(y, "y", true));
  }
  return { stroke, fill: null, clip: null, band: null, gaps: null, flags: 0 } as unknown as uPlot.Series.Paths;
};

// データの範囲（拡大の情報がないときに使う）
export function dataRange(axes: Axes, y: boolean): [number, number] {
  const log = (y ? axes.yscale : axes.xscale) === "log";
  const limit = y ? axes.ylim : axes.xlim;
  if (limit) return limit;
  const values = axes.series.flatMap((s) => (y ? s.y : s.x)).filter((v): v is number => v !== null && Number.isFinite(v) && (!log || v > 0));
  if (values.length === 0) return log ? [1, 10] : [0, 1];
  let lo = Math.min(...values);
  let hi = Math.max(...values);
  if (lo === hi) {
    lo = log ? lo / 10 : lo - 1;
    hi = log ? hi * 10 : hi + 1;
  }
  return [lo, hi];
}

/** 拡大していないときに画面に出る範囲。横はデータの幅いっぱい、縦は少し余白を取る（uPlot と同じ） */
export function defaultRange(axes: Axes): { x: [number, number]; y: [number, number] } {
  const [x, y] = [dataRange(axes, false), dataRange(axes, true)];
  if (axes.ylim || axes.equal) return { x, y };
  const padded = axes.yscale === "log" ? uPlot.rangeLog(y[0], y[1], 10, true) : uPlot.rangeNum(y[0], y[1], 0.1, true);
  return { x, y: [padded[0] ?? y[0], padded[1] ?? y[1]] };
}

export type PlotConfig = { options: uPlot.Options; data: uPlot.AlignedData; mode: 1 | 2 };

const TICK_FONT = '12px system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, "Noto Sans", sans-serif';

// 目盛りの数値の幅 [px]
function labelWidth(u: uPlot, labels: readonly string[]): number {
  u.ctx.save();
  u.ctx.font = TICK_FONT;
  const width = Math.max(0, ...labels.map((s) => u.ctx.measureText(s).width));
  u.ctx.restore();
  return Math.ceil(width);
}

/** digits は目盛りの数値の有効数字（描くたびに読むので、変えたら u.redraw(false, true) で描き直せる） */
export function plotConfig(axes: Axes, width: number, height: number, digits: () => number = () => DEFAULT_DIGITS): PlotConfig {
  const logX = axes.xscale === "log";
  const logY = axes.yscale === "log";
  const series = axes.series.map((s) => ({
    ...s,
    x: s.x.map((v) => visible(v, logX)),
    y: s.y.map((v) => visible(v, logY)),
  }));
  const mode = series.every((s) => strictlyIncreasing(s.x.filter((v) => v !== null))) ? 1 : 2;
  const showLegend = axes.legend && series.length > 0;
  const plotHeight = Math.max(
    80,
    height - (axes.title ? TITLE_HEIGHT : 0) - (showLegend ? LEGEND_HEIGHT : 0),
  );

  const uSeries: uPlot.Series[] = series.map((s, i) => {
    const color = colorOf(s.style, i);
    const noLine = s.style.line === null;
    const showPoints = s.style.marker !== null || noLine || s.kind === "stem";
    let paths: uPlot.Series.PathBuilder | undefined;
    if (noLine) paths = () => null;
    else if (s.kind === "stem") paths = stemPaths;
    else if (s.kind === "stairs") paths = uPlot.paths.stepped!({ align: 1 });
    else if (mode === 2) paths = uPlot.paths.linear!();
    return {
      label: seriesLabel(axes, i),
      stroke: color,
      width: noLine ? 0 : LINE_WIDTH,
      dash: noLine ? undefined : DASHES[s.style.line ?? "-"],
      paths,
      points:
        s.style.marker !== null
          ? { show: true, size: 2 * MARKER_RADIUS, width: LINE_WIDTH, stroke: color, fill: color, paths: markerPaths(markerShape(s.style.marker)) }
          : { show: showPoints, size: 6, stroke: color, fill: s.kind === "stem" ? "#ffffff" : color },
      ...(mode === 2 ? { facets: [{ scale: "x", auto: true }, { scale: "y", auto: true }] } : {}),
    } as uPlot.Series;
  });

  const scale = (log: boolean, range: [number, number] | null): uPlot.Scale => ({
    time: false,
    auto: range === null,
    ...(log ? { distr: 3, log: 10 } : {}),
    ...(range ? { range: [range[0], range[1]] as uPlot.Range.MinMax } : {}),
  });
  const scales: uPlot.Scales = { x: scale(logX, axes.xlim), y: scale(logY, axes.ylim) };
  // axis equal: 描く領域の大きさ（u.bbox）に合わせて、縦と横の 1 目盛りの長さをそろえた範囲にする
  if (axes.equal && !logX && !logY) {
    const base = { x: dataRange(axes, false), y: dataRange(axes, true) };
    const fit = (u: uPlot) => equalRanges(base.x, base.y, u.bbox.width, u.bbox.height);
    scales.x = { time: false, auto: true, range: (u) => fit(u).x };
    scales.y = { time: false, auto: true, range: (u) => fit(u).y };
  }
  const grid = { show: axes.grid, stroke: "#e5e5e5", width: 1 };

  // 目盛りの数値の書式（横、縦）。対数の軸でも、書式があればそれで書く
  const formats = [axes.xtickFormat, axes.ytickFormat];
  const formatted = (format: string | null): uPlot.Axis => (format ? { values: (_u, splits) => splits.map((v) => (v == null ? "" : formatValue(format, v))) } : {});
  // 数の軸（対数でない軸）の目盛りと数値
  // scales10 は、軸の端にまとめて書く「×10ᵏ」（横、縦）。目盛りの数値を作るたびに変わる
  const scales10 = ["", ""];
  const numeric: uPlot.Axis = {
    font: TICK_FONT,
    incrs: () => TICK_STEPS,
    splits: (_u, _i, min, max, step) => multiples(min, max, step),
    values: (_u, splits, axis) => {
      const { labels, scale } = tickLabels(splits, digits(), formats[axis]);
      scales10[axis] = scale;
      return labels;
    },
  };

  const xLabelWidth = (u: uPlot, min: number, max: number) => labelWidth(u, tickLabels(linearTicks(min, max), digits(), axes.xtickFormat).labels);
  // 横軸の右端の数値（中央ぞろえ）が切れないように、右を空ける
  const rightPadding = (u: uPlot) => {
    const { min, max } = u.scales.x;
    if (min == null || max == null) return 16;
    // 対数の軸の数値は、書式がなければ短い（0.01、100 など）
    const width = !logX ? xLabelWidth(u, min, max) : axes.xtickFormat ? labelWidth(u, [min, max].map((v) => formatValue(axes.xtickFormat!, v))) : 0;
    return Math.max(16, Math.ceil(width / 2) + 4);
  };

  const options: uPlot.Options = {
    padding: [null, rightPadding, null, null],
    mode,
    width,
    height: plotHeight,
    title: axes.title || undefined,
    scales,
    series: [mode === 2 ? null : { label: "x" }, ...uSeries] as uPlot.Series[],
    axes: [
      {
        label: axes.xlabel || undefined,
        // 名前がなければ、「×10ᵏ」を書く段を足す（名前があれば、同じ段の右端に書く）
        size: () => X_AXIS_SIZE + (scales10[0] && !axes.xlabel ? SCALE_HEIGHT : 0),
        labelSize: LABEL_SIZE,
        gap: 3,
        stroke: "#333",
        grid,
        ticks: { stroke: "#999", width: 1, size: 5 },
        // 隣の数値と重ならないように、長いときは目盛りの間を空ける
        ...(logX ? formatted(axes.xtickFormat) : { ...numeric, space: (u: uPlot, _i: number, min: number, max: number) => Math.max(50, xLabelWidth(u, min, max) + 16) }),
      },
      {
        label: axes.ylabel || undefined,
        labelSize: LABEL_SIZE,
        // 目盛りの間隔の下限（既定の 50 では、低いグラフに 1 つしか出ない）
        space: 24,
        stroke: "#333",
        grid,
        ticks: { stroke: "#999", width: 1 },
        // 数値が長ければ、その分だけ左を空ける（決まるまでに何度か呼ばれるので、2 度目からは広げるだけ）
        size: (u: uPlot, values: string[] | null, i: number, cycle: number) => {
          const needed = Math.max(50, labelWidth(u, values ?? []) + 17);
          const now = (u.axes[i] as { _size?: number })._size ?? 0;
          return cycle > 1 ? Math.max(needed, now) : needed;
        },
        ...(logY ? formatted(axes.ytickFormat) : numeric),
        // 角度向きの目盛り（ボード線図の位相）
        ...(axes.ytickDegrees && !logY ? { splits: (_u: uPlot, _i: number, min: number, max: number) => degreeTicks(min, max) } : {}),
      },
    ],
    // 「×10ᵏ」を、縦軸は上の端、横軸は右の端の下に書く
    hooks: {
      draw: [
        (u) => {
          const ratio = uPlot.pxRatio;
          const { ctx, bbox } = u;
          ctx.save();
          ctx.font = TICK_FONT.replace("12px", `${12 * ratio}px`);
          ctx.fillStyle = "#333";
          ctx.textBaseline = "alphabetic";
          ctx.textAlign = "left";
          if (scales10[1]) ctx.fillText(scales10[1], bbox.left, bbox.top - 5 * ratio);
          ctx.textAlign = "right";
          if (scales10[0]) ctx.fillText(scales10[0], bbox.left + bbox.width, bbox.top + bbox.height + (X_AXIS_SIZE + 11) * ratio);
          ctx.restore();
        },
      ],
    },
    legend: { show: showLegend, live: mode === 1 },
    cursor: { drag: { x: true, y: true, uni: 20 } },
  };

  const data: uPlot.AlignedData = mode === 2 ? ([null, ...series.map((s) => [s.x, s.y])] as unknown as uPlot.AlignedData) : alignSeries(series);
  return { options, data, mode };
}

// mode 1 のデータ: x をまとめた 1 本の列と、各線の y。x のない所は undefined（線はつなぐ）、NaN は null（線を切る）
function alignSeries(series: { x: (number | null)[]; y: (number | null)[] }[]): uPlot.AlignedData {
  const xs = [...new Set(series.flatMap((s) => s.x.filter((v): v is number => v !== null)))].sort((a, b) => a - b);
  const position = new Map(xs.map((x, i) => [x, i]));
  const ys = series.map((s) => {
    const column: (number | null | undefined)[] = new Array(xs.length).fill(undefined);
    s.x.forEach((x, i) => {
      if (x !== null) column[position.get(x)!] = s.y[i];
    });
    return column;
  });
  return [xs, ...ys] as uPlot.AlignedData;
}
