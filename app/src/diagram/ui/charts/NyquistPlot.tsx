// ナイキスト線図。縦横を同じ縮尺にし、ω > 0 の部分に ω が増える向きの矢印を付ける。
// 原点を通る軸、単位円（|T| = 1）、-1 の点を目印として描く。

import { useContext, type PointerEvent } from "react";
// ω > 0 の T(jω)（ω < 0 の部分は共役として描く）と、表示する範囲
export type NyquistData = { w: number[]; re: number[]; im: number[] };
export type Extent = { xMin: number; xMax: number; yMin: number; yMax: number };
import { PlotWidthContext } from "./plotWidth";
import { GENERIC_STEPS, formatNumber, niceTicks } from "./scale";
import { tr, useLang } from "../../../i18n";

const HEIGHT = 380;
const MARGIN = { left: 48, right: 14, top: 10, bottom: 24 };
const INNER_HEIGHT = HEIGHT - MARGIN.top - MARGIN.bottom;
// 画面の外の遠い点は、この範囲に押し込めて描く（座標が極端に大きくならないように）
const CLAMP = 10_000;
const ARROW_SIZE = 6;

type Point = { x: number; y: number };

type Props = {
  data: NyquistData;
  extent: Extent;
  hover?: number;
  onHover: (index: number | undefined) => void;
};

