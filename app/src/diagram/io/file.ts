// 図のファイルを開く・保存する。
// File System Access API を使えるブラウザ（Chrome / Edge など）では、「開く」で開いたファイルと
// 「名前を付けて保存」で選んだファイルを覚えておき、以後の「上書き保存」ではそこに上書きする。
// 使えないブラウザでは、ファイルの選択欄で開き、保存はダウンロードになる。

import { downloadBlob } from "./download";

// 保存先。handle は開いたファイルや保存ダイアログで選んだファイル（あれば「上書き保存」で上書きする）
export type DiagramFile = { name: string; handle?: FileSystemFileHandle };

export const DEFAULT_FILE_NAME = "diagram.json";

// File System Access API のダイアログと書き込みの許可（TypeScript の DOM 型にはまだ含まれていない）
type FileTypes = { description: string; accept: Record<string, string[]> }[];
type SaveFilePicker = (options: {
  suggestedName?: string;
  types?: FileTypes;
  startIn?: FileSystemHandle;
}) => Promise<FileSystemFileHandle>;
type OpenFilePicker = (options: { types?: FileTypes; multiple?: boolean }) => Promise<FileSystemFileHandle[]>;
type PermissionDescriptor = { mode: "read" | "readwrite" };
type PermissionMethods = {
  queryPermission?: (descriptor: PermissionDescriptor) => Promise<PermissionState>;
  requestPermission?: (descriptor: PermissionDescriptor) => Promise<PermissionState>;
};
type Pickers = { showSaveFilePicker?: SaveFilePicker; showOpenFilePicker?: OpenFilePicker };

const savePicker = (): SaveFilePicker | undefined => (window as unknown as Pickers).showSaveFilePicker?.bind(window);
const openPicker = (): OpenFilePicker | undefined => (window as unknown as Pickers).showOpenFilePicker?.bind(window);

const JSON_TYPES: FileTypes = [{ description: "ブロック線図（JSON）", accept: { "application/json": [".json"] } }];

const isAbort = (error: unknown) => error instanceof DOMException && error.name === "AbortError";

// ".json" で終わるようにする。空なら undefined
export function withJsonExtension(name: string): string | undefined {
  const trimmed = name.trim();
  if (!trimmed) return undefined;
  return /\.json$/i.test(trimmed) ? trimmed : `${trimmed}.json`;
}

// 拡張子を除いた名前（書き出す画像のファイル名に使う）
export const baseName = (name: string) => name.replace(/\.[^.]*$/, "") || "diagram";

const jsonBlob = (text: string) => new Blob([text], { type: "application/json" });

// ファイルの選択欄で選ぶ（ダイアログを使えないブラウザ用）。キャンセルされたら undefined
function chooseWithInput(): Promise<File | undefined> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".json,application/json";
    input.addEventListener("change", () => resolve(input.files?.[0]));
    input.addEventListener("cancel", () => resolve(undefined));
    input.click();
  });
}

// ファイルを読む（作業フォルダの一覧から開いたファイルなど）
export async function readFile(handle: FileSystemFileHandle): Promise<{ text: string; file: DiagramFile }> {
  return { text: await (await handle.getFile()).text(), file: { name: handle.name, handle } };
}

// 開く。キャンセルされたら undefined を返す
export async function openFile(): Promise<{ text: string; file: DiagramFile } | undefined> {
  const picker = openPicker();
  if (picker) {
    try {
      const [handle] = await picker({ types: JSON_TYPES, multiple: false });
      return await readFile(handle);
    } catch (error) {
      if (isAbort(error)) return undefined;
      throw error;
    }
  }
  const source = await chooseWithInput();
  return source && { text: await source.text(), file: { name: source.name } };
}

// 開いたファイルは読み込みだけが許可されているので、初めて上書きするときに書き込みの許可を求める（ブラウザが確認する）
async function ensureWritable(handle: FileSystemFileHandle) {
  const { queryPermission, requestPermission } = handle as unknown as PermissionMethods;
  const descriptor: PermissionDescriptor = { mode: "readwrite" };
  if (!queryPermission || (await queryPermission.call(handle, descriptor)) === "granted") return;
  if ((await requestPermission?.call(handle, descriptor)) !== "granted") {
    throw new Error(`${handle.name} への書き込みが許可されなかったため、保存していません`);
  }
}

async function writeTo(handle: FileSystemFileHandle, text: string) {
  await ensureWritable(handle);
  const writable = await handle.createWritable();
  await writable.write(text);
  await writable.close();
}

// 名前を付けて保存。保存ダイアログは今のファイルの場所（まだなければ startIn）で開く。キャンセルされたら undefined を返す
export async function saveFileAs(text: string, current: DiagramFile, startIn?: FileSystemHandle): Promise<DiagramFile | undefined> {
  const picker = savePicker();
  if (picker) {
    try {
      const from = current.handle ?? startIn;
      const handle = await picker({ suggestedName: current.name, types: JSON_TYPES, ...(from ? { startIn: from } : {}) });
      await writeTo(handle, text);
      return { name: handle.name, handle };
    } catch (error) {
      if (isAbort(error)) return undefined;
      throw error;
    }
  }
  const name = withJsonExtension(window.prompt("保存するファイルの名前", current.name) ?? "");
  if (!name) return undefined;
  downloadBlob(jsonBlob(text), name);
  return { name };
}

// 上書き保存。開いたファイルや名前を付けて保存したファイルがあれば、そこに上書きする。
// まだ保存先がなければ、名前を付けて保存と同じく保存先を選ぶ（ダイアログを使えないブラウザでは、今の名前でダウンロードする）。
// 保存した先を返し、キャンセルされたら undefined を返す
export async function saveFile(text: string, current: DiagramFile, startIn?: FileSystemHandle): Promise<DiagramFile | undefined> {
  if (current.handle) {
    await writeTo(current.handle, text);
    return current;
  }
  if (savePicker()) return saveFileAs(text, current, startIn);
  downloadBlob(jsonBlob(text), current.name);
  return current;
}
