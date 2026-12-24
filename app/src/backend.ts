// Rust（src-tauri）のコマンドの呼び出しと、やり取りするデータの型。

import { Channel, invoke } from "@tauri-apps/api/core";
import type { LoadedSettings } from "./settings";
import type { Derivation, NumericView, SignalRef, TfView } from "./diagram/core/derivation";

export type OutputItem = { kind: "text" | "warning"; text: string } | { kind: "clear" };
// エラーが起きた場所。file がなければコンソールの入力。行と列は 1 から
export type ErrorLocation = { file: string | null; function: string | null; line: number; column: number };
// stack は呼び出しの経路（内側から外側へ）
export type EvalError = { message: string; identifier: string; location: ErrorLocation | null; stack: ErrorLocation[] };
export type VarInfo = { name: string; class: string; size: string; value: string };
// output は実行中に送らなかった残りの出力。streamed は実行中に送ったかたまりの数
export type EvalReply = {
  output: OutputItem[];
  streamed: number;
  error: EvalError | null;
  clearConsole: boolean;
  variables: VarInfo[];
  cwd: string;
  // open・edit で開くファイル
  open: string[];
  // mv で移したファイルとフォルダ（元、先）
  moved: [from: string, to: string][];
  // exit・quit で、アプリの終了を頼まれた（保存していない文書を確かめてから閉じる）
  exit: boolean;
};
// 実行中に送られる出力のかたまり。seq は 0 から順に増える
export type OutputChunk = { seq: number; items: OutputItem[] };

// 色は MATLAB の 1 文字の名前（r, g, b …）。line が null なら線を引かない
export type LineStyle = { color: string | null; line: string | null; marker: string | null };
export type SeriesKind = "line" | "stem" | "stairs";
// NaN と Inf は null で届く（線はそこで切れる）
export type Series = { x: (number | null)[]; y: (number | null)[]; style: LineStyle; kind: SeriesKind; label: string | null };
export type Scale = "linear" | "log";
// subplot の 1 つの軸。position は 1 から（行ごとに左から右）。xlim・ylim が null なら自動
export type Axes = {
  position: number;
  title: string;
  xlabel: string;
  ylabel: string;
  series: Series[];
  hold: boolean;
  xscale: Scale;
  yscale: Scale;
  grid: boolean;
  legend: boolean;
  xlim: [number, number] | null;
  ylim: [number, number] | null;
  // 同じ番号の軸は、横軸の拡大・移動を連動させる（ボード線図のゲインと位相）
  xlink: number | null;
  // 縦軸の目盛りを角度向き（15・30・45・90・180° の倍数）にする
  ytickDegrees: boolean;
  // 目盛りの数値の書式（xtickformat・ytickformat）。null なら有効数字で決める
  xtickFormat: string | null;
  ytickFormat: string | null;
  // 縦と横の 1 目盛りの長さをそろえる（axis equal）
  equal: boolean;
  // 特性値の点（ステップ応答）。series は色をそろえる線の番号
  marks: Mark[];
};

export type Mark = { x: number; y: number; label: string; series: number };
// digits は figdigits で決めた有効数字（null なら設定ファイルの値）、digitsSet は figdigits を実行した回数
export type Figure = { id: number; rows: number; cols: number; axes: Axes[]; current: number; digits: number | null; digitsSet: number };
// saveas・exportgraphics で頼まれた図の画像。revision が画面の図と同じなら、画面で見えている範囲で描く
export type FigureExportRequest = { request: number; revision: number; figure: Figure; format: "png" | "svg"; resolution: number };
// revision は更新のたびに増える
export type FigureView = Figure & { revision: number };

// 行列エディタに出す変数の一部。cells は row 行目・col 列目（0 始まり）からの表示用の文字
export type VariableSlice = {
  name: string;
  class: string;
  rows: number;
  cols: number;
  complex: boolean;
  editable: boolean;
  row: number;
  col: number;
  cells: string[][];
  text: string | null;
};

export type DirEntry = { name: string; path: string; isDir: boolean; size: number; modified: number | null };
export type TextFile = { text: string; encoding: "utf8" | "shiftJis"; modified: number | null };

export function evaluate(code: string, onChunk: (chunk: OutputChunk) => void = () => {}): Promise<EvalReply> {
  const output = new Channel<OutputChunk>();
  output.onmessage = onChunk;
  return invoke<EvalReply>("eval", { code, output });
}

export const interrupt = () => invoke<void>("interrupt");
export const listVariables = () => invoke<VarInfo[]>("variables");
export const complete = (prefix: string) => invoke<string[]>("complete", { prefix });
/** パスの補完の候補（token の最後の / の後ろで始まるファイル・フォルダ。フォルダには / が付く） */
export const completePath = (token: string, dirsOnly: boolean) => invoke<string[]>("complete_path", { token, dirsOnly });
export const variableSlice = (name: string, row: number, col: number, rows: number, cols: number) =>
  invoke<VariableSlice | null>("variable_slice", { name, row, col, rows, cols });
export const getCwd = () => invoke<string>("get_cwd");
export const setCwd = (path: string) => invoke<string>("set_cwd", { path });
export const figureExported = (request: number, bytes: Uint8Array | null, error: string | null) => invoke<void>("figure_exported", { request, bytes: bytes && Array.from(bytes), error });
export const listFigures = () => invoke<FigureView[]>("list_figures");
export const closeFigure = (id: number) => invoke<void>("close_figure", { id });
/** 表示の言語（エラー・警告・help の言語）を Rust の側に伝える */
export const setLanguage = (language: "ja" | "en") => invoke<void>("set_language", { language });
/** 起動したときにコマンドラインで渡されたファイル（.mld・.m の絶対パス）。最初の 1 回だけ返す */
export const takeStartupFiles = () => invoke<string[]>("take_startup_files");
/** 授業のサンプルをドキュメントの modelab/samples に写して（もうあるファイルは上書きしない）、その場所を返す */
export const openSamples = () => invoke<string>("open_samples");

