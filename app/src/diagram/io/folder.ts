// 作業フォルダ（アプリを開いたときに選ぶフォルダ）の中のファイルを扱う。
// 左のファイルの一覧（ファイルを開く・作る・コピーする・移動する・名前を変える・削除する、フォルダを作る）と、
// ブロックの中身を設計した子の図のファイル（親の図と同じフォルダにある）を開くのに使う。
// フォルダを選ぶときに読み書きの許可をもらうので、中のファイルは確認なしに読み書きできる。


// File System Access API のフォルダを選ぶダイアログ（TypeScript の DOM 型にはまだ含まれていない）
type DirectoryPicker = (options: { id?: string; mode?: "read" | "readwrite" }) => Promise<FileSystemDirectoryHandle>;

const directoryPicker = (): DirectoryPicker | undefined =>
  (window as unknown as { showDirectoryPicker?: DirectoryPicker }).showDirectoryPicker?.bind(window);

export const canUseFolders = () => directoryPicker() !== undefined;

// 作業フォルダを選んでもらう。キャンセルされたら undefined
export async function pickFolder(): Promise<FileSystemDirectoryHandle | undefined> {
  const picker = directoryPicker();
  if (!picker) throw new Error("このブラウザではフォルダを扱えません");
  try {
    return await picker({ id: "loop-canvas", mode: "readwrite" });
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") return undefined;
    throw error;
  }
}

export type FolderEntry =
  | { kind: "directory"; name: string; handle: FileSystemDirectoryHandle }
  | { kind: "file"; name: string; handle: FileSystemFileHandle };

const collator = new Intl.Collator("ja", { numeric: true });

// フォルダの中身のうち、一覧に出すもの（フォルダと図のファイル .json）。フォルダを先に、名前の順に並べる。
// . で始まるもの（.git など）は出さない
export async function listFolder(dir: FileSystemDirectoryHandle): Promise<FolderEntry[]> {
  const entries: FolderEntry[] = [];
  for await (const handle of dir.values()) {
    if (handle.name.startsWith(".")) continue;
    if (handle.kind === "directory") {
      entries.push({ kind: "directory", name: handle.name, handle: handle as FileSystemDirectoryHandle });
    } else if (/\.json$/i.test(handle.name)) {
      entries.push({ kind: "file", name: handle.name, handle: handle as FileSystemFileHandle });
    }
  }
  return entries.sort((a, b) => (a.kind === b.kind ? collator.compare(a.name, b.name) : a.kind === "directory" ? -1 : 1));
}

// file があるフォルダ。作業フォルダ root の外にあれば undefined
export async function folderOf(root: FileSystemDirectoryHandle, file: FileSystemFileHandle): Promise<FileSystemDirectoryHandle | undefined> {
  const path = await root.resolve(file);
  if (!path) return undefined;
  let dir = root;
  for (const name of path.slice(0, -1)) dir = await dir.getDirectoryHandle(name);
  return dir;
}

// フォルダの中のフォルダの名前として使える形にする（/ や \ を含まず、. で始まらない）。使えなければ undefined
export function folderNameInFolder(text: string): string | undefined {
  const name = text.trim();
  if (!name || /[\\/]/.test(name) || name.startsWith(".")) return undefined;
  return name;
}

// ".json" で終わるようにする。空なら undefined（loop-canvas の作業フォルダの形。段階 5 のサブシステムで .mld に作り直す）
function withJsonExtension(name: string): string | undefined {
  const trimmed = name.trim();
  if (!trimmed) return undefined;
  return /\.json$/i.test(trimmed) ? trimmed : `${trimmed}.json`;
}

// フォルダの中の図のファイル名として使える形にする（.json を付ける。そのフォルダのファイルだけを扱う）。使えなければ undefined
export function fileNameInFolder(text: string): string | undefined {
  const name = withJsonExtension(text);
  return name && folderNameInFolder(name);
}

// ブロックの記号から、子の図のファイル名の候補を作る（例: G_{1} → G_1.json）
export const suggestedSubsystemName = (symbol: string) => `${symbol.replace(/[^A-Za-z0-9_-]/g, "") || "subsystem"}.json`;

