// 文書の領域。ブロック線図・スクリプト・行列エディタをタブで切り替える。
// 選んでいないタブも、中身（エディタの内容や表示範囲）を保つため、隠すだけで残す。

import type { ReactNode } from "react";
import { tr, useLang } from "../i18n";

// 図の source は開いたファイル（新しい図ならなし）、path は今の保存先（.json から開いた図は、保存するまでなし）
export type Doc =
  // recovered: 異常終了から復旧した中身（あれば、ファイルの中身の代わりに出す）
  | { id: string; kind: "diagram"; title: string; source?: string; path?: string; recovered?: string }
  | { id: string; kind: "script"; path: string; title: string; recovered?: string }
  | { id: string; kind: "matrix"; name: string; title: string };

type Props = {
  docs: Doc[];
  activeId: string;
  dirty: ReadonlySet<string>;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  render: (doc: Doc, active: boolean) => ReactNode;
  // 授業のサンプルを開く（文書がないときの案内に出す）
  onOpenSamples: () => void;
};

// タブの左の種類の印（図はファイルの拡張子 .mld、スクリプトは .m）
const kindLabel = (kind: Doc["kind"]): string => ({ diagram: tr("図", "MLD"), script: "M", matrix: tr("変数", "Var") })[kind];

export function DocumentArea({ docs, activeId, dirty, onSelect, onClose, render, onOpenSamples }: Props) {
  useLang();
  return (
    <div className="ml-docs">
      <div className="ml-tabs" role="tablist" aria-label={tr("開いている文書", "Open documents")}>
        {docs.map((doc) => (
          <div
            key={doc.id}
            role="tab"
            aria-selected={doc.id === activeId}
            className={doc.id === activeId ? "ml-tab ml-tab--active" : "ml-tab"}
            onMouseDown={(e) => {
              // 中ボタンで閉じる
              if (e.button === 1) {
                e.preventDefault();
                onClose(doc.id);
              }
            }}
            onClick={() => onSelect(doc.id)}
            title={doc.kind === "script" ? doc.path : doc.kind === "diagram" ? (doc.path ?? tr(`${doc.title}（まだ保存していない図）`, `${doc.title} (not saved yet)`)) : doc.title}
          >
            <span className={`ml-tab-kind ml-tab-kind--${doc.kind}`}>{kindLabel(doc.kind)}</span>
            <span className="ml-tab-title">{doc.title}</span>
            {dirty.has(doc.id) && <span className="ml-tab-dirty" aria-label={tr("未保存の変更があります", "Unsaved changes")} />}
            <button
              type="button"
              className="ml-tab-close"
              aria-label={tr(`${doc.title} を閉じる`, `Close ${doc.title}`)}
              onClick={(e) => {
                e.stopPropagation();
                onClose(doc.id);
              }}
            >
              ×
            </button>
          </div>
        ))}
      </div>
      <div className="ml-doc-panes">
        {docs.length === 0 && (
          <div className="ml-doc-message">
            <p>
              {tr(
                "現在のフォルダからスクリプト（.m）や図（.mld）を開くか、右クリックで新しく作ってください。",
                "Open a script (.m) or a diagram (.mld) from the current folder, or right-click there to create one.",
              )}
            </p>
            <button type="button" className="ml-samples-button" onClick={onOpenSamples}>
              {tr("授業のサンプルを開く", "Open the lesson samples")}
            </button>
          </div>
        )}
        {docs.map((doc) => (
          <div key={doc.id} className="ml-doc-pane" hidden={doc.id !== activeId && doc.kind !== "diagram"} data-active={doc.id === activeId}>
            {render(doc, doc.id === activeId)}
          </div>
        ))}
      </div>
    </div>
  );
}
