// Rust（src-tauri）のコマンドの呼び出しと、やり取りするデータの型。

import { invoke } from "@tauri-apps/api/core";

export type OutputItem = { kind: "text" | "warning"; text: string };
// エラーが起きた場所。file がなければコンソールの入力。行と列は 1 から
export type ErrorLocation = { file: string | null; function: string | null; line: number; column: number };
// stack は呼び出しの経路（内側から外側へ）
export type EvalError = { message: string; identifier: string; location: ErrorLocation | null; stack: ErrorLocation[] };
export type VarInfo = { name: string; class: string; size: string; value: string };
export type EvalReply = { output: OutputItem[]; error: EvalError | null; clearConsole: boolean; variables: VarInfo[] };

// 色は MATLAB の 1 文字の名前（r, g, b …）。line が null なら線を引かない
export type LineStyle = { color: string | null; line: string | null; marker: string | null };
// NaN と Inf は null で届く（線はそこで切れる）
export type Series = { x: (number | null)[]; y: (number | null)[]; style: LineStyle };
export type Figure = { id: number; title: string; xlabel: string; ylabel: string; series: Series[]; hold: boolean };
// revision は更新のたびに増える
export type FigureView = Figure & { revision: number };

export const evaluate = (code: string) => invoke<EvalReply>("eval", { code });
export const interrupt = () => invoke<void>("interrupt");
export const listVariables = () => invoke<VarInfo[]>("variables");
export const getFigure = (id: number) => invoke<FigureView | null>("get_figure", { id });
