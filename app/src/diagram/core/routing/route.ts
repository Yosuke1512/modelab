// 直角に折れる配線経路の探索。
// 障害物（ノードを少し膨らませた矩形）の辺と端点を通る格子をつくり、その上で
// 「長さ + 曲がる回数 × BEND_COST」が最小になる経路をダイクストラ法で探す。

import type { Point, Side } from "../model/types";

export type Rect = { left: number; top: number; right: number; bottom: number };

// 配線の端。anchor はノードの縁（線の端）、stub は anchor から side の向きに少し出た点
export type Terminal = { side: Side; anchor: Point; stub: Point };

export type Route = { points: Point[]; source: Terminal; target: Terminal };

const BEND_COST = 40;
// 始点と終点の中間を通る線を少しだけ優先して、Z 字の折れ目を中央に寄せる
const MID_LINE_WEIGHT = 0.9;

// 向き: 0 = 右, 1 = 下, 2 = 左, 3 = 上
const DX = [1, 0, -1, 0];
const DY = [0, 1, 0, -1];
const OUTWARD: Record<Side, number> = { right: 0, bottom: 1, left: 2, top: 3 };
const opposite = (dir: number) => (dir + 2) % 4;

// 境界上は内側とみなさない（膨らませた矩形の縁に沿って線を引けるように）
const isInside = (x: number, y: number, o: Rect) => o.left < x && x < o.right && o.top < y && y < o.bottom;

const crosses = (x1: number, y1: number, x2: number, y2: number, o: Rect) =>
  x1 < o.right && x2 > o.left && y1 < o.bottom && y2 > o.top;

class MinHeap {
  private costs: number[] = [];
  private values: number[] = [];

  get size() {
    return this.costs.length;
  }

  push(cost: number, value: number) {
    const { costs, values } = this;
    let i = costs.length;
    costs.push(cost);
    values.push(value);
    while (i > 0) {
      const parent = (i - 1) >> 1;
      if (costs[parent] <= cost) break;
      costs[i] = costs[parent];
      values[i] = values[parent];
      i = parent;
    }
    costs[i] = cost;
    values[i] = value;
  }

  pop(): [number, number] {
    const { costs, values } = this;
    const top: [number, number] = [costs[0], values[0]];
    const lastCost = costs.pop()!;
    const lastValue = values.pop()!;
    const n = costs.length;
    if (n > 0) {
      let i = 0;
      for (;;) {
        let child = 2 * i + 1;
        if (child >= n) break;
        if (child + 1 < n && costs[child + 1] < costs[child]) child++;
        if (costs[child] >= lastCost) break;
        costs[i] = costs[child];
        values[i] = values[child];
        i = child;
      }
      costs[i] = lastCost;
      values[i] = lastValue;
    }
    return top;
  }
}

// 座標 → 重み。同じ座標が複数回登録されたら小さい方の重みを使う
function addLine(lines: Map<number, number>, coord: number, weight = 1) {
  lines.set(coord, Math.min(lines.get(coord) ?? weight, weight));
}

