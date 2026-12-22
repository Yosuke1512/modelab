// 図と入出力の指定から、伝達関数を記号の形で求める。

import type { Diagram, Wire } from "../model/types";
import { buildSfg, mergeElements, type Elements, type Issue, type Trace } from "../sfg/build";
import { mason } from "./mason";
import { isZero, type Poly } from "./poly";

// 出力として選べる信号: 出力端子か、信号線（ラベル付きのものを UI で選ばせる）
export type SignalRef = { kind: "output"; nodeId: string } | { kind: "wire"; wireId: string };

export type DerivedTerm = { gain: Poly; elements: Elements };

export type Derivation = {
  issues: Issue[];
  error?: string;
  result?: {
    numerator: Poly;
    denominator: Poly;
    paths: (DerivedTerm & { cofactor: Poly })[];
    loops: DerivedTerm[];
    nonTouching: { loops: number[]; elements: Elements }[];
  };
};

// 指定した出力の信号と、その信号を出すノードから出力までの線・引き出し点
function resolveTarget(diagram: Diagram, target: SignalRef, trace: (port: { nodeId: string; port: string }) => Trace) {
  if (target.kind === "output") {
    const t = trace({ nodeId: target.nodeId, port: "in" });
    return { signal: t.signal, elements: mergeElements(t.elements, { nodes: [target.nodeId], wires: [] }) };
  }
  const wire: Wire | undefined = diagram.wires.find((w) => w.id === target.wireId);
  if (!wire) return { signal: undefined, elements: { nodes: [], wires: [] } };
  const from = diagram.nodes.find((n) => n.id === wire.from.nodeId);
  if (from?.kind !== "branch") return { signal: from?.id, elements: { nodes: [], wires: [wire.id] } };
  const t = trace({ nodeId: from.id, port: "in" });
  return { signal: t.signal, elements: mergeElements(t.elements, { nodes: [from.id], wires: [wire.id] }) };
}

export function derive(diagram: Diagram, inputId: string, target: SignalRef): Derivation {
  const { sfg, issues, trace } = buildSfg(diagram);
  if (!diagram.nodes.some((n) => n.id === inputId && n.kind === "input")) {
    return { issues, error: "入力端子が見つかりません" };
  }
  const resolved = resolveTarget(diagram, target, trace);
  if (!resolved.signal) return { issues, error: "出力の信号がどこにもつながっていません" };

  const m = mason(sfg, inputId, resolved.signal);
  if (isZero(m.delta)) {
    return { issues, error: "Δ = 0 になるため、伝達関数が定まりません（ループゲインがちょうど 1 の代数ループ）" };
  }

  const elementsOf = (chain: { edges: { elements: Elements }[] }) => mergeElements(...chain.edges.map((e) => e.elements));
  const loops = m.loops.map((loop) => ({ gain: loop.gain, elements: elementsOf(loop) }));
  return {
    issues,
    result: {
      numerator: m.numerator,
      denominator: m.delta,
      paths: m.paths.map((path) => ({
        gain: path.gain,
        cofactor: path.cofactor,
        elements: mergeElements(elementsOf(path), { nodes: [inputId], wires: [] }, resolved.elements),
      })),
      loops,
      nonTouching: m.nonTouching.map((combo) => ({
        loops: combo,
        elements: mergeElements(...combo.map((i) => loops[i].elements)),
      })),
    },
  };
}
