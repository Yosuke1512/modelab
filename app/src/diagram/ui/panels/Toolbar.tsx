// 図の文書の上の操作。ふだんは「ファイル」「要素」のタブ、「実行」、伝達関数と応答のパネルの切り替えの 4 つだけを 1 段に並べる。
// タブを押すと、その中身をすぐ下の段に出し、もう一度押すと閉じる。

import { useEffect, useId, useState, type ComponentType } from "react";
import type { NodeKind } from "../../core/model/types";
import { IconBlock, IconBranch, IconFromWorkspace, IconImage, IconInput, IconOutput, IconRedo, IconRun, IconSidePanel, IconToWorkspace, IconSave, IconSaveAs, IconSum, IconUndo } from "../icons";
import { Menu } from "./Menu";
import type { ToolbarTab } from "../state/toolbarTab";
import { tr, useLang } from "../../../i18n";

// name はボタンに書く短い名前、add は説明
const palette = (): { kind: NodeKind; name: string; add: string; icon: ComponentType }[] => [
  { kind: "input", name: tr("入力端子", "Input"), add: tr("入力端子を追加", "Add input terminal"), icon: IconInput },
  { kind: "output", name: tr("出力端子", "Output"), add: tr("出力端子を追加", "Add output terminal"), icon: IconOutput },
  { kind: "block", name: tr("ブロック", "Block"), add: tr("ブロックを追加", "Add block"), icon: IconBlock },
  { kind: "sum", name: tr("加え合わせ点", "Sum"), add: tr("加え合わせ点を追加", "Add summing point"), icon: IconSum },
  { kind: "branch", name: tr("引き出し点", "Branch"), add: tr("引き出し点を追加", "Add branch point"), icon: IconBranch },
  { kind: "fromWorkspace", name: "From Workspace", add: tr("From Workspace を追加（変数を信号にする）", "Add From Workspace (a variable as a signal)"), icon: IconFromWorkspace },
  { kind: "toWorkspace", name: "To Workspace", add: tr("To Workspace を追加（信号を変数に入れる）", "Add To Workspace (a signal into a variable)"), icon: IconToWorkspace },
];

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
  // シミュレーションを実行する（できないときは undefined）。simulating は実行中か。simulated は、最後に書き出した変数の名前（途中で止めたら空）とかかった秒数
  onSimulate?: () => void;
  simulating?: boolean;
  simulated?: { names: string[]; seconds: number };
  onExport: (format: "svg" | "png") => void;
  // 下の段に中身を出しているタブ（閉じていれば undefined）と、タブを押したときの動き
  tab?: ToolbarTab;
  onSelectTab: (tab: ToolbarTab) => void;
  // 伝達関数と応答のパネルを出しているかと、その切り替え
  panelOpen: boolean;
  onTogglePanel: () => void;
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
      aria-label={tr("サンプル時間 Ts [s]", "Sample time Ts [s]")}
      title={tr("サンプル時間 Ts [s]", "Sample time Ts [s]")}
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
    <div className="lc-toolbar-group" role="group" aria-label={tr("時間", "Time")}>
      <select
        value={ts === undefined ? "s" : "z"}
        aria-label={tr("連続時間か離散時間か", "Continuous or discrete time")}
        title={tr("ブロックの式の変数（連続時間は s、離散時間は z）", "The variable of block expressions (s for continuous time, z for discrete time)")}
        onChange={(e) => onChange(e.target.value === "s" ? undefined : DEFAULT_TS)}
      >
        <option value="s">{tr("連続時間 (s)", "Continuous (s)")}</option>
        <option value="z">{tr("離散時間 (z)", "Discrete (z)")}</option>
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

