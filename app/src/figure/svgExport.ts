// 図を SVG に書き出す。画面と同じく白地に描き、軸の範囲は画面で今見えている範囲（拡大・移動した後）を使う。
// PNG はこの SVG を画像にして作る（diagram/io/png.ts の svgToPng）。

import type { Axes, Figure } from "../backend";
import { decadeExponents, formatDecade } from "../diagram/ui/charts/scale";
import { MARKER_RADIUS, markerShape, markerSvg } from "./markers";
import { degreeTicks, equalRanges, marksSvg } from "./extras";
import { DEFAULT_DIGITS, formatValue, linearTicks, tickLabels } from "./ticks";
import { colorOf, DASHES, defaultRange, seriesLabel } from "./plotConfig";

export type AxesRange = { x: [number, number]; y: [number, number] };

const FONT = "Segoe UI, Hiragino Sans, Noto Sans JP, sans-serif";

const escape = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const round = (v: number) => Math.round(v * 100) / 100;

/** カーソルの位置の値（有効数字 4 桁） */
export function formatTick(v: number): string {
  if (v === 0) return "0";
  const a = Math.abs(v);
  if (a >= 1e5 || a < 1e-3) return v.toExponential(1).replace("e+", "e");
  return String(Number(v.toPrecision(4)));
}

