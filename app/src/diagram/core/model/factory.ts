// 新しい要素の生成。

import type { Diagram, DiagramNode, NodeKind, Point } from "./types";

// prefix に 1, 2, ... を付けたもののうち、まだ使われていない最小のもの
export function nextId(used: Iterable<string>, prefix: string): string {
  const taken = new Set(used);
  for (let i = 1; ; i++) {
    const id = `${prefix}${i}`;
    if (!taken.has(id)) return id;
  }
}

export function createNode(diagram: Diagram, kind: NodeKind, position: Point): DiagramNode {
  const id = nextId(
    diagram.nodes.map((node) => node.id),
    "n",
  );
  switch (kind) {
    case "input":
      return { id, kind, label: "R(s)", position };
    case "output":
      return { id, kind, label: "Y(s)", position };
    case "block": {
      const symbols = diagram.nodes.flatMap((node) => (node.kind === "block" ? [node.symbol] : []));
      return { id, kind, symbol: nextId(symbols, "G_"), flipped: false, position };
    }
    case "sum":
      return {
        id,
        kind,
        inputs: [
          { side: "left", sign: "+" },
          { side: "bottom", sign: "-" },
        ],
        outputSide: "right",
        position,
      };
    case "branch":
      return { id, kind, position };
    case "fromWorkspace":
    case "toWorkspace": {
      // 名前の初めは Simulink と同じ（simin、simout）
      const name = kind === "fromWorkspace" ? "simin" : "simout";
      const used = diagram.nodes.flatMap((node) => (node.kind === kind ? [node.variable] : []));
      return { id, kind, variable: used.includes(name) ? nextId(used, name) : name, position };
    }
  }
}
