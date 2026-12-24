// ドメインモデル → React Flow のノード・エッジへの変換。

import type { Edge, Node } from "@xyflow/react";
import type {
  BlockNode,
  BranchNode,
  FromWorkspaceNode,
  ToWorkspaceNode,
  Diagram,
  DiagramNode,
  InputNode,
  NodeKind,
  OutputNode,
  Point,
  PortRef,
  Side,
  SumNode,
} from "../../core/model/types";
import type { Tone } from "../../render/svg";
import { tr } from "../../../i18n";

// React Flow 組み込みの "input" / "output" タイプとその既定スタイルを避けるため、接頭辞を付ける
type FlowNodeType<K extends NodeKind> = `lc-${K}`;
const flowNodeType = <K extends NodeKind>(kind: K): FlowNodeType<K> => `lc-${kind}`;

type FlowNodeOf<T extends DiagramNode> = Node<{ node: T }, FlowNodeType<T["kind"]>>;
export type InputFlowNode = FlowNodeOf<InputNode>;
export type OutputFlowNode = FlowNodeOf<OutputNode>;
export type BlockFlowNode = FlowNodeOf<BlockNode>;
export type SumFlowNode = FlowNodeOf<SumNode>;
export type BranchFlowNode = FlowNodeOf<BranchNode>;
export type FromWorkspaceFlowNode = FlowNodeOf<FromWorkspaceNode>;
export type ToWorkspaceFlowNode = FlowNodeOf<ToWorkspaceNode>;
export type FlowNode = FromWorkspaceFlowNode | ToWorkspaceFlowNode | InputFlowNode | OutputFlowNode | BlockFlowNode | SumFlowNode | BranchFlowNode;

// editable: 経路調整のつまみを出すか（信号線を 1 本だけ選んでいるとき）
export type WireData = { points?: Point[]; label?: string; arrow: boolean; tone?: Tone; editable?: boolean };
export type WireFlowEdge = Edge<WireData, "wire">;

// ハンドル ID はポート名と同じ。ただし引き出し点の出力は四辺にハンドルがあるので、辺を付けて区別する
export const branchOutHandle = (side: Side): string => `out:${side}`;
export const portRefOf = (nodeId: string, handle: string | null | undefined): PortRef => ({
  nodeId,
  port: handle?.startsWith("out:") ? "out" : (handle ?? ""),
});

export function toFlowNodes(diagram: Diagram): FlowNode[] {
  return diagram.nodes.map(
    (node) => ({ id: node.id, type: flowNodeType(node.kind), position: node.position, data: { node } }) as FlowNode,
  );
}

export function toFlowEdges(diagram: Diagram, routes: ReadonlyMap<string, Point[]>): WireFlowEdge[] {
  const nodesById = new Map(diagram.nodes.map((node) => [node.id, node]));
  const getNode = (id: string): DiagramNode => {
    const node = nodesById.get(id);
    if (!node) throw new Error(tr(`存在しないノードを参照している信号線があります: ${id}`, `A signal refers to a node that does not exist: ${id}`));
    return node;
  };

  return diagram.wires.map((wire) => {
    const from = getNode(wire.from.nodeId);
    const to = getNode(wire.to.nodeId);
    return {
      id: wire.id,
      type: "wire",
      source: from.id,
      // 線の経路は自前で計算するので、引き出し点ではどの辺のハンドルを指定してもよい
      sourceHandle: from.kind === "branch" ? branchOutHandle("right") : wire.from.port,
      target: to.id,
      targetHandle: wire.to.port,
      // 引き出し点に入る線には矢印を付けない
      data: { points: routes.get(wire.id), label: wire.label, arrow: to.kind !== "branch" },
    };
  });
}
