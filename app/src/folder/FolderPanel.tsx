// 現在のフォルダ。ファイルとフォルダを並べ、フォルダはダブルクリックで移動、スクリプトはエディタで開く。
// MAT ファイルはダブルクリックで読み込む。右クリックで新規作成・名前の変更・ごみ箱へ、CSV を変数に読み込む。
// コマンドを実行したときとウィンドウに戻ったときに読み直す。

import { useCallback, useEffect, useState, type MouseEvent } from "react";
import { createDir, createFile, dirName, joinPath, listDir, renamePath, samePath, trashPath, type DirEntry } from "../backend";
import { ContextMenu, type MenuItem, type MenuState } from "../common/ContextMenu";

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

export function FolderPanel({ cwd, refreshToken, onChangeDir, onOpenFile, onCreateDiagram, onRun }: Props) {
  const [entries, setEntries] = useState<DirEntry[]>([]);
  const [error, setError] = useState<string>();
  const [selected, setSelected] = useState<string>();
  const [menu, setMenu] = useState<MenuState>();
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

  const report = (e: unknown) => window.alert(String(e));

  const newFile = async () => {
    const name = window.prompt("新しいスクリプトの名前", "untitled.m");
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
    const name = window.prompt("新しい図の名前", "untitled.mld");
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
    const name = window.prompt("新しいフォルダの名前", "新しいフォルダ");
    if (!name) return;
    try {
      await createDir(joinPath(cwd, name));
      reload();
    } catch (e) {
      report(e);
    }
  };

  const rename = async (entry: DirEntry) => {
    const name = window.prompt("新しい名前", entry.name);
    if (!name || name === entry.name) return;
    try {
      await renamePath(entry.path, joinPath(cwd, name));
      reload();
    } catch (e) {
      report(e);
    }
  };

  const remove = async (entry: DirEntry) => {
    if (!window.confirm(`「${entry.name}」をごみ箱に入れますか？`)) return;
    try {
      await trashPath(entry.path);
      reload();
    } catch (e) {
      report(e);
    }
  };

  const load = (entry: DirEntry) => onRun(`load(${fileArgument(entry, cwd)})`);
  const readTable = (entry: DirEntry) => onRun(`${variableNameOf(entry.name)} = readmatrix(${fileArgument(entry, cwd)})`);

  const open = (entry: DirEntry) => {
    if (entry.isDir) onChangeDir(entry.path);
    else if (kindOf(entry) === "data") load(entry);
    else if (["script", "text", "diagram"].includes(kindOf(entry))) onOpenFile(entry.path);
  };

  const showMenu = (event: MouseEvent, entry?: DirEntry) => {
    event.preventDefault();
    event.stopPropagation();
    const common: MenuItem[] = [
      { label: "新しいスクリプト", onSelect: () => void newFile() },
      { label: "新しい図", onSelect: () => void newDiagram() },
      { label: "新しいフォルダ", onSelect: () => void newFolder() },
      { label: "読み直す", onSelect: reload },
    ];
    const kind = entry && kindOf(entry);
    const items: MenuItem[] = entry
      ? [
          kind === "data"
            ? { label: "読み込む（load）", onSelect: () => load(entry) }
            : { label: entry.isDir ? "開く（このフォルダへ移動）" : "開く", onSelect: () => open(entry), disabled: !entry.isDir && !["script", "text", "diagram"].includes(kind ?? "") },
          ...(kind === "text" ? [{ label: "変数に読み込む（readmatrix）", onSelect: () => readTable(entry) }] : []),
          { label: "名前の変更", onSelect: () => void rename(entry) },
          { label: "ごみ箱に入れる", onSelect: () => void remove(entry), danger: true },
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
        <span>現在のフォルダ</span>
        <button type="button" className="ml-header-button" onClick={() => onChangeDir(parent)} disabled={parent === cwd} title="上のフォルダへ">
          ↑
        </button>
        <button type="button" className="ml-header-button" onClick={reload} title="読み直す">
          ↻
        </button>
      </div>
      <div className="ml-folder-path" title={cwd}>
        {cwd}
      </div>
      {error ? (
        <p className="ml-empty">{error}</p>
      ) : (
        <ul className="ml-files" role="listbox" aria-label="ファイルとフォルダ">
          {entries.map((entry) => (
            <li
              key={entry.path}
              role="option"
              aria-selected={selected === entry.path}
              className={`ml-file ml-file--${kindOf(entry)}`}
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
          {entries.length === 0 && <li className="ml-empty">（空のフォルダ）</li>}
        </ul>
      )}
      {menu && <ContextMenu menu={menu} onClose={() => setMenu(undefined)} />}
    </section>
  );
}