function search(sources: Terminal[], targets: Terminal[], obstacles: Rect[]): Route | undefined {
  const xLines = new Map<number, number>();
  const yLines = new Map<number, number>();
  for (const t of [...sources, ...targets]) {
    addLine(xLines, t.stub.x);
    addLine(yLines, t.stub.y);
  }
  for (const s of sources) {
    for (const t of targets) {
      addLine(xLines, (s.stub.x + t.stub.x) / 2, MID_LINE_WEIGHT);
      addLine(yLines, (s.stub.y + t.stub.y) / 2, MID_LINE_WEIGHT);
    }
  }
  for (const o of obstacles) {
    addLine(xLines, o.left);
    addLine(xLines, o.right);
    addLine(yLines, o.top);
    addLine(yLines, o.bottom);
  }

  const xs = [...xLines.keys()].sort((a, b) => a - b);
  const ys = [...yLines.keys()].sort((a, b) => a - b);
  const xWeights = xs.map((x) => xLines.get(x)!);
  const yWeights = ys.map((y) => yLines.get(y)!);
  const nx = xs.length;
  const vertexOf = (p: Point) => ys.indexOf(p.y) * nx + xs.indexOf(p.x);

  const valid = new Uint8Array(nx * ys.length);
  for (let j = 0; j < ys.length; j++) {
    for (let i = 0; i < nx; i++) {
      valid[j * nx + i] = obstacles.some((o) => isInside(xs[i], ys[j], o)) ? 0 : 1;
    }
  }

  // 状態 = 頂点 × 進んでいる向き
  const stateCount = valid.length * 4;
  const dist = new Float64Array(stateCount).fill(Infinity);
  const prev = new Int32Array(stateCount).fill(-1);
  const origin = new Int32Array(stateCount).fill(-1);
  const heap = new MinHeap();

  sources.forEach((s, k) => {
    const v = vertexOf(s.stub);
    if (!valid[v]) return;
    const state = v * 4 + OUTWARD[s.side];
    if (dist[state] === 0) return;
    dist[state] = 0;
    origin[state] = k;
    heap.push(0, state);
  });

  const goalsAt = new Map<number, number[]>();
  targets.forEach((t, k) => {
    const v = vertexOf(t.stub);
    if (valid[v]) goalsAt.set(v, [...(goalsAt.get(v) ?? []), k]);
  });

  let best = Infinity;
  let bestState = -1;
  let bestTarget = -1;

  while (heap.size > 0) {
    const [d, state] = heap.pop();
    if (d > dist[state]) continue;
    if (d >= best) break;
    const v = state >> 2;
    const dir = state & 3;

    for (const k of goalsAt.get(v) ?? []) {
      const arrive = opposite(OUTWARD[targets[k].side]); // ノードへ入っていく向き
      if (dir === opposite(arrive)) continue; // U ターンになる
      const total = d + (dir === arrive ? 0 : BEND_COST);
      if (total < best) {
        best = total;
        bestState = state;
        bestTarget = k;
      }
    }

    const i = v % nx;
    const j = (v - i) / nx;
    for (let nd = 0; nd < 4; nd++) {
      if (nd === opposite(dir)) continue;
      const ni = i + DX[nd];
      const nj = j + DY[nd];
      if (ni < 0 || nj < 0 || ni >= nx || nj >= ys.length) continue;
      const nv = nj * nx + ni;
      if (!valid[nv]) continue;
      const [x1, x2] = xs[i] <= xs[ni] ? [xs[i], xs[ni]] : [xs[ni], xs[i]];
      const [y1, y2] = ys[j] <= ys[nj] ? [ys[j], ys[nj]] : [ys[nj], ys[j]];
      if (obstacles.some((o) => crosses(x1, y1, x2, y2, o))) continue;
      const weight = nd % 2 === 0 ? yWeights[j] : xWeights[i];
      const cost = d + (x2 - x1 + (y2 - y1)) * weight + (nd === dir ? 0 : BEND_COST);
      const next = nv * 4 + nd;
      if (cost < dist[next]) {
        dist[next] = cost;
        prev[next] = state;
        origin[next] = origin[state];
        heap.push(cost, next);
      }
    }
  }

  if (bestState < 0) return undefined;
  const vertices: Point[] = [];
  for (let s = bestState; s >= 0; s = prev[s]) {
    const v = s >> 2;
    vertices.push({ x: xs[v % nx], y: ys[Math.floor(v / nx)] });
  }
  vertices.reverse();
  const source = sources[origin[bestState]];
  const target = targets[bestTarget];
  return { points: simplify([source.anchor, ...vertices, target.anchor]), source, target };
}

// 重複した点と、一直線上に並んだ途中の点を取り除く
export function simplify(points: Point[]): Point[] {
  const deduped = points.filter((p, i) => i === 0 || p.x !== points[i - 1].x || p.y !== points[i - 1].y);
  return deduped.filter((p, i) => {
    if (i === 0 || i === deduped.length - 1) return true;
    const a = deduped[i - 1];
    const b = deduped[i + 1];
    return !((a.x === p.x && p.x === b.x) || (a.y === p.y && p.y === b.y));
  });
}

// sources のどれかから targets のどれかへの経路。障害物を避けられなければ、障害物を無視して引く
export function routeOrthogonal(sources: Terminal[], targets: Terminal[], obstacles: Rect[]): Route {
  const route = search(sources, targets, obstacles) ?? search(sources, targets, []);
  if (route) return route;
  const [source, target] = [sources[0], targets[0]];
  return { points: [source.anchor, target.anchor], source, target };
}
