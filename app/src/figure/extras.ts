// 図の軸の付け足し: 角度向きの目盛り、縦と横の 1 目盛りの長さをそろえた範囲（axis equal）、特性値の点。
// 画面（uPlot）と SVG の書き出しで同じ計算を使う。

import uPlot from "uplot";
import type { Axes } from "../backend";
import { colorOf } from "./plotConfig";

const DEGREE_STEPS = [15, 30, 45, 90, 180, 360, 720, 1440];

/** 角度向きの目盛り（15・30・45・90・180・360° の倍数で、間が 5 つまで。0〜−180° なら 45° 刻み。MATLAB のボード線図と同じ） */
export function degreeTicks(min: number, max: number): number[] {
  const span = max - min;
  if (!(span > 0) || !Number.isFinite(span)) return [min];
  const step = DEGREE_STEPS.find((s) => span / s <= 5) ?? 10 ** Math.ceil(Math.log10(span / 5));
  const ticks: number[] = [];
  for (let k = Math.ceil(min / step - 1e-9); k * step <= max + step * 1e-9; k++) ticks.push(k * step);
  return ticks;
}

/** width × height の領域に範囲 x・y をすべて入れ、縦と横の 1 目盛りの長さ（値 / 画素）をそろえた範囲 */
export function equalRanges(x: [number, number], y: [number, number], width: number, height: number): { x: [number, number]; y: [number, number] } {
  if (!(width > 0 && height > 0)) return { x, y };
  const perPixel = Math.max((x[1] - x[0]) / width, (y[1] - y[0]) / height);
  if (!(perPixel > 0) || !Number.isFinite(perPixel)) return { x, y };
  const [cx, cy] = [(x[0] + x[1]) / 2, (y[0] + y[1]) / 2];
  const [hx, hy] = [(perPixel * width) / 2, (perPixel * height) / 2];
  return { x: [cx - hx, cx + hx], y: [cy - hy, cy + hy] };
}

const MARK_RADIUS = 4;
const MARK_FONT_SIZE = 11;

/** 特性値の点を描く（点から軸までの点線、白抜きの丸、説明の文字）。visible が false の間は描かない */
export function marksPlugin(axes: Axes, visible: () => boolean): uPlot.Plugin {
  return {
    hooks: {
      draw: (u) => {
        if (!visible() || axes.marks.length === 0) return;
        const ratio = uPlot.pxRatio;
        const { ctx, bbox } = u;
        ctx.save();
        ctx.beginPath();
        ctx.rect(bbox.left, bbox.top, bbox.width, bbox.height);
        ctx.clip();
        ctx.font = `${MARK_FONT_SIZE * ratio}px "Segoe UI", "Hiragino Sans", "Noto Sans JP", sans-serif`;
        for (const mark of axes.marks) {
          const x = u.valToPos(mark.x, "x", true);
          const y = u.valToPos(mark.y, "y", true);
          if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
          const series = axes.series[mark.series];
          const color = series ? colorOf(series.style, mark.series) : "#333";
          ctx.strokeStyle = color;
          ctx.lineWidth = ratio;
          ctx.setLineDash([2 * ratio, 3 * ratio]);
          ctx.beginPath();
          ctx.moveTo(x, y);
          ctx.lineTo(x, bbox.top + bbox.height);
          ctx.moveTo(x, y);
          ctx.lineTo(bbox.left, y);
          ctx.stroke();
          ctx.setLineDash([]);
          ctx.beginPath();
          ctx.arc(x, y, MARK_RADIUS * ratio, 0, 2 * Math.PI);
          ctx.fillStyle = "#ffffff";
          ctx.fill();
          ctx.lineWidth = 1.5 * ratio;
          ctx.stroke();
          // 説明は点の右上に。右端からはみ出すなら左に寄せる
          const width = ctx.measureText(mark.label).width;
          const right = x + 8 * ratio + width > bbox.left + bbox.width;
          ctx.fillStyle = "#222";
          ctx.textAlign = right ? "right" : "left";
          ctx.fillText(mark.label, right ? x - 8 * ratio : x + 8 * ratio, y - 6 * ratio);
        }
        ctx.restore();
      },
    },
  };
}

const escape = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const round = (v: number) => Math.round(v * 100) / 100;

/** 特性値の点の SVG（px・py は値から座標への変換、[x0, y0, w, h] は軸の領域） */
export function marksSvg(axes: Axes, px: (v: number) => number, py: (v: number) => number, area: [number, number, number, number]): string[] {
  const [x0, y0, w, h] = area;
  return axes.marks.flatMap((mark) => {
    const [x, y] = [px(mark.x), py(mark.y)];
    if (!Number.isFinite(x) || !Number.isFinite(y)) return [];
    const series = axes.series[mark.series];
    const color = series ? colorOf(series.style, mark.series) : "#333";
    const right = x + 8 + mark.label.length * 7 > x0 + w;
    return [
      `<path d="M${round(x)},${round(y)}V${round(y0 + h)}M${round(x)},${round(y)}H${round(x0)}" fill="none" stroke="${color}" stroke-dasharray="2 3"/>`,
      `<circle cx="${round(x)}" cy="${round(y)}" r="${MARK_RADIUS}" fill="#ffffff" stroke="${color}" stroke-width="1.5"/>`,
      `<text x="${round(right ? x - 8 : x + 8)}" y="${round(y - 6)}" text-anchor="${right ? "end" : "start"}" font-size="${MARK_FONT_SIZE}">${escape(mark.label)}</text>`,
    ];
  });
}