// フォルダの中のファイルを開く。なければ空のファイルを作る（created: true）
export async function openInFolder(
  dir: FileSystemDirectoryHandle,
  name: string,
): Promise<{ handle: FileSystemFileHandle; text: string; created: boolean }> {
  try {
    const handle = await dir.getFileHandle(name);
    const text = await (await handle.getFile()).text();
    return { handle, text, created: text.trim() === "" };
  } catch (error) {
    if (!(error instanceof DOMException && error.name === "NotFoundError")) throw error;
    return { handle: await dir.getFileHandle(name, { create: true }), text: "", created: true };
  }
}

// taken（小文字にした名前）にない名前にする。あれば -2, -3, ... を付ける（例: motor.json → motor-2.json）。
// 大文字と小文字を区別しないファイルシステム（Windows や macOS）でもぶつからないように、小文字で比べる
export function uniqueName(taken: ReadonlySet<string>, name: string): string {
  if (!taken.has(name.toLowerCase())) return name;
  const base = name.replace(/\.json$/i, "");
  for (let i = 2; ; i++) {
    const candidate = `${base}-${i}.json`;
    if (!taken.has(candidate.toLowerCase())) return candidate;
  }
}

// フォルダの中のファイルとフォルダの名前（小文字にしたもの）
async function namesIn(dir: FileSystemDirectoryHandle): Promise<Set<string>> {
  const names = new Set<string>();
  for await (const handle of dir.values()) names.add(handle.name.toLowerCase());
  return names;
}

// フォルダに新しいファイルを作る。同じ名前のファイルかフォルダがあれば作らない
export async function createFileIn(dir: FileSystemDirectoryHandle, name: string, data: Blob | string): Promise<FileSystemFileHandle> {
  if ((await namesIn(dir)).has(name.toLowerCase())) throw new Error(`${dir.name} には既に ${name} があります`);
  const handle = await dir.getFileHandle(name, { create: true });
  const writable = await handle.createWritable();
  await writable.write(data);
  await writable.close();
  return handle;
}

// dir にない名前にする（uniqueName を参照）
export async function freeNameIn(dir: FileSystemDirectoryHandle, name: string): Promise<string> {
  return uniqueName(await namesIn(dir), name);
}

// ファイルを dir にコピーする。同じ名前があれば、ない名前にする（同じフォルダなら複製になる）
export async function copyFileTo(file: FileSystemFileHandle, dir: FileSystemDirectoryHandle): Promise<FileSystemFileHandle> {
  return createFileIn(dir, await freeNameIn(dir, file.name), await file.getFile());
}

// from にあるファイルを、to に name という名前で移す（移す先に書いてから元を消す。名前を変えるときは from と to が同じ）。
// 移す先に同じ名前のファイルかフォルダがあれば移さない。同じフォルダに同じ名前で移すなら何もしない
export async function moveFileTo(
  file: FileSystemFileHandle,
  from: FileSystemDirectoryHandle,
  to: FileSystemDirectoryHandle,
  name = file.name,
): Promise<FileSystemFileHandle> {
  const sameFolder = await from.isSameEntry(to);
  if (sameFolder && name === file.name) return file;
  // 大文字と小文字を区別しないフォルダでは、新しい名前で書いたファイルが元のファイルそのものになり、元を消すと失われる
  if (sameFolder && name.toLowerCase() === file.name.toLowerCase()) {
    throw new Error("大文字と小文字だけが違う名前には変えられません");
  }
  const moved = await createFileIn(to, name, await file.getFile());
  await from.removeEntry(file.name);
  return moved;
}

// フォルダに新しいフォルダを作る。同じ名前のファイルかフォルダがあれば作らない
export async function createFolderIn(dir: FileSystemDirectoryHandle, name: string): Promise<FileSystemDirectoryHandle> {
  if ((await namesIn(dir)).has(name.toLowerCase())) throw new Error(`${dir.name} には既に ${name} があります`);
  return dir.getDirectoryHandle(name, { create: true });
}