export function Toolbar({ canUndo, canRedo, linked = false, onUndo, onRedo, onAdd, onSave, onSaveAs, onSimulate, simulating, simulated, onExport, tab, onSelectTab, panelOpen, onTogglePanel, ts, onChangeTs }: Props) {
  useLang();
  const panelId = useId();
  const linkedHint = tr("中身の図のタブでは使えません", "Not available in the tab of an inner diagram");
  const tabButton = (name: ToolbarTab, label: string) => (
    <button type="button" role="tab" className="lc-toolbar-tab" aria-selected={tab === name} aria-controls={tab === name ? panelId : undefined} onClick={() => onSelectTab(name)}>
      {label}
    </button>
  );
  const toggleLabel = panelOpen ? tr("伝達関数と応答のパネルを隠す", "Hide the transfer function and response panel") : tr("伝達関数と応答のパネルを出す", "Show the transfer function and response panel");
  return (
    <div className="lc-toolbar">
      <div className="lc-toolbar-main">
        <div className="lc-toolbar-tabs" role="tablist" aria-label={tr("図の操作", "Diagram")}>
          {tabButton("file", tr("ファイル", "File"))}
          {tabButton("elements", tr("要素", "Elements"))}
        </div>
        {onSimulate && (
          <button
            type="button"
            className="lc-run-button"
            onClick={onSimulate}
            disabled={simulating}
            aria-busy={simulating}
            title={tr("シミュレーションを実行する（From Workspace の信号を入れたときの応答を計算し、To Workspace の変数に入れる）", "Run the simulation (compute the response to the From Workspace signals and put it into the To Workspace variables)")}
          >
            {simulating ? <span className="lc-spinner" aria-hidden /> : <IconRun />}
            {tr("実行", "Run")}
          </button>
        )}
        {simulated && (
          <span className={simulated.names.length > 0 ? "lc-simulated" : "lc-simulated lc-simulated--stopped"} role="status" title={simulated.names.join(", ")}>
            {simulated.names.length > 0
              ? tr(
                  `✓ 完了（${simulated.seconds.toFixed(1)} 秒）→ ${simulated.names.join("、")}`,
                  `✓ Done (${simulated.seconds.toFixed(1)} s) → ${simulated.names.join(", ")}`,
                )
              : tr("停止しました（変数は変えていません）", "Stopped (no variables changed)")}
          </span>
        )}
        <button type="button" className="lc-panel-toggle" aria-pressed={panelOpen} aria-label={toggleLabel} title={toggleLabel} onClick={onTogglePanel}>
          <IconSidePanel />
        </button>
      </div>

      {tab === "file" && (
        <div id={panelId} className="lc-toolbar-row" role="tabpanel" aria-label={tr("ファイル", "File")}>
          <div className="lc-toolbar-group" role="group" aria-label={tr("保存", "Save")}>
            <button type="button" onClick={onSave} title={tr("上書き保存 (Ctrl+S)", "Save (Ctrl+S)")}>
              <IconSave />
              {tr("保存", "Save")}
            </button>
            <button type="button" onClick={onSaveAs} disabled={linked} title={linked ? linkedHint : tr("名前を付けて保存 (Ctrl+Shift+S)", "Save as (Ctrl+Shift+S)")}>
              <IconSaveAs />
              {tr("別名で保存", "Save as")}
            </button>
          </div>
          <div className="lc-toolbar-group" role="group" aria-label={tr("編集", "Edit")}>
            <button type="button" onClick={onUndo} disabled={!canUndo} title={tr("元に戻す (Ctrl+Z)", "Undo (Ctrl+Z)")}>
              <IconUndo />
              {tr("元に戻す", "Undo")}
            </button>
            <button type="button" onClick={onRedo} disabled={!canRedo} title={tr("やり直す (Ctrl+Shift+Z)", "Redo (Ctrl+Shift+Z)")}>
              <IconRedo />
              {tr("やり直す", "Redo")}
            </button>
          </div>
          {onChangeTs && <TimeDomain ts={ts} onChange={onChangeTs} />}
          <div className="lc-toolbar-group" role="group" aria-label={tr("画像の書き出し", "Export image")}>
            <Menu
              label={tr("画像の書き出し", "Export image")}
              icon={IconImage}
              showLabel
              anchored
              buttonClassName="lc-toolbar-menu"
              items={[
                { label: tr("SVG で書き出す", "Export as SVG"), icon: IconImage, onSelect: () => onExport("svg") },
                { label: tr("PNG で書き出す", "Export as PNG"), icon: IconImage, onSelect: () => onExport("png") },
              ]}
            />
          </div>
        </div>
      )}
      {tab === "elements" && (
        <div id={panelId} className="lc-toolbar-row" role="tabpanel" aria-label={tr("要素", "Elements")}>
          {palette().map(({ kind, name, add, icon: ItemIcon }) => (
            <button key={kind} type="button" onClick={() => onAdd(kind)} aria-label={add} title={add}>
              <ItemIcon />
              {name}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
