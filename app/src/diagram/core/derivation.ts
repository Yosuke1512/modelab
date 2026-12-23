// 図の伝達関数の導出（Rust の modelab_lang::diagram）の結果の型。Tauri のコマンド derive_diagram が、この形の JSON を返す。

import type { Poly } from "./mason/poly";

// 図の上で強調表示する要素
export type Elements = { nodes: string[]; wires: string[] };

// 図の問題。subject と label（数式として表示する記号やラベル）のあとに message が続く。例:「ブロック」「G_1」「の入力が未接続です」
export type Issue = { subject: string; label?: string; message: string; elements: Elements };

// 出力として選べる信号: 出力端子か、信号線
export type SignalRef = { kind: "output"; nodeId: string } | { kind: "wire"; wireId: string };

export type DerivedTerm = { gain: Poly; elements: Elements };

export type Derivation = {
  issues: Issue[];
  error?: string;
  result?: {
    numerator: Poly;
    denominator: Poly;
    paths: (DerivedTerm & { cofactor: Poly })[];
    loops: DerivedTerm[];
    nonTouching: { loops: number[]; elements: Elements }[];
  };
};

// 数値の形（ブロックの式をワークスペースで評価して minreal で約分したもの）。求められなければ、ブロックごとの理由かほかの理由
export type TfView = { num: number[]; den: number[]; ts: number | null; tex: string };
export type BlockProblem = { symbol: string; message: string };
// 応答パネルで値を変えられる変数（ブロックの式に出てくる実数のスカラーと、まだ決まっていない名前。value が null なら未定義）
export type DiagramVariable = { name: string; value: number | null };
export type NumericView = { tf: TfView | null; problems: BlockProblem[]; error: string | null; variables: DiagramVariable[] };