function renderAxes(axes: Axes, given: AxesRange, left: number, top: number, width: number, height: number, clipId: string, showMarks: boolean, digits: number): string {
  const logX = axes.xscale === "log";
  const logY = axes.yscale === "log";
  const yTicksOf = (min: number, max: number) =>
    logY ? decadeExponents(min, max).map((k) => 10 ** k) : axes.ytickDegrees ? degreeTicks(min, max) : linearTicks(min, max);
  const labelsOf = (ticks: number[], log: boolean, format: string | null) => (log ? { labels: ticks.map((v) => (format ? formatValue(format, v) : formatDecade(Math.round(Math.log10(v))))), scale: "" } : tickLabels(ticks, digits, format));
  // 縦軸の数値が長ければ、その分だけ左を空ける
  const yNumbers = labelsOf(yTicksOf(given.y[0], given.y[1]), logY, axes.ytickFormat);
  const longest = Math.max(0, ...yNumbers.labels.map((s) => s.length));
  // 横軸の右端の数値（中央ぞろえ）が切れないように、右を空ける
  const xNumbers = logX ? { labels: axes.xtickFormat ? given.x.map((v) => formatValue(axes.xtickFormat!, v)) : [], scale: "" } : tickLabels(linearTicks(given.x[0], given.x[1]), digits, axes.xtickFormat);
  const longestX = Math.max(0, ...xNumbers.labels.map((s) => s.length));
  const margin = { left: Math.max(64, Math.ceil(longest * 7) + 8 + (axes.ylabel ? 24 : 4)), right: Math.max(16, Math.ceil(longestX * 3.5) + 4), top: axes.title ? 30 : yNumbers.scale ? 20 : 12, bottom: axes.xlabel ? 46 : xNumbers.scale ? 42 : 30 };
  const x0 = left + margin.left;
  const y0 = top + margin.top;
  const w = Math.max(10, width - margin.left - margin.right);
  const h = Math.max(10, height - margin.top - margin.bottom);
  // axis equal: 画面と縦横の比が違うので、SVG の領域に合わせて範囲を広げ直す
  const range = axes.equal && !logX && !logY ? equalRanges(given.x, given.y, w, h) : given;
  const tx = (v: number) => (logX ? Math.log10(v) : v);
  const ty = (v: number) => (logY ? Math.log10(v) : v);
  const [xmin, xmax] = range.x.map(tx) as [number, number];
  const [ymin, ymax] = range.y.map(ty) as [number, number];
  const px = (v: number) => x0 + ((tx(v) - xmin) / (xmax - xmin)) * w;
  const py = (v: number) => y0 + h - ((ty(v) - ymin) / (ymax - ymin)) * h;
  const out: string[] = [];

  // 目盛り（対数の軸は 10 のべき乗）
  const xTicks = logX ? decadeExponents(range.x[0], range.x[1]).map((k) => 10 ** k) : linearTicks(range.x[0], range.x[1]);
  const yTicks = yTicksOf(range.y[0], range.y[1]);
  const { labels: xLabels, scale: xScale } = labelsOf(xTicks, logX, axes.xtickFormat);
  const { labels: yLabels, scale: yScale } = labelsOf(yTicks, logY, axes.ytickFormat);
  // 「×10ᵏ」は、縦軸は上の端、横軸は右の端の下に 1 度だけ書く
  if (yScale) out.push(`<text x="${x0}" y="${y0 - 6}">${yScale}</text>`);
  if (xScale) out.push(`<text x="${x0 + w}" y="${y0 + h + 36}" text-anchor="end">${xScale}</text>`);
  if (axes.grid) {
    for (const v of xTicks) out.push(`<line x1="${round(px(v))}" y1="${y0}" x2="${round(px(v))}" y2="${y0 + h}" stroke="#e5e5e5"/>`);
    for (const v of yTicks) out.push(`<line x1="${x0}" y1="${round(py(v))}" x2="${x0 + w}" y2="${round(py(v))}" stroke="#e5e5e5"/>`);
  }
  for (const [i, v] of xTicks.entries()) {
    const x = round(px(v));
    out.push(`<line x1="${x}" y1="${y0 + h}" x2="${x}" y2="${y0 + h + 5}" stroke="#333"/>`);
    out.push(`<text x="${x}" y="${y0 + h + 18}" text-anchor="middle">${escape(xLabels[i])}</text>`);
  }
  for (const [i, v] of yTicks.entries()) {
    const y = round(py(v));
    out.push(`<line x1="${x0 - 5}" y1="${y}" x2="${x0}" y2="${y}" stroke="#333"/>`);
    out.push(`<text x="${x0 - 8}" y="${y + 4}" text-anchor="end">${escape(yLabels[i])}</text>`);
  }

  // 線（軸の範囲の外は切り取る）
  out.push(`<clipPath id="${clipId}"><rect x="${x0}" y="${y0}" width="${w}" height="${h}"/></clipPath>`);
  out.push(`<g clip-path="url(#${clipId})">`);
  axes.series.forEach((s, i) => {
    const color = colorOf(s.style, i);
    const dash = s.style.line && DASHES[s.style.line] ? ` stroke-dasharray="${DASHES[s.style.line]!.join(" ")}"` : "";
    const ok = (x: number | null, y: number | null): x is number => x !== null && y !== null && (!logX || x > 0) && (!logY || y > 0);
    const points = s.x.map((x, k) => [x, s.y[k]] as const);
    if (s.kind === "stem") {
      const base = logY ? py(range.y[0]) : py(Math.min(Math.max(0, range.y[0]), range.y[1]));
      for (const [x, y] of points) {
        if (!ok(x, y)) continue;
        out.push(`<line x1="${round(px(x))}" y1="${round(base)}" x2="${round(px(x))}" y2="${round(py(y!))}" stroke="${color}" stroke-width="1.5"/>`);
        out.push(`<circle cx="${round(px(x))}" cy="${round(py(y!))}" r="3" fill="#fff" stroke="${color}" stroke-width="1.5"/>`);
      }
      return;
    }
    if (s.style.line !== null) {
      // 線の切れ目（NaN）で分ける
      let path = "";
      let pen = false;
      let previousY: number | null = null;
      for (const [x, y] of points) {
        if (!ok(x, y)) {
          pen = false;
          continue;
        }
        if (pen && s.kind === "stairs" && previousY !== null) path += `H${round(px(x))}`;
        path += `${pen ? "L" : "M"}${round(px(x))},${round(py(y!))}`;
        pen = true;
        previousY = y;
      }
      if (path) out.push(`<path d="${path}" fill="none" stroke="${color}" stroke-width="1.5"${dash}/>`);
    }
    if (s.style.marker !== null) {
      const shape = markerShape(s.style.marker);
      for (const [x, y] of points) {
        if (ok(x, y)) out.push(markerSvg(shape, px(x), py(y!), MARKER_RADIUS, color));
      }
    }
  });
  if (showMarks) out.push(...marksSvg(axes, px, py, [x0, y0, w, h]));
  out.push(`</g>`);

  // 枠と文字
  out.push(`<rect x="${x0}" y="${y0}" width="${w}" height="${h}" fill="none" stroke="#333"/>`);
  if (axes.title) out.push(`<text x="${x0 + w / 2}" y="${top + 20}" text-anchor="middle" font-weight="600" font-size="14">${escape(axes.title)}</text>`);
  if (axes.xlabel) out.push(`<text x="${x0 + w / 2}" y="${y0 + h + 38}" text-anchor="middle">${escape(axes.xlabel)}</text>`);
  if (axes.ylabel) out.push(`<text transform="translate(${left + 16} ${y0 + h / 2}) rotate(-90)" text-anchor="middle">${escape(axes.ylabel)}</text>`);

  // 凡例（右上）
  if (axes.legend && axes.series.length > 0) {
    const rows = axes.series.map((s, i) => ({ color: colorOf(s.style, i), label: seriesLabel(axes, i), dash: s.style.line ? DASHES[s.style.line] : undefined }));
    const boxW = 40 + Math.max(...rows.map((r) => r.label.length)) * 8;
    const boxX = x0 + w - boxW - 8;
    out.push(`<rect x="${boxX}" y="${y0 + 8}" width="${boxW}" height="${rows.length * 18 + 8}" fill="#fff" stroke="#999"/>`);
    rows.forEach((r, k) => {
      const y = y0 + 22 + k * 18;
      const dash = r.dash ? ` stroke-dasharray="${r.dash.join(" ")}"` : "";
      out.push(`<line x1="${boxX + 6}" y1="${y - 4}" x2="${boxX + 28}" y2="${y - 4}" stroke="${r.color}" stroke-width="1.5"${dash}/>`);
      out.push(`<text x="${boxX + 34}" y="${y}">${escape(r.label)}</text>`);
    });
  }
  return out.join("\n");
}

/** 図全体の SVG。ranges は軸ごとの今の範囲（なければ、拡大していないときの範囲）。showMarks は特性値の点を描くか、digits は目盛りの数値の有効数字 */
export function figureToSvg(figure: Figure, ranges: (AxesRange | undefined)[], width = 800, height = 600, showMarks = false, digits = DEFAULT_DIGITS) {
  const cellW = width / figure.cols;
  const cellH = height / figure.rows;
  const parts = figure.axes.map((axes, i) => {
    const row = Math.floor((axes.position - 1) / figure.cols);
    const col = (axes.position - 1) % figure.cols;
    const range = ranges[i] ?? defaultRange(axes);
    return renderAxes(axes, range, col * cellW, row * cellH, cellW, cellH, `clip-${figure.id}-${i}`, showMarks, digits);
  });
  const svg = [
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="${FONT}" font-size="12" fill="#111">`,
    `<rect width="${width}" height="${height}" fill="#ffffff"/>`,
    ...parts,
    `</svg>`,
  ].join("\n");
  return { svg, width, height };
}
