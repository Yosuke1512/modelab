// ノードが持つポートと、その向き・位置。

import { sumInputIndex, sumInputPortId, type DiagramNode, type Side } from "./types";

export type PortDirection = "in" | "out";
export type Port = { id: string; direction: PortDirection };

export function portsOf(node: DiagramNode): Port[] {
  switch (node.kind) {
    case "input":
      return [{ id: "out", direction: "out" }];
    case "output":
      return [{ id: "in", direction: "in" }];
    case "block":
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
      return "right";
    case "output":
      return "left";
    case "block":
      // 左右反転すると、入力が右・出力が左になる
      return (port === "in") !== node.flipped ? "left" : "right";
    case "sum":
      return port === "out" ? node.outputSide : node.inputs[sumInputIndex(port)]?.side;
    case "branch":
      return undefined;
  }
}
