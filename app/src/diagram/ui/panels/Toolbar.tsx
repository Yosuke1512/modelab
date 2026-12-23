// 図の文書の上に 1 段で並べる操作（保存、元に戻す・やり直す、連続時間・離散時間、要素の追加、画像の書き出し）。
// 要素の追加はアイコンだけのボタン（名前はマウスを乗せると出る）、画像の書き出しはメニューにまとめる。

import { useEffect, useState, type ComponentType } from "react";
import type { NodeKind } from "../../core/model/types";
import { IconBlock, IconBranch, IconImage, IconInput, IconOutput, IconRedo, IconSave, IconSaveAs, IconSum, IconUndo } from "../icons";
import { Menu } from "./Menu";

const PALETTE: { kind: NodeKind; label: string; icon: ComponentType }[] = [
  { kind: "input", label: "入力端子", icon: IconInput },
  { kind: "output", label: "出力端子", icon: IconOutput },
  { kind: "block", label: "ブロック", icon: IconBlock },
  { kind: "sum", label: "加え合わせ点", icon: IconSum },
  { kind: "branch", label: "引き出し点", icon: IconBranch },
];

const LINKED_HINT = "中身の図のタブでは使えません";

type Props = {
  canUndo: boolean;
  canRedo: boolean;
  // 子の図（ブロックの中身の図）では、名前を付けて保存を使えない（親の図との結び付きを保つため）
  linked?: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onAdd: (kind: NodeKind) => void;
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

export function Toolbar({ canUndo, canRedo, linked = false, onUndo, onRedo, onAdd, onSave, onSaveAs, onExport, ts, onChangeTs }: Props) {
  return (
    <div className="lc-toolbar" role="toolbar" aria-label="図の操作">
      <div className="lc-toolbar-group" role="group" aria-label="ファイル">
        <button type="button" onClick={onSave} title="上書き保存 (Ctrl+S)">
          <IconSave />
          保存
        </button>
        <button type="button" onClick={onSaveAs} disabled={linked} title={linked ? LINKED_HINT : "名前を付けて保存 (Ctrl+Shift+S)"}>
          <IconSaveAs />
          別名で保存
        </button>
      </div>

      <div className="lc-toolbar-group" role="group" aria-label="編集">
        <button type="button" className="lc-icon-button" onClick={onUndo} disabled={!canUndo} aria-label="元に戻す" title="元に戻す (Ctrl+Z)">
          <IconUndo />
        </button>
        <button type="button" className="lc-icon-button" onClick={onRedo} disabled={!canRedo} aria-label="やり直す" title="やり直す (Ctrl+Shift+Z)">
          <IconRedo />
        </button>
      </div>

      <div className="lc-toolbar-group" role="group" aria-label="要素の追加">
        <span className="lc-toolbar-label">追加</span>
        {PALETTE.map(({ kind, label, icon: ItemIcon }) => (
          <button key={kind} type="button" className="lc-icon-button" onClick={() => onAdd(kind)} aria-label={`${label}を追加`} title={`${label}を追加`}>
            <ItemIcon />
          </button>
        ))}
      </div>

      {onChangeTs && <TimeDomain ts={ts} onChange={onChangeTs} />}

      <div className="lc-toolbar-group lc-toolbar-end" role="group" aria-label="画像の書き出し">
        <Menu
          label="書き出し"
          icon={IconImage}
          showLabel
          anchored
          buttonClassName="lc-toolbar-menu"
          items={[
            { label: "SVG で書き出す", icon: IconImage, onSelect: () => onExport("svg") },
            { label: "PNG で書き出す", icon: IconImage, onSelect: () => onExport("png") },
          ]}
        />
      </div>
    </div>
  );
}
