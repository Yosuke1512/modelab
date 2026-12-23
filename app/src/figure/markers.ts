// 線の印（MATLAB の 'o' '+' '*' '.' 'x' 's' 'd' '^' 'v' '>' '<' 'p' 'h'）の形。
// 画面（uPlot の Path2D）と SVG の書き出しで同じ形を使う。'.' だけ塗りつぶし、ほかは輪郭だけ（MATLAB と同じ）。
// 座標は印の中心からの相対で、半径 1 にそろえる（画面の y は下向き）。

import uPlot from "uplot";

export type MarkerShape =
  | { kind: "circle"; r: number; filled: boolean }
  | { kind: "polygon"; points: [number, number][] }
  | { kind: "lines"; segments: [number, number, number, number][] };

/** 印の半径 [px] */
export const MARKER_RADIUS = 4;

// 上を向いた星形（spikes 個のとがり、内側の半径 inner）
function star(spikes: number, inner: number): [number, number][] {
  return Array.from({ length: spikes * 2 }, (_, k) => {
    const angle = (Math.PI * k) / spikes - Math.PI / 2;
    const r = k % 2 === 0 ? 1 : inner;
    return [r * Math.cos(angle), r * Math.sin(angle)] as [number, number];
  });
}

const D = Math.SQRT1_2;

export function markerShape(marker: string): MarkerShape {
  switch (marker) {
    case ".":
      return { kind: "circle", r: 0.45, filled: true };
    case "+":
      return { kind: "lines", segments: [[-1, 0, 1, 0], [0, -1, 0, 1]] };
    case "x":
      return { kind: "lines", segments: [[-D, -D, D, D], [-D, D, D, -D]] };
    case "*":
      return { kind: "lines", segments: [[-1, 0, 1, 0], [0, -1, 0, 1], [-D, -D, D, D], [-D, D, D, -D]] };
    case "s":
      return { kind: "polygon", points: [[-0.8, -0.8], [0.8, -0.8], [0.8, 0.8], [-0.8, 0.8]] };
    case "d":
      return { kind: "polygon", points: [[0, -1], [1, 0], [0, 1], [-1, 0]] };
    case "^":
      return { kind: "polygon", points: [[0, -1], [0.9, 0.7], [-0.9, 0.7]] };
    case "v":
      return { kind: "polygon", points: [[0, 1], [0.9, -0.7], [-0.9, -0.7]] };
    case ">":
      return { kind: "polygon", points: [[1, 0], [-0.7, 0.9], [-0.7, -0.9]] };
    case "<":
      return { kind: "polygon", points: [[-1, 0], [0.7, 0.9], [0.7, -0.9]] };
    case "p":
      return { kind: "polygon", points: star(5, 0.4) };
    case "h":
      return { kind: "polygon", points: star(6, 0.5) };
    default:
      return { kind: "circle", r: 0.85, filled: false };
  }
}

/** 印を Path2D に足す（中心 x, y、半径 r） */
export function addMarker(path: Path2D, shape: MarkerShape, x: number, y: number, r: number): void {
  if (shape.kind === "circle") {
    path.moveTo(x + shape.r * r, y);
    path.arc(x, y, shape.r * r, 0, 2 * Math.PI);
  } else if (shape.kind === "polygon") {
    shape.points.forEach(([dx, dy], k) => (k === 0 ? path.moveTo(x + dx * r, y + dy * r) : path.lineTo(x + dx * r, y + dy * r)));
    path.closePath();
  } else {
    for (const [x1, y1, x2, y2] of shape.segments) {
      path.moveTo(x + x1 * r, y + y1 * r);
      path.lineTo(x + x2 * r, y + y2 * r);
    }
  }
}

const round = (v: number) => Math.round(v * 100) / 100;

/** 印の SVG の要素 */
export function markerSvg(shape: MarkerShape, x: number, y: number, r: number, color: string): string {
  if (shape.kind === "circle") {
    const paint = shape.filled ? `fill="${color}"` : `fill="none" stroke="${color}" stroke-width="1.5"`;
    return `<circle cx="${round(x)}" cy="${round(y)}" r="${round(shape.r * r)}" ${paint}/>`;
  }
  if (shape.kind === "polygon") {
    const points = shape.points.map(([dx, dy]) => `${round(x + dx * r)},${round(y + dy * r)}`).join(" ");
    return `<polygon points="${points}" fill="none" stroke="${color}" stroke-width="1.5"/>`;
  }
  const d = shape.segments.map(([x1, y1, x2, y2]) => `M${round(x + x1 * r)},${round(y + y1 * r)}L${round(x + x2 * r)},${round(y + y2 * r)}`).join("");
  return `<path d="${d}" fill="none" stroke="${color}" stroke-width="1.5"/>`;
}

/** uPlot の点を、この印の形で描く */
export function markerPaths(shape: MarkerShape): uPlot.Series.Points.PathBuilder {
  return (u, seriesIdx, idx0, idx1) => {
    const path = new Path2D();
    const data = u.data as unknown as (number | null)[][] | (number | null)[][][];
    // mode 2 では、線ごとに [x の列, y の列] を持つ
    const mode2 = Array.isArray((data[seriesIdx] as unknown[] | null)?.[0]);
    const xs = (mode2 ? (data[seriesIdx] as (number | null)[][])[0] : data[0]) as (number | null)[];
    const ys = (mode2 ? (data[seriesIdx] as (number | null)[][])[1] : data[seriesIdx]) as (number | null)[];
    const r = MARKER_RADIUS * uPlot.pxRatio;
    for (let i = idx0; i <= idx1; i++) {
      const x = xs[i];
      const y = ys[i];
      if (x == null || y == null) continue;
      addMarker(path, shape, u.valToPos(x, "x", true), u.valToPos(y, "y", true), r);
    }
    const filled = shape.kind === "circle" && shape.filled;
    return { stroke: filled ? null : path, fill: filled ? path : null, clip: null, band: null, gaps: null, flags: 0 } as unknown as uPlot.Series.Points.Paths;
  };
}
