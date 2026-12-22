// 図のデータから、uPlot の設定とデータを作る。
// どの線も x が増える順に並んでいれば、時系列向けの描き方（mode 1。点が多いと画素ごとに間引いて描く）にする。
// そうでない線（plot(cos(t), sin(t)) の円など）があれば、点を並んだ順につなぐ描き方（mode 2）にする。

import type uPlot from "uplot";
import type { Figure, LineStyle } from "../backend";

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

const DASHES: Record<string, number[] | undefined> = { "-": undefined, "--": [8, 5], ":": [2, 4], "-.": [8, 4, 2, 4] };

const LINE_WIDTH = 1.5;
const TITLE_HEIGHT = 30;
const LEGEND_HEIGHT = 30;

export function strictlyIncreasing(xs: readonly (number | null)[]): boolean {
  for (let i = 0; i < xs.length; i++) {
    const x = xs[i];
    if (x === null || (i > 0 && x <= (xs[i - 1] as number))) return false;
  }
  return true;
}

export function colorOf(style: LineStyle, index: number): string {
  return (style.color && NAMED_COLORS[style.color]) || COLOR_ORDER[index % COLOR_ORDER.length];
}

export type PlotConfig = { options: uPlot.Options; data: uPlot.AlignedData; mode: 1 | 2 };

// linearPaths: uPlot.paths.linear()（mode 2 で点を順につなぐ。テストでは uPlot を読み込まないので外から渡す）
export function plotConfig(figure: Figure, width: number, height: number, linearPaths: uPlot.Series.PathBuilder): PlotConfig {
  const mode = figure.series.every((s) => strictlyIncreasing(s.x)) ? 1 : 2;
  const showLegend = figure.series.length > 1;
  const plotHeight = Math.max(
    100,
    height - (figure.title ? TITLE_HEIGHT : 0) - (showLegend ? LEGEND_HEIGHT : 0) - (figure.xlabel ? 20 : 0),
  );

  const series: uPlot.Series[] = figure.series.map((s, i) => {
    const color = colorOf(s.style, i);
    const showPoints = s.style.marker !== null || s.style.line === null;
    return {
      label: `線 ${i + 1}`,
      stroke: color,
      width: s.style.line === null ? 0 : LINE_WIDTH,
      dash: s.style.line === null ? undefined : DASHES[s.style.line],
      paths: s.style.line === null ? () => null : mode === 2 ? linearPaths : undefined,
      points: { show: showPoints, size: 6, stroke: color, fill: color },
      ...(mode === 2 ? { facets: [{ scale: "x", auto: true }, { scale: "y", auto: true }] } : {}),
    } as uPlot.Series;
  });

  const options: uPlot.Options = {
    mode,
    width,
    height: plotHeight,
    title: figure.title || undefined,
    scales: { x: { time: false, auto: true }, y: { auto: true } },
    series: [mode === 2 ? null : { label: "x" }, ...series] as uPlot.Series[],
    axes: [
      { label: figure.xlabel || undefined, stroke: "#333", grid: { stroke: "#e5e5e5" } },
      { label: figure.ylabel || undefined, stroke: "#333", grid: { stroke: "#e5e5e5" } },
    ],
    legend: { show: showLegend, live: mode === 1 },
    cursor: { drag: { x: true, y: true, uni: 20 } },
  };

  const data: uPlot.AlignedData =
    mode === 2
      ? ([null, ...figure.series.map((s) => [s.x, s.y])] as unknown as uPlot.AlignedData)
      : alignSeries(figure);
  return { options, data, mode };
}

// mode 1 のデータ: x をまとめた 1 本の列と、各線の y。x のない所は undefined（線はつなぐ）、NaN は null（線を切る）
function alignSeries(figure: Figure): uPlot.AlignedData {
  const xs = [...new Set(figure.series.flatMap((s) => s.x as number[]))].sort((a, b) => a - b);
  const position = new Map(xs.map((x, i) => [x, i]));
  const ys = figure.series.map((s) => {
    const column: (number | null | undefined)[] = new Array(xs.length).fill(undefined);
    s.x.forEach((x, i) => {
      column[position.get(x as number)!] = s.y[i];
    });
    return column;
  });
  return [xs, ...ys] as uPlot.AlignedData;
}
