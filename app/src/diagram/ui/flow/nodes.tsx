import { Handle, Position, useUpdateNodeInternals, type NodeProps, type NodeTypes } from "@xyflow/react";
import { Fragment, useEffect, useRef } from "react";
import { PORT_SPACING, portLabel, portOffset, portSide, portsOf } from "../../core/model/ports";
import { SIDES, sumInputPortId, type DiagramNode, type Side, type Terminal } from "../../core/model/types";
import { MATH_SIZE, PORT_LABEL_SIZE } from "../../render/svg";
import { MathLabel } from "../math/MathLabel";
import {
  branchOutHandle,
  type BlockFlowNode,
  type FromWorkspaceFlowNode,
  type ToWorkspaceFlowNode,
  type InputFlowNode,
  type OutputFlowNode,
  type SumFlowNode,
} from "./toFlow";
import { tr, useLang } from "../../../i18n";

const POSITION: Record<Side, Position> = {
  left: Position.Left,
  right: Position.Right,
  top: Position.Top,
  bottom: Position.Bottom,
};

function PortHandle({ node, port, type }: { node: DiagramNode; port: string; type: "source" | "target" }) {
  const offset = portOffset(node, port);
  return <Handle type={type} id={port} position={POSITION[portSide(node, port) ?? "right"]} style={offset ? { top: `calc(50% + ${offset}px)` } : undefined} />;
}

function InputNodeView({ data }: NodeProps<InputFlowNode>) {
  return (
    <div className="lc-terminal">
      <MathLabel text={data.node.label} size={MATH_SIZE.terminal} />
      <PortHandle node={data.node} port="out" type="source" />
    </div>
  );
}

function OutputNodeView({ data }: NodeProps<OutputFlowNode>) {
  return (
    <div className="lc-terminal">
      <PortHandle node={data.node} port="in" type="target" />
      <MathLabel text={data.node.label} size={MATH_SIZE.terminal} />
    </div>
  );
}

function BlockNodeView({ data }: NodeProps<BlockFlowNode>) {
  useLang();
  const { node } = data;
  // ポートが変わったら、React Flow につなぐ口の位置を測り直させる
  // （最初の表示では React Flow が自分で測る。ここでも測ると、このブロックだけで全体表示を済ませてしまう）
  const updateInternals = useUpdateNodeInternals();
  const portKey = [String(node.flipped), ...portsOf(node).map((p) => p.id)].join(" ");
  const measured = useRef(portKey);
  useEffect(() => {
    if (measured.current === portKey) return;
    measured.current = portKey;
    updateInternals(node.id);
  }, [updateInternals, node.id, portKey]);
  if (node.ports) {
    const { inputs, outputs } = node.ports;
    const [left, right] = node.flipped ? [outputs, inputs] : [inputs, outputs];
    const names = (terminals: Terminal[]) => (
      <span className="lc-port-names">
        {terminals.map((t) => (
          <span key={t.id} style={{ height: PORT_SPACING }}>
            <MathLabel text={portLabel(t.label)} size={PORT_LABEL_SIZE} />
          </span>
        ))}
      </span>
    );
    return (
      <div
        className="lc-block lc-block--linked lc-block--ports"
        style={{ height: (Math.max(inputs.length, outputs.length, 1) + 1) * PORT_SPACING }}
        title={tr(`中身: ${node.ref}（ダブルクリックで開く）`, `Inside: ${node.ref} (double-click to open)`)}
      >
        {names(left)}
        <MathLabel text={node.symbol} size={MATH_SIZE.block} />
        {names(right)}
        {portsOf(node).map((p) => (
          <PortHandle key={p.id} node={node} port={p.id} type={p.direction === "in" ? "target" : "source"} />
        ))}
      </div>
    );
  }
  return (
    <div
      className={data.node.ref ? "lc-block lc-block--linked" : "lc-block"}
      title={data.node.ref ? tr(`中身: ${data.node.ref}（ダブルクリックで開く）`, `Inside: ${data.node.ref} (double-click to open)`) : undefined}
    >
      <PortHandle node={data.node} port="in" type="target" />
      <MathLabel text={data.node.symbol} size={MATH_SIZE.block} />
      <PortHandle node={data.node} port="out" type="source" />
    </div>
  );
}

function SumNodeView({ data }: NodeProps<SumFlowNode>) {
  return (
    <div className="lc-sum">
      {data.node.inputs.map((input, i) => (
        <Fragment key={i}>
          <span className={`lc-sum-sign lc-sum-sign--${input.side}`}>{input.sign === "+" ? "+" : "−"}</span>
          <PortHandle node={data.node} port={sumInputPortId(i)} type="target" />
        </Fragment>
      ))}
      <PortHandle node={data.node} port="out" type="source" />
    </div>
  );
}

// 引き出し点の入力ハンドルは点の中心に重ね、結線の終点にだけ使う（点そのものはドラッグで動かせるように）。
// 出力ハンドルは点の外側の四方に置く。
function BranchNodeView() {
  return (
    <div className="lc-branch">
      <Handle type="target" id="in" position={Position.Left} isConnectableStart={false} className="lc-branch-in" />
      {SIDES.map((side) => (
        <Handle key={side} type="source" id={branchOutHandle(side)} position={POSITION[side]} />
      ))}
    </div>
  );
}

// 端の丸い枠に、ラベル（なければ変数の名前）を書く。変数の名前は、マウスを乗せると出る
function WorkspaceNodeView({ data }: NodeProps<FromWorkspaceFlowNode | ToWorkspaceFlowNode>) {
  const { node } = data;
  const from = node.kind === "fromWorkspace";
  return (
    <div className="lc-workspace" title={`${from ? "From" : "To"} Workspace: ${node.variable}`}>
      {node.label ? <MathLabel text={node.label} size={MATH_SIZE.label} /> : <span className="lc-workspace-text">{node.variable}</span>}
      <PortHandle node={node} port={from ? "out" : "in"} type={from ? "source" : "target"} />
    </div>
  );
}

export const nodeTypes: NodeTypes = {
  "lc-input": InputNodeView,
  "lc-output": OutputNodeView,
  "lc-block": BlockNodeView,
  "lc-sum": SumNodeView,
  "lc-branch": BranchNodeView,
  "lc-fromWorkspace": WorkspaceNodeView,
  "lc-toWorkspace": WorkspaceNodeView,
};
