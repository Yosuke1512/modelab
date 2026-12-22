// メイソンの公式: T = Σ Pₖ Δₖ / Δ
//   Δ = 1 − ΣLᵢ + ΣLᵢLⱼ − ΣLᵢLⱼLₖ + …（互いに接しないループの組についての和）
//   Δₖ は、前向き経路 Pₖ に接しないループだけで計算した Δ

import type { Sfg, SfgEdge } from "../sfg/build";
import { add, constant, mul, neg, product, type Poly } from "./poly";

// 枝の列。前向き経路なら signals は通る信号すべて、ループなら一周分の信号
export type Chain = { edges: SfgEdge[]; signals: string[]; gain: Poly };
export type ForwardPath = Chain & { cofactor: Poly };

export type MasonResult = {
  paths: ForwardPath[];
  loops: Chain[];
  // 互いに接しないループの組（2 個以上）。loops の添字の列
  nonTouching: number[][];
  delta: Poly;
  numerator: Poly;
};

const gainOf = (edges: SfgEdge[]) => product(edges.map((e) => e.gain));

function outgoing(sfg: Sfg): Map<string, SfgEdge[]> {
  const out = new Map<string, SfgEdge[]>();
  for (const edge of sfg.edges) out.set(edge.from, [...(out.get(edge.from) ?? []), edge]);
  return out;
}

// 同じ信号を 2 度通らない、source から target への経路
function forwardPaths(sfg: Sfg, source: string, target: string): Chain[] {
  const out = outgoing(sfg);
  const paths: Chain[] = [];
  const visit = (v: string, edges: SfgEdge[], signals: string[]) => {
    if (v === target) {
      paths.push({ edges, signals, gain: gainOf(edges) });
      return;
    }
    for (const e of out.get(v) ?? []) {
      if (!signals.includes(e.to)) visit(e.to, [...edges, e], [...signals, e.to]);
    }
  };
  visit(source, [], [source]);
  return paths;
}

// 単純閉路をすべて列挙する。各閉路は、その中で番号が最小の信号から 1 回だけ数える。
// 並列な枝（同じ信号の間の複数の枝）も区別できるよう、頂点ではなく枝の列として扱う。
function findLoops(sfg: Sfg): Chain[] {
  const order = new Map(sfg.signals.map((s, i) => [s, i]));
  const out = outgoing(sfg);
  const loops: Chain[] = [];
  for (const start of sfg.signals) {
    const min = order.get(start)!;
    const visit = (v: string, edges: SfgEdge[], signals: string[]) => {
      for (const e of out.get(v) ?? []) {
        if (e.to === start) loops.push({ edges: [...edges, e], signals, gain: gainOf([...edges, e]) });
        else if ((order.get(e.to) ?? -1) > min && !signals.includes(e.to)) {
          visit(e.to, [...edges, e], [...signals, e.to]);
        }
      }
    };
    visit(start, [], [start]);
  }
  return loops;
}

// candidates に含まれるループだけで Δ を計算する
function graphDeterminant(loops: Chain[], candidates: number[]) {
  const terms: Poly[] = [constant(1)];
  const combos: number[][] = [];
  const visit = (from: number, used: ReadonlySet<string>, gain: Poly, chosen: number[]) => {
    for (let k = from; k < candidates.length; k++) {
      const i = candidates[k];
      if (loops[i].signals.some((s) => used.has(s))) continue;
      const g = mul(gain, loops[i].gain);
      const next = [...chosen, i];
      terms.push(next.length % 2 === 1 ? neg(g) : g);
      if (next.length >= 2) combos.push(next);
      visit(k + 1, new Set([...used, ...loops[i].signals]), g, next);
    }
  };
  visit(0, new Set(), constant(1), []);
  return { delta: add(...terms), combos };
}

export function mason(sfg: Sfg, source: string, target: string): MasonResult {
  const loops = findLoops(sfg);
  const all = loops.map((_, i) => i);
  const { delta, combos } = graphDeterminant(loops, all);
  const paths = forwardPaths(sfg, source, target).map((path) => {
    const touched = new Set(path.signals);
    const untouched = all.filter((i) => !loops[i].signals.some((s) => touched.has(s)));
    return { ...path, cofactor: graphDeterminant(loops, untouched).delta };
  });
  const numerator = add(...paths.map((p) => mul(p.gain, p.cofactor)));
  return { paths, loops, nonTouching: combos, delta, numerator };
}
