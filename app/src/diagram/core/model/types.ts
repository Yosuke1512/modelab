// ブロック線図のドメインモデル。UI ライブラリには依存しない。

export type Point = { x: number; y: number };
export type Side = "left" | "right" | "top" | "bottom";

// version 2 は loop-canvas の形式（version 1）に、サンプル時間 ts を足したもの。version 1 の図も読み込んで version 2 にする
export type Diagram = {
  version: 2;
  // サンプル時間。なければ連続時間の図（ブロックの式の変数は s。離散時間の図では z）
  ts?: number;
  nodes: DiagramNode[];
  wires: Wire[];
  // 文字パラメータ（K, T など）の数値。ボード線図で使う。ないものは 1 とみなす
  parameters?: Record<string, number>;
};

export const DEFAULT_PARAMETER_VALUE = 1;

// position はノードの中心座標。
export type InputNode = { id: string; kind: "input"; label: string; position: Point };
export type OutputNode = { id: string; kind: "output"; label: string; position: Point };
// ブロックのポート。id と label は、中身の図の端子のもの
export type Terminal = { id: string; label: string };
export type BlockPorts = { inputs: Terminal[]; outputs: Terminal[] };
export type BlockNode = {
  id: string;
  kind: "block";
  symbol: string;
  expr?: string;
  // 中身を設計した子の図のファイル名（この図と同じフォルダ）。あれば expr は子の図の伝達関数から作る
  ref?: string;
  // 中身の図の端子が 1 入力 1 出力でないときの、ポートの並び（blockPorts.ts が中身の図に合わせる）
  ports?: BlockPorts;
  // true のとき、入力が右・出力が左になる（フィードバック経路用）
  flipped: boolean;
  position: Point;
};
export type SumNode = { id: string; kind: "sum"; inputs: SumInput[]; outputSide: Side; position: Point };
export type BranchNode = { id: string; kind: "branch"; position: Point };
// ワークスペースの [時刻 値] の行列を、信号として出す。variable は変数の名前か式（例: [t' u']）。
// label は図での信号の名前（R(s) など）で、なければ変数の名前で呼ぶ
export type FromWorkspaceNode = { id: string; kind: "fromWorkspace"; variable: string; label?: string; position: Point };
// 信号を、ワークスペースの変数（[時刻 値] の行列）に入れる
export type ToWorkspaceNode = { id: string; kind: "toWorkspace"; variable: string; label?: string; position: Point };

export type DiagramNode = InputNode | OutputNode | BlockNode | SumNode | BranchNode | FromWorkspaceNode | ToWorkspaceNode;
export type NodeKind = DiagramNode["kind"];
export type NodeOfKind<K extends NodeKind> = Extract<DiagramNode, { kind: K }>;

export type SumInput = { side: Side; sign: "+" | "-" };

// ポート名: input と fromWorkspace は "out"、output と toWorkspace は "in"、block と branch は "in" / "out"
// （ports を持つ block は "in_<端子の id>" / "out_<端子の id>"）、
// sum は入力ごとに "in0", "in1", ... と出力の "out"。
export type PortRef = { nodeId: string; port: string };

export type Wire = {
  id: string;
  from: PortRef;
  to: PortRef;
  label?: string;
  // 手動で調整した経路。未指定なら自動配線
  waypoints?: Point[];
};

export const SIDES: readonly Side[] = ["left", "right", "top", "bottom"];

export const sumInputPortId = (index: number): string => `in${index}`;
export const sumInputIndex = (port: string): number => (/^in\d+$/.test(port) ? Number(port.slice(2)) : -1);
