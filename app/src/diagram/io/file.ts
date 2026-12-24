// 図のファイルを開く・保存する（Tauri でのファイルの読み書き）。
// 開いたファイルや「名前を付けて保存」で選んだファイルを覚えておき、以後の「上書き保存」ではそこに上書きする。
// 書き込みは一時ファイルに書いてから置き換える（書き込みの途中で落ちても元のファイルを壊さない。仕様書 12 章）。
// loop-canvas の図（.json）は読めるが、上書きはしない（最初の保存で .mld の名前を聞く）。

import { save } from "@tauri-apps/plugin-dialog";
import { baseName as fileNameOf, dirName, joinPath, readTextFile, writeBinaryFile, writeTextFile } from "../../backend";
import { tr } from "../../i18n";

// 保存先。path がなければまだ保存していない（新しい図や、.json から開いた図）。dir は保存のダイアログを開く場所
export type DiagramFile = { name: string; path?: string; dir?: string };

export const DEFAULT_FILE_NAME = "untitled.mld";

const diagramFilters = () => [{ name: tr("ブロック線図", "Block diagram"), extensions: ["mld"] }];

// ".mld" で終わるようにする。空なら undefined
export function withDiagramExtension(name: string): string | undefined {
  const trimmed = name.trim();
  if (!trimmed) return undefined;
  return /\.mld$/i.test(trimmed) ? trimmed : `${trimmed}.mld`;
}

// 拡張子を除いた名前（書き出す画像のファイル名に使う）
export const baseName = (name: string) => name.replace(/\.[^.]*$/, "") || "diagram";

export const isDiagramPath = (path: string) => /\.(mld|json)$/i.test(path);

// ファイルを読む。.mld 以外（loop-canvas の .json）は、保存先を持たない
export async function readFile(path: string): Promise<{ text: string; file: DiagramFile }> {
  const { text } = await readTextFile(path);
  const name = fileNameOf(path);
  if (/\.mld$/i.test(name)) return { text, file: { name, path } };
  return { text, file: { name: withDiagramExtension(baseName(name))!, dir: dirName(path) } };
}

// 保存のダイアログを開く場所と、初めに出す名前
function defaultPath(current: DiagramFile, startIn?: string): string {
  const dir = current.path ? dirName(current.path) : (current.dir ?? startIn);
  return dir ? joinPath(dir, current.name) : current.name;
}

// 名前を付けて保存。キャンセルされたら undefined を返す
export async function saveFileAs(text: string, current: DiagramFile, startIn?: string): Promise<DiagramFile | undefined> {
  const chosen = await save({ defaultPath: defaultPath(current, startIn), filters: diagramFilters() });
  if (!chosen) return undefined;
  const path = /\.mld$/i.test(chosen) ? chosen : `${chosen}.mld`;
  await writeTextFile(path, text);
  return { name: fileNameOf(path), path };
}

// 上書き保存。保存先がまだなければ、名前を付けて保存と同じく保存先を選ぶ。保存した先を返し、キャンセルされたら undefined を返す
export async function saveFile(text: string, current: DiagramFile, startIn?: string): Promise<DiagramFile | undefined> {
  if (!current.path) return saveFileAs(text, current, startIn);
  await writeTextFile(current.path, text);
  return current;
}

// 画像を書き出す（保存先はダイアログで選ぶ。初めは図のファイルと同じ場所・名前）。キャンセルされたら false
export async function exportFile(data: string | Uint8Array, name: string, current: DiagramFile, startIn?: string): Promise<boolean> {
  const extension = name.split(".").pop() ?? "";
  const chosen = await save({ defaultPath: defaultPath({ ...current, name }, startIn), filters: [{ name: extension.toUpperCase(), extensions: [extension] }] });
  if (!chosen) return false;
  if (typeof data === "string") await writeTextFile(chosen, data);
  else await writeBinaryFile(chosen, data);
  return true;
}
