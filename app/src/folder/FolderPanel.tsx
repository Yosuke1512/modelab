// 現在のフォルダ。ファイルとフォルダを並べ、フォルダはダブルクリックで移動、スクリプトはエディタで開く。
// MAT ファイルはダブルクリックで読み込む。右クリックで新規作成・名前の変更・ごみ箱へ、CSV を変数に読み込む。
// ファイルとフォルダは、ドラッグで一覧のフォルダや、上のフォルダ（「..」、パスの途中のフォルダ、↑）に移せる。
// コマンドを実行したときとウィンドウに戻ったときに読み直す。

import { useCallback, useEffect, useState, type MouseEvent } from "react";
import { baseName, createDir, createFile, dirName, joinPath, listDir, moveInto, renamePath, samePath, trashPath, type DirEntry } from "../backend";
import { breadcrumbs, startFileDrag } from "./fileDrag";
import { ContextMenu, type MenuItem, type MenuState } from "../common/ContextMenu";
import { tr, useLang } from "../i18n";
import { alertDialog, confirmDialog } from "../common/dialogs";

type Props = {
  cwd: string;
  // 変わるたびに読み直す（コマンドを実行するたびに増える）
  refreshToken: number;
  onChangeDir: (path: string) => void;
  onOpenFile: (path: string) => void;
  // 空の図のファイルを作って開く
  onCreateDiagram: (path: string) => Promise<void>;
  // コンソールでコマンドを実行する（MAT の読み込みなど）
  onRun: (code: string) => void;
  // ファイルかフォルダを移した・名前を変えた（開いている文書の保存先を合わせる）
  onMoved: (from: string, to: string) => void;
  // 授業のサンプルを開く
  onOpenSamples: () => void;
};

// コマンドに書くファイルの指定。現在のフォルダのファイルなら名前だけ
function fileArgument(entry: DirEntry, cwd: string): string {
  const inCwd = samePath(dirName(entry.path), cwd);
  return `'${(inCwd ? entry.name : entry.path).replace(/'/g, "''")}'`;
}

// ファイル名から変数名を作る（data-1.csv → data_1）
export function variableNameOf(fileName: string): string {
  const stem = fileName.replace(/\.[^.]*$/, "").replace(/[^A-Za-z0-9_]/g, "_");
  return /^[A-Za-z]/.test(stem) ? stem : `X${stem}`;
}

function kindOf(entry: DirEntry): string {
  if (entry.isDir) return "folder";
  const ext = entry.name.split(".").pop()?.toLowerCase() ?? "";
  if (ext === "m") return "script";
  if (ext === "mat") return "data";
  if (ext === "csv" || ext === "txt") return "text";
  // loop-canvas の図（.json）も、図として開く
  if (ext === "mld" || ext === "json") return "diagram";
  return "file";
}

const ICONS: Record<string, string> = { folder: "📁", script: "📄", data: "🗃", text: "🗒", diagram: "🔷", file: "・" };

