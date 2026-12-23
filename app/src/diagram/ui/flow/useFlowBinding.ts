// ドメインモデルと React Flow の橋渡し。
// ノードとエッジは毎回ドメインモデルから作り直し、React Flow 側の変更は編集操作に変換して返す。
// 計測したサイズと選択状態は表示のための状態なので、履歴には含めずここで持つ。

import type { Connection, Dimensions, OnConnect, OnDelete, OnEdgesChange, OnNodesChange } from "@xyflow/react";
import { useCallback, useMemo, useState } from "react";
import { canConnect, connect, moveNodes, removeElements } from "../../core/model/edit";
import type { Diagram, Point } from "../../core/model/types";
import { routeDiagram } from "../../core/routing/layout";
import type { Elements } from "../../core/derivation";
import type { Tone } from "../../render/svg";
import type { DiagramActions } from "../state/useDiagramHistory";
import { snapToGrid } from "./grid";
import { portRefOf, toFlowEdges, toFlowNodes, type FlowNode, type WireFlowEdge } from "./toFlow";

export type IdSet = ReadonlySet<string>;
export type Selection = { nodes: IdSet; wires: IdSet };
// 図上の強調表示（導出の途中経過や、図の問題箇所）
export type Highlight = { elements: Elements; tone: Tone };

const EMPTY: IdSet = new Set();

function withSelection(selected: IdSet, changes: { id: string; selected: boolean }[]): IdSet {
  if (changes.length === 0) return selected;
  const next = new Set(selected);
  for (const { id, selected: isSelected } of changes) {
    if (isSelected) next.add(id);
    else next.delete(id);
  }
  return next;
}

function without(selected: IdSet, ids: string[]): IdSet {
  if (!ids.some((id) => selected.has(id))) return selected;
  const next = new Set(selected);
  for (const id of ids) next.delete(id);
  return next;
}

export function useFlowBinding(diagram: Diagram, actions: DiagramActions, highlight: Highlight | null) {
  const [measured, setMeasured] = useState<Readonly<Record<string, Dimensions>>>({});
  const [selectedNodes, setSelectedNodes] = useState<IdSet>(EMPTY);
  const [selectedWires, setSelectedWires] = useState<IdSet>(EMPTY);

  const routes = useMemo(() => routeDiagram(diagram, measured), [diagram, measured]);

  const nodes = useMemo<FlowNode[]>(
    () =>
      toFlowNodes(diagram).map((node) => ({
        ...node,
        measured: measured[node.id],
        selected: selectedNodes.has(node.id),
        className: highlight?.elements.nodes.includes(node.id) ? `lc-tone-${highlight.tone}` : undefined,
      })),
    [diagram, measured, selectedNodes, highlight],
  );

  const edges = useMemo<WireFlowEdge[]>(() => {
    // 経路の調整は 1 本ずつ行うので、信号線を 1 本だけ選んでいるときに限ってつまみを出す
    const editing = selectedWires.size === 1 && selectedNodes.size === 0 ? [...selectedWires][0] : undefined;
    return toFlowEdges(diagram, routes).map((edge) => ({
      ...edge,
      selected: selectedWires.has(edge.id),
      data: {
        ...edge.data!,
        tone: highlight?.elements.wires.includes(edge.id) ? highlight.tone : undefined,
        editable: edge.id === editing,
      },
    }));
  }, [diagram, routes, selectedNodes, selectedWires, highlight]);

  // 削除は onDelete でまとめて扱うので、ここでは remove を無視する
  const onNodesChange = useCallback<OnNodesChange<FlowNode>>(
    (changeset) => {
      const moved = new Map<string, Point>();
      const resized: Record<string, Dimensions> = {};
      const selections: { id: string; selected: boolean }[] = [];
      for (const change of changeset.toArray()) {
        if (change.type === "position" && change.position) moved.set(change.id, snapToGrid(change.position));
        else if (change.type === "dimensions" && change.dimensions) resized[change.id] = change.dimensions;
        else if (change.type === "select") selections.push(change);
      }
      if (moved.size > 0) actions.apply((d) => moveNodes(d, moved));
      if (Object.keys(resized).length > 0) setMeasured((prev) => ({ ...prev, ...resized }));
      setSelectedNodes((prev) => withSelection(prev, selections));
    },
    [actions],
  );

  const onEdgesChange = useCallback<OnEdgesChange<WireFlowEdge>>((changeset) => {
    const selections = changeset.toArray().filter((change) => change.type === "select");
    setSelectedWires((prev) => withSelection(prev, selections));
  }, []);

  const onDelete = useCallback<OnDelete<FlowNode, WireFlowEdge>>(
    ({ nodes: deletedNodes, edges: deletedEdges }) => {
      const nodeIds = deletedNodes.map((node) => node.id);
      const wireIds = deletedEdges.map((edge) => edge.id);
      actions.apply((d) => removeElements(d, nodeIds, wireIds));
      setSelectedNodes((prev) => without(prev, nodeIds));
      setSelectedWires((prev) => without(prev, wireIds));
    },
    [actions],
  );

  const onConnect = useCallback<OnConnect>(
    (c) =>
      actions.apply((d) => connect(d, portRefOf(c.source, c.sourceHandle), portRefOf(c.target, c.targetHandle))),
    [actions],
  );

  const isValidConnection = useCallback(
    (c: Connection | WireFlowEdge) =>
      canConnect(diagram, portRefOf(c.source, c.sourceHandle), portRefOf(c.target, c.targetHandle)),
    [diagram],
  );

  // ドラッグ中の連続した移動は、1 回の編集として履歴に積む
  // （ノード単体のドラッグと範囲選択のドラッグで引数の形が違うので、引数を取らない関数にする）
  const onDragStart = useCallback(() => actions.begin(), [actions]);
  const onDragStop = useCallback(() => actions.end(), [actions]);

  const select = useCallback((nodeIds: string[]) => {
    setSelectedNodes(new Set(nodeIds));
    setSelectedWires(EMPTY);
  }, []);

  const selection = useMemo<Selection>(
    () => ({ nodes: selectedNodes, wires: selectedWires }),
    [selectedNodes, selectedWires],
  );

  return {
    flowProps: {
      nodes,
      edges,
      onNodesChange,
      onEdgesChange,
      onDelete,
      onConnect,
      isValidConnection,
      onNodeDragStart: onDragStart,
      onNodeDragStop: onDragStop,
      onSelectionDragStart: onDragStart,
      onSelectionDragStop: onDragStop,
    },
    selection,
    select,
    measured,
    routes,
  };
}
