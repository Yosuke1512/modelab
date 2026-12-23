// 文書の領域。ブロック線図・スクリプト・行列エディタをタブで切り替える。
// 選んでいないタブも、中身（エディタの内容や表示範囲）を保つため、隠すだけで残す。

import type { ReactNode } from "react";

// 図の source は開いたファイル（新しい図ならなし）、path は今の保存先（.json から開いた図は、保存するまでなし）
export type Doc =
  | { id: string; kind: "diagram"; title: string; source?: string; path?: string }
  | { id: string; kind: "script"; path: string; title: string }
  | { id: string; kind: "matrix"; name: string; title: string };

type Props = {
  docs: Doc[];
  activeId: string;
  dirty: ReadonlySet<string>;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  render: (doc: Doc, active: boolean) => ReactNode;
};

const KIND_LABEL: Record<Doc["kind"], string> = { diagram: "図", script: "M", matrix: "変数" };

export function DocumentArea({ docs, activeId, dirty, onSelect, onClose, render }: Props) {
  return (
    <div className="ml-docs">
      <div className="ml-tabs" role="tablist" aria-label="開いている文書">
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
            title={doc.kind === "script" ? doc.path : doc.kind === "diagram" ? (doc.path ?? `${doc.title}（まだ保存していない図）`) : doc.title}
          >
            <span className={`ml-tab-kind ml-tab-kind--${doc.kind}`}>{KIND_LABEL[doc.kind]}</span>
            <span className="ml-tab-title">{doc.title}</span>
            {dirty.has(doc.id) && <span className="ml-tab-dirty" aria-label="未保存の変更があります" />}
            <button
              type="button"
              className="ml-tab-close"
              aria-label={`${doc.title} を閉じる`}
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
          <div className="ml-doc-message">現在のフォルダからスクリプト（.m）や図（.mld）を開くか、右クリックで新しく作ってください。</div>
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
