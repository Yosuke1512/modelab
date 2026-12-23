// 画面上端のヘッダに並べる操作（ファイル、編集、要素の追加、画像の書き出し）。
// スマホの画面（compact）では 1 行に収まるよう、元に戻す・やり直す以外は「追加」と「その他」のメニューにまとめる。

import { useEffect, useState, type ComponentType } from "react";
import type { NodeKind } from "../../core/model/types";
import {
  IconBlock,
  IconBranch,
  IconFolder,
  IconImage,
  IconInput,
  IconMore,
  IconOutput,
  IconPlus,
  IconRedo,
  IconSave,
  IconSaveAs,
  IconSum,
  IconUndo,
  LogoMark,
} from "../icons";
import { Menu, type MenuItem } from "./Menu";

const PALETTE: { kind: NodeKind; label: string; icon: ComponentType }[] = [
  { kind: "input", label: "入力", icon: IconInput },
  { kind: "output", label: "出力", icon: IconOutput },
  { kind: "block", label: "ブロック", icon: IconBlock },
  { kind: "sum", label: "加え合わせ点", icon: IconSum },
  { kind: "branch", label: "引き出し点", icon: IconBranch },
];

const LINKED_HINT = "中身の図のタブでは使えません（タブを閉じ、作業フォルダの一覧で開き直すと使えます）";

type Props = {
  canUndo: boolean;
  canRedo: boolean;
  // 「上書き保存」の保存先のファイル名
  fileName: string;
  // 保存していない変更があるか
  dirty: boolean;
  // 子の図（ブロックの中身の図）では、名前を付けて保存を使えない（親の図との結び付きを保つため）
  linked?: boolean;
  // スマホの画面
  compact?: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onAdd: (kind: NodeKind) => void;
  // 開くダイアログで開く（作業フォルダを開いているときは、一覧から開くので出さない）
  onOpen?: () => void;
  onSave: () => void;
  onSaveAs: () => void;
  onExport: (format: "svg" | "png") => void;
  // 図のサンプル時間（なければ連続時間の図）と、その変更
  ts?: number;
  onChangeTs?: (ts: number | undefined) => void;
};

// 離散時間にしたときの、初めのサンプル時間
const DEFAULT_TS = 0.1;

// サンプル時間の入力欄。Enter か、欄から離れたときに確定する（正の数でなければ元に戻す）
function SampleTimeInput({ value, onCommit }: { value: number; onCommit: (ts: number) => void }) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const ts = Number(text);
    if (text.trim() !== "" && Number.isFinite(ts) && ts > 0) {
      if (ts !== value) onCommit(ts);
    } else {
      setText(String(value));
    }
  };
  return (
    <input
      className="lc-ts-input"
      aria-label="サンプル時間 Ts [s]"
      title="サンプル時間 Ts [s]"
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setText(String(value));
      }}
    />
  );
}

// 連続時間（s）か離散時間（z）か
function TimeDomain({ ts, onChange }: { ts?: number; onChange: (ts: number | undefined) => void }) {
  return (
    <div className="lc-toolbar-group" role="group" aria-label="時間">
      <select
        value={ts === undefined ? "s" : "z"}
        aria-label="連続時間か離散時間か"
        title="ブロックの式の変数（連続時間は s、離散時間は z）"
        onChange={(e) => onChange(e.target.value === "s" ? undefined : DEFAULT_TS)}
      >
        <option value="s">連続時間 (s)</option>
        <option value="z">離散時間 (z)</option>
      </select>
      {ts !== undefined && (
        <label className="lc-ts">
          Ts
          <SampleTimeInput value={ts} onCommit={onChange} />
        </label>
      )}
    </div>
  );
}

export function Toolbar({
  canUndo,
  canRedo,
  fileName,
  dirty,
  linked = false,
  compact = false,
  onUndo,
  onRedo,
  onAdd,
  onOpen,
  onSave,
  onSaveAs,
  onExport,
  ts,
  onChangeTs,
}: Props) {
  const fileItems: MenuItem[] = [
    ...(onOpen ? [{ label: "開く", icon: IconFolder, onSelect: onOpen }] : []),
    { label: "上書き保存", icon: IconSave, onSelect: onSave, title: `${fileName} に上書き保存 (Ctrl+S)` },
    {
      label: "名前を付けて保存",
      icon: IconSaveAs,
      onSelect: onSaveAs,
      disabled: linked,
      title: linked ? LINKED_HINT : "名前を付けて保存 (Ctrl+Shift+S)",
    },
  ];
  const addItems: MenuItem[] = PALETTE.map(({ kind, label, icon }) => ({ label, icon, onSelect: () => onAdd(kind), title: `${label}を追加` }));

  const title = (
    <div className="lc-toolbar-title">
      <LogoMark />
      <span className="lc-file-name" title="「上書き保存」の保存先">
        <span className="lc-file-name-text">{fileName}</span>
        {dirty && <span className="lc-file-dirty" role="img" aria-label="未保存の変更あり" title="保存していない変更があります" />}
      </span>
    </div>
  );
  const history = (
    <>
      <button
        type="button"
        className="lc-icon-button"
        onClick={onUndo}
        disabled={!canUndo}
        aria-label="元に戻す"
        title="元に戻す (Ctrl+Z)"
      >
        <IconUndo />
      </button>
      <button
        type="button"
        className="lc-icon-button"
        onClick={onRedo}
        disabled={!canRedo}
        aria-label="やり直す"
        title="やり直す (Ctrl+Shift+Z)"
      >
        <IconRedo />
      </button>
    </>
  );

  if (compact) {
    return (
      <div className="lc-toolbar lc-toolbar--compact">
        {title}
        <div className="lc-toolbar-actions">
          {history}
          <Menu label="追加" icon={IconPlus} items={addItems} showLabel />
          <Menu
            label="ファイルと書き出し"
            icon={IconMore}
            items={[
              ...fileItems,
              { label: "SVG で書き出す", icon: IconImage, onSelect: () => onExport("svg") },
              { label: "PNG で書き出す", icon: IconImage, onSelect: () => onExport("png") },
            ]}
          />
        </div>
      </div>
    );
  }

  return (
    <div className="lc-toolbar">
      {title}

      <div className="lc-toolbar-group" role="group" aria-label="ファイル">
        {fileItems.map(({ label, icon: ItemIcon, onSelect, disabled, title: hint }) => (
          <button key={label} type="button" onClick={onSelect} disabled={disabled} title={hint}>
            <ItemIcon />
            {label}
          </button>
        ))}
      </div>

      <div className="lc-toolbar-group" role="group" aria-label="編集">
        {history}
      </div>

      {onChangeTs && <TimeDomain ts={ts} onChange={onChangeTs} />}

      <div className="lc-toolbar-group" role="group" aria-label="要素の追加">
        <span className="lc-toolbar-label">追加</span>
        {addItems.map(({ label, icon: ItemIcon, onSelect, title: hint }) => (
          <button key={label} type="button" onClick={onSelect} title={hint}>
            <ItemIcon />
            {label}
          </button>
        ))}
      </div>

      <div className="lc-toolbar-group" role="group" aria-label="画像の書き出し">
        <span className="lc-toolbar-label">書き出し</span>
        <button type="button" onClick={() => onExport("svg")} title="SVG で書き出す">
          <IconImage />
          SVG
        </button>
        <button type="button" onClick={() => onExport("png")} title="PNG で書き出す">
          <IconImage />
          PNG
        </button>
      </div>
    </div>
  );
}
