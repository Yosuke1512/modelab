// テスト用に、ブロック線図を短く書くためのヘルパー（位置は使わないので原点に置く）。

import type { Diagram, DiagramNode, Side } from "../model/types";

const at = { x: 0, y: 0 };
const SUM_SIDES: Side[] = ["left", "bottom", "top"];

export const input = (id: string, label = id): DiagramNode => ({ id, kind: "input", label, position: at });
export const output = (id: string, label = id): DiagramNode => ({ id, kind: "output", label, position: at });
export const block = (id: string, symbol = id): DiagramNode => ({ id, kind: "block", symbol, flipped: false, position: at });
export const branch = (id: string): DiagramNode => ({ id, kind: "branch", position: at });
// signs は入力ごとの符号。"+-" なら 左から＋、下から−
export const sum = (id: string, signs: string): DiagramNode => ({
  id,
  kind: "sum",
  inputs: [...signs].map((sign, i) => ({ side: SUM_SIDES[i], sign: sign as "+" | "-" })),
  outputSide: "right",
  position: at,
});

// 信号線は "from>to" で書く。ポートを省略すると、出力側は "out"、入力側は "in" とみなす。
// 例: "r>s.in0", "s>g"。末尾に "#ラベル" を付けるとラベルになる（例: "s>g#E(s)"）
export function diagramOf(nodes: DiagramNode[], wires: string[]): Diagram {
  return {
    version: 2,
    nodes,
    wires: wires.map((spec, i) => {
      const [route, label] = spec.split("#");
      const [from, to] = route.split(">");
      const [fromNode, fromPort = "out"] = from.split(".");
      const [toNode, toPort = "in"] = to.split(".");
      return {
        id: `w${i + 1}`,
        from: { nodeId: fromNode, port: fromPort },
        to: { nodeId: toNode, port: toPort },
        ...(label ? { label } : {}),
      };
    }),
  };
}
