// 図を編集する純粋関数。変化がなければ同じ Diagram を返す（履歴が無駄に積まれないように）。

import { nextId } from "./factory";
import { portDirection } from "./ports";
import {
  DEFAULT_PARAMETER_VALUE,
  sumInputIndex,
  sumInputPortId,
  type Diagram,
  type DiagramNode,
  type NodeKind,
  type NodeOfKind,
  type Point,
  type PortRef,
  type SumInput,
  type SumNode,
  type Wire,
} from "./types";

export function moveNodes(diagram: Diagram, positions: ReadonlyMap<string, Point>): Diagram {
  let changed = false;
  const nodes = diagram.nodes.map((node) => {
    const p = positions.get(node.id);
    if (!p || (p.x === node.position.x && p.y === node.position.y)) return node;
    changed = true;
    return { ...node, position: { x: p.x, y: p.y } };
  });
  return changed ? { ...diagram, nodes } : diagram;
}

// ノードを消すと、そのノードにつながる信号線も消える
export function removeElements(diagram: Diagram, nodeIds: Iterable<string>, wireIds: Iterable<string>): Diagram {
  const removedNodes = new Set(nodeIds);
  const removedWires = new Set(wireIds);
  const nodes = diagram.nodes.filter((node) => !removedNodes.has(node.id));
  const wires = diagram.wires.filter(
    (wire) =>
      !removedWires.has(wire.id) && !removedNodes.has(wire.from.nodeId) && !removedNodes.has(wire.to.nodeId),
  );
  if (nodes.length === diagram.nodes.length && wires.length === diagram.wires.length) return diagram;
  return { ...diagram, nodes, wires };
}

export function addNode(diagram: Diagram, node: DiagramNode): Diagram {
  return { ...diagram, nodes: [...diagram.nodes, node] };
}

export type NodePatch<K extends NodeKind> = Partial<Omit<NodeOfKind<K>, "id" | "kind">>;

function isNoop(target: object, patch: object): boolean {
  return Object.entries(patch).every(([key, value]) => target[key as keyof typeof target] === value);
}

export function updateNode<K extends NodeKind>(diagram: Diagram, id: string, kind: K, patch: NodePatch<K>): Diagram {
  let changed = false;
  const nodes = diagram.nodes.map((node) => {
    if (node.id !== id || node.kind !== kind || isNoop(node, patch)) return node;
    changed = true;
    return { ...node, ...patch } as DiagramNode;
  });
  return changed ? { ...diagram, nodes } : diagram;
}

export function updateWire(diagram: Diagram, id: string, patch: Partial<Pick<Wire, "label" | "waypoints">>): Diagram {
  let changed = false;
  const wires = diagram.wires.map((wire) => {
    if (wire.id !== id || isNoop(wire, patch)) return wire;
    changed = true;
    return { ...wire, ...patch };
  });
  return changed ? { ...diagram, wires } : diagram;
}

// 文字パラメータの値を設定する。いまの値（未設定なら 1）と同じなら同じ図を返す
export function setParameter(diagram: Diagram, name: string, value: number): Diagram {
  if (parameterOf(diagram, name) === value) return diagram;
  return { ...diagram, parameters: { ...diagram.parameters, [name]: value } };
}

export const setParameters = (diagram: Diagram, values: Record<string, number>): Diagram =>
  Object.entries(values).reduce((d, [name, value]) => setParameter(d, name, value), diagram);

// 文字パラメータの値（未設定なら初期値）
export const parameterOf = (diagram: Diagram, name: string): number =>
  diagram.parameters?.[name] ?? DEFAULT_PARAMETER_VALUE;

// 要素と信号線が編集されておらず、パラメータの値も同じか
export function isSameDiagram(a: Diagram, b: Diagram): boolean {
  if (a === b) return true;
  if (a.nodes !== b.nodes || a.wires !== b.wires || a.ts !== b.ts) return false;
  const names = [...Object.keys(a.parameters ?? {}), ...Object.keys(b.parameters ?? {})];
  return names.every((name) => parameterOf(a, name) === parameterOf(b, name));
}

const samePort = (a: PortRef, b: PortRef) => a.nodeId === b.nodeId && a.port === b.port;

// 出力ポートから入力ポートへつなげるか。
// 1 つのポートにつながる信号線は 1 本だけ。信号を分けるときは引き出し点を使う。
export function canConnect(diagram: Diagram, from: PortRef, to: PortRef): boolean {
  if (from.nodeId === to.nodeId) return false;
  const source = diagram.nodes.find((node) => node.id === from.nodeId);
  const target = diagram.nodes.find((node) => node.id === to.nodeId);
  if (!source || !target) return false;
  if (portDirection(source, from.port) !== "out" || portDirection(target, to.port) !== "in") return false;
  return !diagram.wires.some(
    (wire) => samePort(wire.to, to) || (source.kind !== "branch" && samePort(wire.from, from)),
  );
}

export function connect(diagram: Diagram, from: PortRef, to: PortRef): Diagram {
  if (!canConnect(diagram, from, to)) return diagram;
  const id = nextId(
    diagram.wires.map((wire) => wire.id),
    "w",
  );
  return { ...diagram, wires: [...diagram.wires, { id, from, to }] };
}

function updateSum(diagram: Diagram, id: string, update: (sum: SumNode) => SumNode): Diagram {
  let changed = false;
  const nodes = diagram.nodes.map((node) => {
    if (node.id !== id || node.kind !== "sum") return node;
    const next = update(node);
    if (next !== node) changed = true;
    return next;
  });
  return changed ? { ...diagram, nodes } : diagram;
}

export function addSumInput(diagram: Diagram, id: string, input: SumInput): Diagram {
  return updateSum(diagram, id, (sum) => ({ ...sum, inputs: [...sum.inputs, input] }));
}

export function updateSumInput(diagram: Diagram, id: string, index: number, patch: Partial<SumInput>): Diagram {
  return updateSum(diagram, id, (sum) => {
    const input = sum.inputs[index];
    if (!input || isNoop(input, patch)) return sum;
    return { ...sum, inputs: sum.inputs.map((x, i) => (i === index ? { ...x, ...patch } : x)) };
  });
}

// 消した入力につながる信号線も消し、後ろの入力のポート名（in0, in1, ...）を詰める
export function removeSumInput(diagram: Diagram, id: string, index: number): Diagram {
  const removed = updateSum(diagram, id, (sum) =>
    index in sum.inputs ? { ...sum, inputs: sum.inputs.filter((_, i) => i !== index) } : sum,
  );
  if (removed === diagram) return diagram;

  const wires = removed.wires.flatMap((wire) => {
    if (wire.to.nodeId !== id) return [wire];
    const i = sumInputIndex(wire.to.port);
    if (i === index) return [];
    return i > index ? [{ ...wire, to: { ...wire.to, port: sumInputPortId(i - 1) } }] : [wire];
  });
  return { ...removed, wires };
}