/** 異常終了からの復旧のための、保存していない文書の中身（app/src-tauri/src/recovery.rs） */
export type RecoveryEntry = { key: string; kind: "script" | "diagram"; path: string | null; title: string; text: string; savedAt: number };
export const writeRecovery = (entry: RecoveryEntry) => invoke<void>("recovery_write", { entry });
export const removeRecovery = (key: string) => invoke<void>("recovery_remove", { key });
export const listRecovery = () => invoke<RecoveryEntry[]>("recovery_list");
export const clearRecovery = () => invoke<void>("recovery_clear");
export const writeBinaryFile = (path: string, bytes: Uint8Array) => invoke<void>("write_binary_file", { path, bytes: Array.from(bytes) });

export const listDir = (path: string) => invoke<DirEntry[]>("list_dir", { path });
export const readTextFile = (path: string) => invoke<TextFile>("read_text_file", { path });
export const writeTextFile = (path: string, text: string) => invoke<number | null>("write_text_file", { path, text });
export const fileModified = (path: string) => invoke<number | null>("file_modified", { path });
export const createFile = (path: string) => invoke<void>("create_file", { path });
export const createDir = (path: string) => invoke<void>("create_dir", { path });
export const renamePath = (from: string, to: string) => invoke<void>("rename_path", { from, to });
/** フォルダ dir の中に移し、移した先のパスを返す。同じ名前のファイルがあって overwrite でなければ、移さずに null */
export const moveInto = (from: string, dir: string, overwrite: boolean) => invoke<string | null>("move_into", { from, dir, overwrite });
export const trashPath = (path: string) => invoke<void>("trash_path", { path });
/** 設定ファイル（ホームの .modelab）を読む。なければ、ひな形を作る */
export const loadSettings = () => invoke<LoadedSettings>("load_settings");
export const checkSyntax = (text: string) => invoke<EvalError | null>("check_syntax", { text });

// ブロック線図（diagram は図の JSON）の、入力端子 input から target への伝達関数
export const deriveDiagram = (diagram: string, input: string, target: SignalRef) => invoke<Derivation>("derive_diagram", { diagram, input, target });
// file は図のファイル（まだ保存していなければ null）、dir は中身の図を探すフォルダ（file がないときに使う）
export const diagramNumeric = (diagram: string, input: string, target: SignalRef, file: string | null, dir: string) =>
  invoke<NumericView>("diagram_numeric", { diagram, input, target, file, dir });

/** 図をシミュレーションして、To Workspace の変数をワークスペースに入れる。written は入れた変数の名前 */
export const simulateDiagram = (diagram: string, file: string | null, dir: string) =>
  invoke<{ written: string[]; variables: VarInfo[] }>("simulate_diagram", { diagram, file, dir });

// 応答パネルの計算（Rust の modelab_lang::analysis）。求められない点は null
export type BodeData = { w: number[]; magnitudeDb: (number | null)[]; phaseDeg: (number | null)[] };
export type NyquistData = { w: number[]; re: (number | null)[]; im: (number | null)[]; extent: [number, number, number, number] };
export type ResponseKind = "step" | "ramp" | "impulse";
export type StepCharacteristics = {
  finalValue: number;
  delayTime: number | null;
  riseTime: number | null;
  peakTime: number | null;
  overshootPercent: number;
  settlingTime2: number | null;
  settlingTime5: number | null;
};
export type Analysis = { poles: [number, number][]; stable: boolean; step: StepCharacteristics | null; rampError: number | null };
export type TimeData = { t: number[]; y: (number | null)[]; input: number[] | null; discrete: boolean; analysis: Analysis };

const tfArg = (tf: TfView) => ({ num: tf.num, den: tf.den, ts: tf.ts });
export const tfBode = (tf: TfView, wmin: number, wmax: number) => invoke<BodeData>("tf_bode", { tf: tfArg(tf), wmin, wmax });
export const tfNyquist = (tf: TfView, wmin: number, wmax: number) => invoke<NyquistData>("tf_nyquist", { tf: tfArg(tf), wmin, wmax });
export const tfTime = (tf: TfView, kind: ResponseKind, tEnd: number) => invoke<TimeData>("tf_time", { tf: tfArg(tf), kind, tEnd });
export const tfSimulate = (tf: TfView, t: number[], u: number[]) => invoke<(number | null)[]>("tf_simulate", { tf: tfArg(tf), t, u });

// パスの操作（Windows の「\」と、ほかの「/」の両方を扱う）
export function joinPath(dir: string, name: string): string {
  const separator = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  return dir.endsWith("/") || dir.endsWith("\\") ? dir + name : dir + separator + name;
}

export function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function dirName(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (index < 0) return path;
  // ルート（/ や C:\）は残す
  if (index === 0) return path.slice(0, 1);
  if (/^[A-Za-z]:$/.test(path.slice(0, index))) return path.slice(0, index + 1);
  return path.slice(0, index);
}

export function samePath(a: string, b: string): boolean {
  const normalize = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  return normalize(a) === normalize(b);
}