export function NyquistPlot({ data, extent, hover, onHover }: Props) {
  useLang();
  const width = useContext(PlotWidthContext);
  const INNER_WIDTH = width - MARGIN.left - MARGIN.right;
  // 縦横を同じ縮尺にして、範囲の中心を描画領域の中心に合わせる
  const scale = Math.min(INNER_WIDTH / (extent.xMax - extent.xMin), INNER_HEIGHT / (extent.yMax - extent.yMin));
  const cx = (extent.xMin + extent.xMax) / 2;
  const cy = (extent.yMin + extent.yMax) / 2;
  const clamp = (v: number) => Math.max(-CLAMP, Math.min(CLAMP, v));
  const xOf = (re: number) => clamp(MARGIN.left + INNER_WIDTH / 2 + (re - cx) * scale);
  const yOf = (im: number) => clamp(MARGIN.top + INNER_HEIGHT / 2 - (im - cy) * scale);
  const visible = {
    xMin: cx - INNER_WIDTH / (2 * scale),
    xMax: cx + INNER_WIDTH / (2 * scale),
    yMin: cy - INNER_HEIGHT / (2 * scale),
    yMax: cy + INNER_HEIGHT / (2 * scale),
  };

  // 目盛りは縦横で同じ間隔にする
  const xTicks = niceTicks(visible.xMin, visible.xMax, GENERIC_STEPS, 9).ticks.filter((v) => v >= visible.xMin && v <= visible.xMax);
  const step = xTicks.length >= 2 ? xTicks[1] - xTicks[0] : 1;
  const yTicks = Array.from(
    { length: Math.max(0, Math.floor(visible.yMax / step) - Math.ceil(visible.yMin / step) + 1) },
    (_, i) => (Math.ceil(visible.yMin / step) + i) * step,
  );

  const screen = (sign: 1 | -1): (Point | undefined)[] =>
    data.re.map((re, i) =>
      Number.isFinite(re) && Number.isFinite(data.im[i]) ? { x: xOf(re), y: yOf(sign * data.im[i]) } : undefined,
    );
  const positive = screen(1);
  const negative = screen(-1);
  const pathOf = (points: (Point | undefined)[]) =>
    points.map((p, i) => (p ? `${i > 0 && points[i - 1] ? "L" : "M"}${p.x.toFixed(1)},${p.y.toFixed(1)}` : "")).join("");

  // ω > 0 の部分で、描画領域の中に見えている長さの 1/4・1/2・3/4 の位置に矢印を置く
  const inView = (p: Point | undefined): p is Point =>
    !!p && p.x >= MARGIN.left && p.x <= MARGIN.left + INNER_WIDTH && p.y >= MARGIN.top && p.y <= MARGIN.top + INNER_HEIGHT;
  const lengths: number[] = [];
  let total = 0;
  positive.forEach((p, i) => {
    const q = positive[i + 1];
    if (inView(p) && inView(q)) total += Math.hypot(q.x - p.x, q.y - p.y);
    lengths.push(total);
  });
  const arrows = [0.25, 0.5, 0.75].flatMap((fraction) => {
    const i = lengths.findIndex((l) => l >= fraction * total);
    const [p, q] = [positive[i], positive[i + 1]];
    if (total === 0 || i < 0 || !inView(p) || !inView(q)) return [];
    const d = Math.hypot(q.x - p.x, q.y - p.y) || 1;
    const [ux, uy] = [(q.x - p.x) / d, (q.y - p.y) / d];
    const tip = { x: p.x + ux * ARROW_SIZE, y: p.y + uy * ARROW_SIZE };
    const base = { x: p.x - ux * ARROW_SIZE, y: p.y - uy * ARROW_SIZE };
    return [
      `${tip.x},${tip.y} ${base.x - uy * ARROW_SIZE * 0.7},${base.y + ux * ARROW_SIZE * 0.7} ${base.x + uy * ARROW_SIZE * 0.7},${base.y - ux * ARROW_SIZE * 0.7}`,
    ];
  });

  // マウスに最も近い ω > 0 の点
  const onPointerMove = (event: PointerEvent<SVGRectElement>) => {
    const box = event.currentTarget.ownerSVGElement!.getBoundingClientRect();
    const [mx, my] = [event.clientX - box.left, event.clientY - box.top];
    let best: number | undefined;
    let bestDistance = Infinity;
    positive.forEach((p, i) => {
      if (!inView(p)) return;
      const d = Math.hypot(p.x - mx, p.y - my);
      if (d < bestDistance) [best, bestDistance] = [i, d];
    });
    onHover(best);
  };

  const hovered = hover !== undefined ? positive[hover] : undefined;
  const clipId = "lc-plot-clip-nyquist";

  return (
    <figure className="lc-plot">
      <figcaption>
        <span>{tr("ナイキスト線図", "Nyquist plot")}</span>
        <span className="lc-plot-legend">
          <span className="lc-plot-key lc-plot-key--primary" />ω &gt; 0
        </span>
        <span className="lc-plot-legend">
          <span className="lc-plot-key lc-plot-key--muted" />ω &lt; 0
        </span>
      </figcaption>
      <svg width={width} height={HEIGHT} role="img" aria-label={tr("ナイキスト線図", "Nyquist plot")}>
        <defs>
          <clipPath id={clipId}>
            <rect x={MARGIN.left} y={MARGIN.top} width={INNER_WIDTH} height={INNER_HEIGHT} />
          </clipPath>
        </defs>

        {xTicks.map((v) => (
          <g key={`x${v}`}>
            <line className="lc-plot-grid" x1={xOf(v)} x2={xOf(v)} y1={MARGIN.top} y2={MARGIN.top + INNER_HEIGHT} />
            <text className="lc-plot-tick" x={xOf(v)} y={HEIGHT - 6} textAnchor="middle">
              {formatNumber(v)}
            </text>
          </g>
        ))}
        {yTicks.map((v) => (
          <g key={`y${v}`}>
            <line className="lc-plot-grid" x1={MARGIN.left} x2={MARGIN.left + INNER_WIDTH} y1={yOf(v)} y2={yOf(v)} />
            <text className="lc-plot-tick" x={MARGIN.left - 6} y={yOf(v) + 4} textAnchor="end">
              {formatNumber(v)}
            </text>
          </g>
        ))}

        <g clipPath={`url(#${clipId})`}>
          <line className="lc-plot-reference" x1={xOf(0)} x2={xOf(0)} y1={MARGIN.top} y2={MARGIN.top + INNER_HEIGHT} />
          <line className="lc-plot-reference" x1={MARGIN.left} x2={MARGIN.left + INNER_WIDTH} y1={yOf(0)} y2={yOf(0)} />
          <circle className="lc-nyquist-unit-circle" cx={xOf(0)} cy={yOf(0)} r={scale} />
          <path className="lc-plot-line lc-plot-line--muted" d={pathOf(negative)} />
          <path className="lc-plot-line lc-plot-line--primary" d={pathOf(positive)} />
          {arrows.map((points) => (
            <polygon key={points} className="lc-nyquist-arrow" points={points} />
          ))}
          <circle className="lc-nyquist-critical" cx={xOf(-1)} cy={yOf(0)} r={3.5} />
          <text className="lc-plot-tick" x={xOf(-1) - 6} y={yOf(0) - 8} textAnchor="end">
            −1
          </text>
          {hovered && <circle className="lc-plot-dot--primary lc-nyquist-hover" cx={hovered.x} cy={hovered.y} r={4} />}
        </g>

        <rect
          className="lc-plot-hit"
          x={MARGIN.left}
          y={MARGIN.top}
          width={INNER_WIDTH}
          height={INNER_HEIGHT}
          onPointerMove={onPointerMove}
          // 指では、触れた点の値を出し、次に触れるまで残す（指を離すと pointerleave が来るので、それでは消さない）
          onPointerDown={onPointerMove}
          onPointerLeave={(event) => event.pointerType !== "touch" && onHover(undefined)}
        />
      </svg>
    </figure>
  );
}
