// 文書の領域。ブロック線図・スクリプト・行列エディタ・グラフをタブで切り替える。領域は左右・上下のペインに分けられ、
// タブはドラッグで並べ替えたり、ほかのペインに移したりできる。
// 選んでいないタブも、中身（エディタの内容や表示範囲）を保つため、隠すだけで残す。ペインを分けたり移したりしても
// 中身の要素が作り直されないように、中身はすべて領域の直下に置き、位置だけをペインに合わせる。

import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { tr, useLang } from "../i18n";
import { focusDocument } from "../layout/paneFocus";
import { dropSide, paneOf, panesOf, place, type Layout, type Pane, type Rect, type Side } from "../layout/panes";
import { Splitter } from "../layout/Splitter";
import { startTabDrag } from "./tabDrag";

// ファイルを移した知らせ（図のエディタが、保存先を合わせる）
export type MovedFile = { path: string };
// 図の source は開いたファイル（新しい図ならなし）、path は今の保存先（.json から開いた図は、保存するまでなし）
export type Doc =
  // recovered: 異常終了から復旧した中身（あれば、ファイルの中身の代わりに出す）
  | { id: string; kind: "diagram"; title: string; source?: string; path?: string; recovered?: string; moved?: MovedFile }
  | { id: string; kind: "script"; path: string; title: string; recovered?: string }
  | { id: string; kind: "matrix"; name: string; title: string }
  // plot などの図
  | { id: string; kind: "figure"; figure: number; title: string }
  // 授業のチュートリアル
  | { id: string; kind: "tutorial"; title: string };

type Props = {
  docs: Doc[];
  layout: Layout;
  dirty: ReadonlySet<string>;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  onFocusPane: (pane: number) => void;
  // タブを、ペインの index 番目へ移す
  onMove: (id: string, pane: number, index: number) => void;
  // ペインを分ける。tab があれば、新しいペインに移す
  onSplit: (pane: number, side: Side, tab?: string) => void;
  onClosePane: (pane: number) => void;
  onRatio: (split: number, ratio: number) => void;
  // visible は見えているか、active はその中で、使っているペインのものか（ショートカットを受ける）
  render: (doc: Doc, state: { active: boolean; visible: boolean }) => ReactNode;
  // 授業のサンプルを開く（文書がないときの案内に出す）
  onOpenSamples: () => void;
  onOpenTutorial: () => void;
};

// タブの帯の高さ（styles.css の --ml-tabs-height と同じ）
const TABS_HEIGHT = 33;

// タブの左の種類の印（図はファイルの拡張子 .mld、スクリプトは .m）
const kindLabel = (kind: Doc["kind"]): string => ({ diagram: tr("図", "MLD"), script: "M", matrix: tr("変数", "Var"), figure: tr("グラフ", "Fig"), tutorial: tr("説明", "Doc") })[kind];

const percent = (v: number) => `${v * 100}%`;
const rectStyle = ({ x, y, w, h }: Rect): CSSProperties => ({ left: percent(x), top: percent(y), width: percent(w), height: percent(h) });
// タブの帯の下
const bodyStyle = ({ x, y, w, h }: Rect): CSSProperties => ({
  left: percent(x),
  top: `calc(${percent(y)} + var(--ml-tabs-height))`,
  width: percent(w),
  height: `calc(${percent(h)} - var(--ml-tabs-height))`,
});

// タブを落とす場所。index があればタブの帯の中
type DropTarget = { pane: number; side: Side | "center"; index?: number };

// 落とすとタブが入る範囲
function dropRect({ x, y, w, h }: Rect, side: Side | "center"): Rect {
  if (side === "center") return { x, y, w, h };
  if (side === "left" || side === "right") return { x: side === "left" ? x : x + w / 2, y, w: w / 2, h };
  return { x, y: side === "up" ? y : y + h / 2, w, h: h / 2 };
}

const SplitIcon = ({ axis }: { axis: "x" | "y" }) => (
  <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" aria-hidden="true">
    <rect x="1.5" y="1.5" width="11" height="11" rx="1.5" />
    <path d={axis === "x" ? "M7 1.5v11" : "M1.5 7h11"} />
  </svg>
);

