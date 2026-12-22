// 現在のフォルダ。ファイルとフォルダを並べ、フォルダはダブルクリックで移動、スクリプトはエディタで開く。
// 右クリックで新規作成・名前の変更・ごみ箱へ。コマンドを実行したときとウィンドウに戻ったときに読み直す。

import { useCallback, useEffect, useState, type MouseEvent } from "react";
import { createDir, createFile, dirName, joinPath, listDir, renamePath, trashPath, type DirEntry } from "../backend";
import { ContextMenu, type MenuItem, type MenuState } from "../common/ContextMenu";

type Props = {
  cwd: string;
  // 変わるたびに読み直す（コマンドを実行するたびに増える）
  refreshToken: number;
  onChangeDir: (path: string) => void;
  onOpenFile: (path: string) => void;
};

function kindOf(entry: DirEntry): string {
  if (entry.isDir) return "folder";
  const ext = entry.name.split(".").pop()?.toLowerCase() ?? "";
  if (ext === "m") return "script";
  if (ext === "mat") return "data";
  if (ext === "csv" || ext === "txt") return "text";
  if (ext === "mld") return "diagram";
  return "file";
}

const ICONS: Record<string, string> = { folder: "📁", script: "📄", data: "🗃", text: "🗒", diagram: "🔷", file: "・" };

export function FolderPanel({ cwd, refreshToken, onChangeDir, onOpenFile }: Props) {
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

  const open = (entry: DirEntry) => {
    if (entry.isDir) onChangeDir(entry.path);
    else if (kindOf(entry) === "script" || kindOf(entry) === "text") onOpenFile(entry.path);
  };

  const showMenu = (event: MouseEvent, entry?: DirEntry) => {
    event.preventDefault();
    event.stopPropagation();
    const common: MenuItem[] = [
      { label: "新しいスクリプト", onSelect: () => void newFile() },
      { label: "新しいフォルダ", onSelect: () => void newFolder() },
      { label: "読み直す", onSelect: reload },
    ];
    const items: MenuItem[] = entry
      ? [
          { label: entry.isDir ? "開く（このフォルダへ移動）" : "開く", onSelect: () => open(entry), disabled: !entry.isDir && !["script", "text"].includes(kindOf(entry)) },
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
