// ノードが持つポートと、その向き・位置。

import { inPort, outPort } from "./blockPorts";
import { sumInputIndex, sumInputPortId, type DiagramNode, type Side } from "./types";

export type PortDirection = "in" | "out";
export type Port = { id: string; direction: PortDirection };

export function portsOf(node: DiagramNode): Port[] {
  switch (node.kind) {
    case "input":
    case "fromWorkspace":
      return [{ id: "out", direction: "out" }];
    case "output":
    case "toWorkspace":
      return [{ id: "in", direction: "in" }];
    case "block":
      if (node.ports) {
        return [
          ...node.ports.inputs.map((t) => ({ id: inPort(t.id), direction: "in" as const })),
          ...node.ports.outputs.map((t) => ({ id: outPort(t.id), direction: "out" as const })),
        ];
      }
      return [
        { id: "in", direction: "in" },
        { id: "out", direction: "out" },
      ];
    case "branch":
      return [
        { id: "in", direction: "in" },
        { id: "out", direction: "out" },
      ];
    case "sum":
      return [
        ...node.inputs.map((_, i) => ({ id: sumInputPortId(i), direction: "in" as const })),
        { id: "out", direction: "out" },
      ];
  }
}

export function portDirection(node: DiagramNode, port: string): PortDirection | undefined {
  return portsOf(node).find((p) => p.id === port)?.direction;
}

// ポートがノードのどの辺にあるか。引き出し点はどの辺からでも出入りできるので undefined
export function portSide(node: DiagramNode, port: string): Side | undefined {
  switch (node.kind) {
    case "input":
    case "fromWorkspace":
      return "right";
    case "output":
    case "toWorkspace":
      return "left";
    case "block":
      // 左右反転すると、入力が右・出力が左になる
      return (port === "in" || port.startsWith("in_")) !== node.flipped ? "left" : "right";
    case "sum":
      return port === "out" ? node.outputSide : node.inputs[sumInputIndex(port)]?.side;
    case "branch":
      return undefined;
  }
}

// 多入力多出力のブロックの、ポートの間隔（グリッドの倍の幅にして、線がまっすぐになるようにする）
export const PORT_SPACING = 20;

// 辺の中央からの、ポートの下へのずれ
export function portOffset(node: DiagramNode, port: string): number {
  if (node.kind !== "block" || !node.ports) return 0;
  const { inputs, outputs } = node.ports;
  const ids = port.startsWith("in_") ? inputs.map((t) => inPort(t.id)) : outputs.map((t) => outPort(t.id));
  const index = ids.indexOf(port);
  return index < 0 ? 0 : (index - (ids.length - 1) / 2) * PORT_SPACING;
}

// ポートのところに書く端子の名前（"U_1(s)" → "U_1"）
export const portLabel = (label: string): string => label.replace(/\s*(\((s|z|t)\)|\[k\])$/, "");
