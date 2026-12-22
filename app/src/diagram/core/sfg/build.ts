// ブロック線図 → 信号流れ線図。
// 信号は「その信号を出しているノード」（入力端子・ブロック・加え合わせ点）の ID で表す。
// 引き出し点は信号をそのまま通すだけなので、さかのぼって元の信号を探す。

import { constant, symbol, type Poly } from "../mason/poly";
import { portsOf } from "../model/ports";
import { sumInputPortId, type Diagram, type DiagramNode, type PortRef } from "../model/types";

// 図の上で強調表示する要素
export type Elements = { nodes: string[]; wires: string[] };

export type SfgEdge = { from: string; to: string; gain: Poly; elements: Elements };
export type Sfg = { signals: string[]; edges: SfgEdge[] };

// subject と label（数式として表示する記号やラベル）のあとに message が続く。例:「ブロック」「G_1」「の入力が未接続です」
export type Issue = { subject: string; label?: string; message: string; elements: Elements };

// 入力ポートに届く信号と、そこまでにたどった線・引き出し点
export type Trace = { signal?: string; elements: Elements; problem?: "unconnected" | "cycle" };

export function mergeElements(...list: Elements[]): Elements {
  return {
    nodes: [...new Set(list.flatMap((e) => e.nodes))],
    wires: [...new Set(list.flatMap((e) => e.wires))],
  };
}

function describe(node: DiagramNode): { subject: string; label?: string } {
  switch (node.kind) {
    case "input":
      return { subject: "入力端子", label: node.label };
    case "output":
      return { subject: "出力端子", label: node.label };
    case "block":
      return { subject: "ブロック", label: node.symbol };
    case "sum":
      return { subject: "加え合わせ点" };
    case "branch":
      return { subject: "引き出し点" };
  }
}

export function buildSfg(diagram: Diagram) {
  const nodesById = new Map(diagram.nodes.map((node) => [node.id, node]));
  const portKey = (p: PortRef) => `${p.nodeId}\u0000${p.port}`;
  const wireInto = new Map(diagram.wires.map((wire) => [portKey(wire.to), wire]));

  function trace(port: PortRef): Trace {
    const elements: Elements = { nodes: [], wires: [] };
    const visited = new Set<string>();
    let current = port;
    for (;;) {
      const wire = wireInto.get(portKey(current));
      const from = wire && nodesById.get(wire.from.nodeId);
      if (!wire || !from) return { elements, problem: "unconnected" };
      elements.wires.push(wire.id);
      if (from.kind !== "branch") return { signal: from.id, elements };
      if (visited.has(from.id)) return { elements, problem: "cycle" };
      visited.add(from.id);
      elements.nodes.push(from.id);
      current = { nodeId: from.id, port: "in" };
    }
  }

  const issues: Issue[] = [];
  let hasBranchCycle = false;
  for (const node of diagram.nodes) {
    for (const port of portsOf(node).filter((p) => p.direction === "in")) {
      const t = trace({ nodeId: node.id, port: port.id });
      if (t.problem === "cycle" && !hasBranchCycle) {
        hasBranchCycle = true;
        issues.push({ subject: "引き出し点", message: "だけでつながった閉路があります", elements: t.elements });
      }
      if (!wireInto.has(portKey({ nodeId: node.id, port: port.id }))) {
        issues.push({ ...describe(node), message: "の入力が未接続です", elements: { nodes: [node.id], wires: [] } });
      }
    }
  }

  const edges: SfgEdge[] = [];
  const addEdge = (node: DiagramNode, port: string, gain: Poly) => {
    const t = trace({ nodeId: node.id, port });
    if (!t.signal) return;
    edges.push({
      from: t.signal,
      to: node.id,
      gain,
      elements: { nodes: [...t.elements.nodes, node.id], wires: t.elements.wires },
    });
  };
  for (const node of diagram.nodes) {
    if (node.kind === "block") addEdge(node, "in", symbol(node.symbol));
    if (node.kind === "sum") {
      node.inputs.forEach((input, i) => addEdge(node, sumInputPortId(i), constant(input.sign === "+" ? 1 : -1)));
    }
  }

  const signals = diagram.nodes
    .filter((node) => node.kind === "input" || node.kind === "block" || node.kind === "sum")
    .map((node) => node.id);

  return { sfg: { signals, edges } satisfies Sfg, issues, trace };
}
