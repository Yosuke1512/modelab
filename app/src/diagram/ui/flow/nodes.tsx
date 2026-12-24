import { Handle, Position, type NodeProps, type NodeTypes } from "@xyflow/react";
import { Fragment } from "react";
import { portSide } from "../../core/model/ports";
import { SIDES, sumInputPortId, type DiagramNode, type Side } from "../../core/model/types";
import { MATH_SIZE } from "../../render/svg";
import { MathLabel } from "../math/MathLabel";
import {
  branchOutHandle,
  type BlockFlowNode,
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
  return <Handle type={type} id={port} position={POSITION[portSide(node, port) ?? "right"]} />;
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

export const nodeTypes: NodeTypes = {
  "lc-input": InputNodeView,
  "lc-output": OutputNodeView,
  "lc-block": BlockNodeView,
  "lc-sum": SumNodeView,
  "lc-branch": BranchNodeView,
};
