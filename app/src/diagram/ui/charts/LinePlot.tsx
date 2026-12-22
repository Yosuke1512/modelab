// 折れ線グラフ。横軸は対数（ボード線図の角周波数）か線形（時間応答の時間）。
// マウスを乗せた点の位置（hover）は、同じ横軸を持つ複数のグラフで共有する。

import { useContext, type PointerEvent } from "react";
import { PlotWidthContext } from "./plotWidth";
import { GENERIC_STEPS, decadeExponents, formatDecade, formatNumber, niceTicks } from "./scale";

const HEIGHT = 150;
const MARGIN = { left: 48, right: 14, top: 10, bottom: 22 };
const INNER_HEIGHT = HEIGHT - MARGIN.top - MARGIN.bottom;

// primary: 主役の系列（応答）、muted: 比較のための系列（入力など）
export type PlotSeries = { label: string; values: number[]; tone: "primary" | "muted" };

type Props = {
  title: string;
  x: number[]; // 横軸の値（増える順）
  xScale: "log" | "linear";
  series: PlotSeries[]; // 求められない点は NaN
  steps: readonly number[]; // 縦軸の目盛りの間隔の候補
  // 縦軸の範囲の上限・下限の幅（これより広いと、上側を優先して切る）
  maxSpan?: number;
  // 基準線（0 dB や -180° など）
  reference?: number;
  hover?: number;
  onHover: (index: number | undefined) => void;
};

export function LinePlot({ title, x, xScale, series, steps, maxSpan = Infinity, reference, hover, onHover }: Props) {
  const width = useContext(PlotWidthContext);
  const INNER_WIDTH = width - MARGIN.left - MARGIN.right;
  const finite = series.flatMap((s) => s.values.filter(Number.isFinite));
  const dataMax = finite.length ? Math.max(...finite) : 0;
  const dataMin = finite.length ? Math.max(Math.min(...finite), dataMax - maxSpan) : 0;
  const y = niceTicks(dataMin, dataMax, steps);

  const first = x[0];
  const last = x[x.length - 1];
  const toAxis = (v: number) => (xScale === "log" ? Math.log10(v) : v);
  const xOf = (v: number) => MARGIN.left + ((toAxis(v) - toAxis(first)) / (toAxis(last) - toAxis(first))) * INNER_WIDTH;
  const yOf = (v: number) => MARGIN.top + ((y.max - v) / (y.max - y.min)) * INNER_HEIGHT;

  // NaN の点で線を切る
  const pathOf = (values: number[]) =>
    values
      .map((v, i) =>
        Number.isFinite(v) ? `${i > 0 && Number.isFinite(values[i - 1]) ? "L" : "M"}${xOf(x[i]).toFixed(1)},${yOf(v).toFixed(1)}` : "",
      )
      .join("");

  // 横軸の目盛り。対数なら 10 のべき乗と 2〜9 × 10^k の補助線、線形なら 1, 2, 5 × 10^k の間隔
  const decades = xScale === "log" ? decadeExponents(first, last) : [];
  const xTicks =
    xScale === "log"
      ? decades.map((k) => ({ value: 10 ** k, label: formatDecade(k) }))
      : niceTicks(first, last, GENERIC_STEPS, 9)
          .ticks.filter((v) => v >= first - 1e-9 && v <= last + 1e-9)
          .map((v) => ({ value: v, label: formatNumber(v) }));
  const minor =
    xScale === "log"
      ? [decades[0] - 1, ...decades].flatMap((k) =>
          [2, 3, 4, 5, 6, 7, 8, 9].map((m) => m * 10 ** k).filter((v) => v > first && v < last),
        )
      : [];

  // マウスの位置に最も近い点（間隔がばらばらな時刻でも合うように、横軸の値で二分探索する）
  const onPointerMove = (event: PointerEvent<SVGRectElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const ratio = (event.clientX - box.left) / box.width;
    const target = toAxis(first) + ratio * (toAxis(last) - toAxis(first));
    let [lo, hi] = [0, x.length - 1];
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (toAxis(x[mid]) <= target) lo = mid;
      else hi = mid;
    }
    onHover(Math.abs(toAxis(x[hi]) - target) < Math.abs(toAxis(x[lo]) - target) ? hi : lo);
  };

  const clipId = `lc-plot-clip-${title}`;
  // 比較用の系列を先に（下に）描く
  const ordered = [...series].sort((a, b) => (a.tone === b.tone ? 0 : a.tone === "muted" ? -1 : 1));

  return (
    <figure className="lc-plot">
      <figcaption>
        <span>{title}</span>
        {series.length >= 2 &&
          series.map((s) => (
            <span key={s.label} className="lc-plot-legend">
              <span className={`lc-plot-key lc-plot-key--${s.tone}`} />
              {s.label}
            </span>
          ))}
      </figcaption>
      <svg width={width} height={HEIGHT} role="img" aria-label={title}>
        <defs>
          <clipPath id={clipId}>
            <rect x={MARGIN.left} y={MARGIN.top} width={INNER_WIDTH} height={INNER_HEIGHT} />
          </clipPath>
        </defs>

        {minor.map((v) => (
          <line key={`m${v}`} className="lc-plot-grid-minor" x1={xOf(v)} x2={xOf(v)} y1={MARGIN.top} y2={MARGIN.top + INNER_HEIGHT} />
        ))}
        {xTicks.map(({ value, label }) => (
          <g key={`x${value}`}>
            <line className="lc-plot-grid" x1={xOf(value)} x2={xOf(value)} y1={MARGIN.top} y2={MARGIN.top + INNER_HEIGHT} />
            <text className="lc-plot-tick" x={xOf(value)} y={HEIGHT - 6} textAnchor="middle">
              {label}
            </text>
          </g>
        ))}
        {y.ticks.map((v) => (
          <g key={`y${v}`}>
            <line className="lc-plot-grid" x1={MARGIN.left} x2={MARGIN.left + INNER_WIDTH} y1={yOf(v)} y2={yOf(v)} />
            <text className="lc-plot-tick" x={MARGIN.left - 6} y={yOf(v) + 4} textAnchor="end">
              {formatNumber(v)}
            </text>
          </g>
        ))}
        {reference !== undefined && reference >= y.min && reference <= y.max && (
          <line className="lc-plot-reference" x1={MARGIN.left} x2={MARGIN.left + INNER_WIDTH} y1={yOf(reference)} y2={yOf(reference)} />
        )}

        {ordered.map((s) => (
          <path key={s.label} className={`lc-plot-line lc-plot-line--${s.tone}`} d={pathOf(s.values)} clipPath={`url(#${clipId})`} />
        ))}

        {hover !== undefined && (
          <g className="lc-plot-hover">
            <line x1={xOf(x[hover])} x2={xOf(x[hover])} y1={MARGIN.top} y2={MARGIN.top + INNER_HEIGHT} />
            {ordered.map((s) => {
              const v = s.values[hover];
              if (!Number.isFinite(v) || v < y.min || v > y.max) return null;
              return <circle key={s.label} className={`lc-plot-dot--${s.tone}`} cx={xOf(x[hover])} cy={yOf(v)} r={4} />;
            })}
          </g>
        )}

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