export function FolderPanel({ cwd, refreshToken, onChangeDir, onOpenFile, onCreateDiagram, onRun, onMoved, onOpenSamples }: Props) {
  useLang();
  const [entries, setEntries] = useState<DirEntry[]>([]);
  const [error, setError] = useState<string>();
  const [selected, setSelected] = useState<string>();
  const [menu, setMenu] = useState<MenuState>();
  // ドラッグしているもの。dir は落とす先（落とせない所では undefined）
  const [drag, setDrag] = useState<{ entry: DirEntry; x: number; y: number; dir?: string }>();
  const [reloadCount, setReloadCount] = useState(0);
  const reload = useCallback(() => setReloadCount((n) => n + 1), []);

  useEffect(() => {
    if (!cwd) return;
    let disposed = false;
    listDir(cwd)
      .then((list) => {
        if (disposed) return;
        setEntries(list);
        setError(undefined);
      })
      .catch((e) => !disposed && setError(String(e)));
    return () => {
      disposed = true;
    };
  }, [cwd, refreshToken, reloadCount]);

  useEffect(() => {
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, [reload]);

  const report = (e: unknown) => void alertDialog(String(e));

  const newFile = async () => {
    const name = window.prompt(tr("新しいスクリプトの名前", "Name of the new script"), "untitled.m");
    if (!name) return;
    const file = name.includes(".") ? name : `${name}.m`;
    try {
      await createFile(joinPath(cwd, file));
      reload();
      if (file.endsWith(".m")) onOpenFile(joinPath(cwd, file));
    } catch (e) {
      report(e);
    }
  };

  const newDiagram = async () => {
    const name = window.prompt(tr("新しい図の名前", "Name of the new diagram"), "untitled.mld");
    if (!name) return;
    const file = /\.mld$/i.test(name) ? name : `${name}.mld`;
    try {
      await onCreateDiagram(joinPath(cwd, file));
      reload();
    } catch (e) {
      report(e);
    }
  };

  const newFolder = async () => {
    const name = window.prompt(tr("新しいフォルダの名前", "Name of the new folder"), tr("新しいフォルダ", "New folder"));
    if (!name) return;
    try {
      await createDir(joinPath(cwd, name));
      reload();
    } catch (e) {
      report(e);
    }
  };

  const rename = async (entry: DirEntry) => {
    const name = window.prompt(tr("新しい名前", "New name"), entry.name);
    if (!name || name === entry.name) return;
    try {
      await renamePath(entry.path, joinPath(cwd, name));
      onMoved(entry.path, joinPath(cwd, name));
      reload();
    } catch (e) {
      report(e);
    }
  };

  const moveTo = async (entry: DirEntry, dir: string) => {
    try {
      let moved = await moveInto(entry.path, dir, false);
      if (moved === null) {
        const question = tr(`移す先に「${entry.name}」がすでにあります。上書きしますか？`, `"${entry.name}" already exists in the destination. Overwrite it?`);
        if (!(await confirmDialog(question))) return;
        moved = await moveInto(entry.path, dir, true);
      }
      if (moved !== null) onMoved(entry.path, moved);
      setSelected(undefined);
    } catch (e) {
      report(e);
    }
    reload();
  };

  // 落とす先になる要素に付ける
  const dropTarget = (dir: string) => ({ "data-drop-dir": dir, "data-drop-over": drag?.dir === dir || undefined });

  const remove = async (entry: DirEntry) => {
    if (!(await confirmDialog(tr(`「${entry.name}」をごみ箱に入れますか？`, `Move "${entry.name}" to the trash?`)))) return;
    try {
      await trashPath(entry.path);
      reload();
    } catch (e) {
      report(e);
    }
  };

  const load = (entry: DirEntry) => onRun(`load(${fileArgument(entry, cwd)})`);
  // 行の多いファイルで、コンソールの表示に時間がかからないように、; を付ける（値はワークスペースで見られる）
  const readTable = (entry: DirEntry) => onRun(`${variableNameOf(entry.name)} = readmatrix(${fileArgument(entry, cwd)});`);

  const open = (entry: DirEntry) => {
    if (entry.isDir) onChangeDir(entry.path);
    else if (kindOf(entry) === "data") load(entry);
    else if (["script", "text", "diagram"].includes(kindOf(entry))) onOpenFile(entry.path);
  };

  const showMenu = (event: MouseEvent, entry?: DirEntry) => {
    event.preventDefault();
    event.stopPropagation();
    const common: MenuItem[] = [
      { label: tr("新しいスクリプト", "New script"), onSelect: () => void newFile() },
      { label: tr("新しい図", "New diagram"), onSelect: () => void newDiagram() },
      { label: tr("新しいフォルダ", "New folder"), onSelect: () => void newFolder() },
      { label: tr("読み直す", "Refresh"), onSelect: reload },
      { label: tr("授業のサンプルを開く", "Open the lesson samples"), onSelect: onOpenSamples },
    ];
    const kind = entry && kindOf(entry);
    const items: MenuItem[] = entry
      ? [
          kind === "data"
            ? { label: tr("読み込む（load）", "Load (load)"), onSelect: () => load(entry) }
            : { label: entry.isDir ? tr("開く（このフォルダへ移動）", "Open (go to this folder)") : tr("開く", "Open"), onSelect: () => open(entry), disabled: !entry.isDir && !["script", "text", "diagram"].includes(kind ?? "") },
          ...(kind === "text" ? [{ label: tr("変数に読み込む（readmatrix）", "Read into a variable (readmatrix)"), onSelect: () => readTable(entry) }] : []),
          { label: tr("名前の変更", "Rename"), onSelect: () => void rename(entry) },
          { label: tr("ごみ箱に入れる", "Move to trash"), onSelect: () => void remove(entry), danger: true },
          "separator",
          ...common,
        ]
      : common;
    if (entry) setSelected(entry.path);
    setMenu({ x: event.clientX, y: event.clientY, items });
  };

  const parent = dirName(cwd);

  return (
    <section className="ml-panel" onContextMenu={(e) => showMenu(e)}>
      <div className="ml-panel-header">
        <span>{tr("現在のフォルダ", "Current folder")}</span>
        <button type="button" className="ml-header-button" onClick={() => onChangeDir(parent)} disabled={parent === cwd} {...dropTarget(parent)} title={tr("上のフォルダへ", "Up one folder")}>
          ↑
        </button>
        <button type="button" className="ml-header-button" onClick={reload} title={tr("読み直す", "Refresh")}>
          ↻
        </button>
      </div>
      <nav className="ml-folder-path" title={cwd} aria-label={tr("現在のフォルダの場所", "Location of the current folder")}>
        {breadcrumbs(cwd).map((crumb, i, all) => (
          <span key={crumb.path}>
            {i > 0 && !/[\\/]$/.test(all[i - 1].label) && <span className="ml-crumb-separator">{cwd.includes("\\") ? "\\" : "/"}</span>}
            <button type="button" className="ml-crumb" onClick={() => i < all.length - 1 && onChangeDir(crumb.path)} aria-current={i === all.length - 1 || undefined} {...dropTarget(crumb.path)}>
              {crumb.label}
            </button>
          </span>
        ))}
      </nav>
      {error ? (
        <p className="ml-empty">{error}</p>
      ) : (
        <ul className="ml-files" role="listbox" aria-label={tr("ファイルとフォルダ", "Files and folders")}>
          {parent !== cwd && (
            <li
              role="option"
              aria-selected={false}
              className="ml-file ml-file--folder"
              onDoubleClick={() => onChangeDir(parent)}
              title={tr(`上のフォルダ: ${parent}`, `Parent folder: ${parent}`)}
              {...dropTarget(parent)}
            >
              <span className="ml-file-icon" aria-hidden="true">
                {ICONS.folder}
              </span>
              <span className="ml-file-name">..</span>
            </li>
          )}
          {entries.map((entry) => (
            <li
              key={entry.path}
              role="option"
              aria-selected={selected === entry.path}
              className={`ml-file ml-file--${kindOf(entry)}${drag?.entry.path === entry.path ? " ml-file--dragging" : ""}`}
              {...(entry.isDir ? dropTarget(entry.path) : {})}
              onPointerDown={(e) =>
                startFileDrag(e, entry.path, {
                  onDrag: (state) => setDrag(state && { entry, ...state }),
                  onDrop: (dir) => void moveTo(entry, dir),
                })
              }
              onClick={() => setSelected(entry.path)}
              onDoubleClick={() => open(entry)}
              onContextMenu={(e) => showMenu(e, entry)}
              title={entry.path}
            >
              <span className="ml-file-icon" aria-hidden="true">
                {ICONS[kindOf(entry)]}
              </span>
              <span className="ml-file-name">{entry.name}</span>
            </li>
          ))}
          {entries.length === 0 && <li className="ml-empty">{tr("（空のフォルダ）", "(empty folder)")}</li>}
        </ul>
      )}
      {drag && (
        <div className="ml-drag-label" style={{ left: drag.x + 14, top: drag.y + 12 }}>
          {ICONS[kindOf(drag.entry)]} {drag.entry.name}
          {drag.dir !== undefined && <strong> → {baseName(drag.dir) || drag.dir}</strong>}
        </div>
      )}
      {menu && <ContextMenu menu={menu} onClose={() => setMenu(undefined)} />}
    </section>
  );
}