export function DocumentArea({ docs, layout, dirty, onSelect, onClose, onFocusPane, onMove, onSplit, onClosePane, onRatio, render, onOpenSamples, onOpenTutorial }: Props) {
  useLang();
  const area = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<DropTarget>();
  const ratioStart = useRef(0);
  const { panes, splits } = place(layout.root);
  const byId = new Map(docs.map((d) => [d.id, d]));
  const rectOf = new Map(panes.map(({ pane, rect }) => [pane.id, rect]));
  // 要素の順は、タブを動かしても変えない（要素を動かすと、スクロールの位置などが消える）
  const contents = [...docs].sort((a, b) => (a.id < b.id ? -1 : 1));

  // 帯に入りきらないとき、前に出したタブが見えるようにする
  const shown = panesOf(layout.root)
    .map((p) => p.active)
    .join("\n");
  useEffect(() => {
    for (const tab of area.current?.querySelectorAll(".ml-tab--active") ?? []) tab.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [shown]);

  const locate = (tab: string, clientX: number, clientY: number): DropTarget | undefined => {
    const box = area.current?.getBoundingClientRect();
    if (!box) return undefined;
    const x = (clientX - box.left) / box.width;
    const y = (clientY - box.top) / box.height;
    const over = panes.find(({ rect: r }) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h);
    if (!over) return undefined;
    const { pane, rect } = over;
    const own = pane.tabs.includes(tab);
    const top = box.top + rect.y * box.height;
    if (clientY < top + TABS_HEIGHT) {
      if (own) return undefined;
      const tabs = [...(area.current?.querySelectorAll(`[data-tabs="${pane.id}"] [role=tab]`) ?? [])].map((t) => t.getBoundingClientRect());
      return { pane: pane.id, side: "center", index: tabs.filter((t) => clientX > (t.left + t.right) / 2).length };
    }
    const side = dropSide((x - rect.x) / rect.w, (clientY - top - TABS_HEIGHT) / (rect.h * box.height - TABS_HEIGHT));
    // 自分のペインの真ん中や、1 つしかないタブでは、何も変わらない
    if (own && (side === "center" || pane.tabs.length === 1)) return undefined;
    return { pane: pane.id, side };
  };

  const drop = (tab: string, { pane, side, index }: DropTarget) => {
    if (side === "center") onMove(tab, pane, index ?? panes.find((p) => p.pane.id === pane)?.pane.tabs.length ?? 0);
    else onSplit(pane, side, tab);
  };

  const renderTab = (doc: Doc, pane: Pane) => (
    <div
      key={doc.id}
      role="tab"
      aria-selected={doc.id === pane.active}
      className={doc.id === pane.active ? "ml-tab ml-tab--active" : "ml-tab"}
      onMouseDown={(e) => {
        // 中ボタンで閉じる
        if (e.button === 1) {
          e.preventDefault();
          onClose(doc.id);
        }
      }}
      onPointerDown={(e) =>
        startTabDrag<DropTarget>(e, {
          onStart: () => onSelect(doc.id),
          onMove: (to) => onMove(doc.id, pane.id, to),
          locate: (x, y) => locate(doc.id, x, y),
          onHover: setHover,
          onDrop: (target) => drop(doc.id, target),
        })
      }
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
  );

  const hoverRect = hover && rectOf.get(hover.pane);
  // ペインを 2 つに分けるボタン。タブが 2 つ以上あれば、今のタブを新しいペインに移す
  const splitButton = (pane: Pane, side: "right" | "down") => {
    const label = side === "right" ? tr("左右に分ける", "Split left and right") : tr("上下に分ける", "Split top and bottom");
    const keys = side === "right" ? "Ctrl+Shift+L" : "Ctrl+Shift+J";
    return (
      <button type="button" aria-label={label} title={`${label} (${keys})`} onClick={() => onSplit(pane.id, side, pane.tabs.length > 1 ? pane.active : undefined)}>
        <SplitIcon axis={side === "right" ? "x" : "y"} />
      </button>
    );
  };

  return (
    <div className="ml-docs" ref={area}>
      {panes.map(({ pane, rect }) => (
        <div key={pane.id} className="ml-pane-bar" style={{ ...rectStyle(rect), height: undefined }} data-focused={pane.id === layout.focus}>
          <div
            className="ml-tabs"
            role="tablist"
            data-tabs={pane.id}
            aria-label={tr("開いている文書", "Open documents")}
            onWheel={(e) => {
              if (e.deltaX === 0) e.currentTarget.scrollLeft += e.deltaY;
            }}
          >
            {pane.tabs.flatMap((id) => byId.get(id) ?? []).map((doc) => renderTab(doc, pane))}
          </div>
          {(docs.length > 0 || panes.length > 1) && (
            <div className="ml-pane-buttons">
              {splitButton(pane, "right")}
              {splitButton(pane, "down")}
              {pane.tabs.length === 0 && (
                <button type="button" aria-label={tr("このペインを閉じる", "Close this pane")} title={tr("このペインを閉じる", "Close this pane")} onClick={() => onClosePane(pane.id)}>
                  ×
                </button>
              )}
            </div>
          )}
        </div>
      ))}
      {panes
        .filter(({ pane }) => pane.tabs.length === 0)
        .map(({ pane, rect }) => (
          <div key={pane.id} className="ml-doc-pane" style={bodyStyle(rect)} data-active="true" data-pane={pane.id} tabIndex={-1} onFocus={() => onFocusPane(pane.id)} onPointerDown={() => onFocusPane(pane.id)}>
            <div className="ml-doc-message">
              <p>
                {panes.length > 1
                  ? tr("ここに開くファイルを現在のフォルダから選ぶか、ほかのペインのタブをここへドラッグしてください。", "Open a file from the current folder, or drag a tab here from another pane.")
                  : tr(
                      "現在のフォルダからスクリプト（.m）や図（.mld）を開くか、右クリックで新しく作ってください。",
                      "Open a script (.m) or a diagram (.mld) from the current folder, or right-click there to create one.",
                    )}
              </p>
              {panes.length === 1 && (
                <div className="ml-start-buttons">
                  <button type="button" className="ml-samples-button" onClick={onOpenTutorial}>
                    {tr("チュートリアルを読む", "Read the tutorial (in Japanese)")}
                  </button>
                  <button type="button" className="ml-samples-button" onClick={onOpenSamples}>
                    {tr("授業のサンプルを開く", "Open the lesson samples")}
                  </button>
                </div>
              )}
            </div>
          </div>
        ))}
      {contents.map((doc) => {
        const pane = paneOf(layout, doc.id);
        const rect = pane && rectOf.get(pane.id);
        if (!pane || !rect) return null;
        const visible = pane.active === doc.id;
        return (
          <div
            key={doc.id}
            className="ml-doc-pane"
            style={bodyStyle(rect)}
            hidden={!visible && doc.kind !== "diagram" && doc.kind !== "figure"}
            data-kind={doc.kind}
            data-active={visible}
            data-pane={visible ? pane.id : undefined}
            tabIndex={-1}
            onFocus={() => onFocusPane(pane.id)}
            onPointerDownCapture={(e) => {
              // 押したペインを使う。図のように、押してもキー入力の先が移らないものがあるので、ここで移す
              onFocusPane(pane.id);
              if (!e.currentTarget.contains(document.activeElement)) focusDocument(e.currentTarget);
            }}
          >
            {render(doc, { visible, active: visible && pane.id === layout.focus })}
          </div>
        );
      })}
      {splits.map(({ split, rect }) => (
        <Splitter
          key={split.id}
          axis={split.axis}
          label={tr("ペインの境", "Pane border")}
          style={
            split.axis === "x"
              ? { left: percent(rect.x + rect.w * split.ratio), top: percent(rect.y), height: percent(rect.h) }
              : { left: percent(rect.x), top: percent(rect.y + rect.h * split.ratio), width: percent(rect.w) }
          }
          onStart={() => (ratioStart.current = split.ratio)}
          onDrag={(delta) => {
            const box = area.current?.getBoundingClientRect();
            if (box) onRatio(split.id, ratioStart.current + delta / (split.axis === "x" ? box.width * rect.w : box.height * rect.h));
          }}
        />
      ))}
      {hover && hoverRect && <div className="ml-drop" style={rectStyle(dropRect(hoverRect, hover.side))} />}
    </div>
  );
}
