// ブロックの中身を別の図（サブシステム）で設計する。親の図のブロックは、子の図のファイル名（ref。同じフォルダ）を持つ。
// 子の図の入力端子から出力端子への伝達関数を、そのつど（Rust で）ワークスペースの変数で評価して、ブロックの値にする。

import type { BlockNode, Diagram } from "./types";

// 新しく作る子の図: 入力 → ブロック → 出力。ブロックには親のブロックの記号と式をそのまま入れ、
// 作った直後の伝達関数が親のブロックと同じになるようにする。連続・離散（サンプル時間）も親と同じ
export function subsystemTemplate(block: BlockNode, ts?: number): Diagram {
  const v = ts === undefined ? "s" : "z";
  return {
    version: 2,
    ...(ts !== undefined ? { ts } : {}),
    nodes: [
      { id: "u", kind: "input", label: `U(${v})`, position: { x: 0, y: 0 } },
      { id: "g", kind: "block", symbol: block.symbol, ...(block.expr ? { expr: block.expr } : {}), flipped: false, position: { x: 160, y: 0 } },
      { id: "y", kind: "output", label: `Y(${v})`, position: { x: 320, y: 0 } },
    ],
    wires: [
      { id: "w1", from: { nodeId: "u", port: "out" }, to: { nodeId: "g", port: "in" } },
      { id: "w2", from: { nodeId: "g", port: "out" }, to: { nodeId: "y", port: "in" } },
    ],
  };
}

// ブロックの記号から、子の図のファイル名の候補を作る（例: G_{1} → G_1.mld）
export const subsystemFileName = (symbol: string) => `${symbol.replace(/[^A-Za-z0-9_-]/g, "") || "subsystem"}.mld`;

// 同じフォルダの図のファイル名として使える形にする（.mld を付ける）。フォルダを含む名前や、. で始まる名前は undefined
export function diagramFileNameInFolder(text: string): string | undefined {
  const name = text.trim();
  if (!name || /[\\/]/.test(name) || name.startsWith(".")) return undefined;
  return /\.mld$/i.test(name) ? name : `${name}.mld`;
}
