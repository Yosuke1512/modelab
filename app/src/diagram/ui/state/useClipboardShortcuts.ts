import { useEffect, useRef } from "react";
import type { Fragment } from "../../core/model/clipboard";
import { isEditableTarget } from "./useUndoRedoShortcuts";

// 切り取り・コピーした要素。タブの図どうしでも貼り付けられるように、図ごとではなく 1 つだけ持つ
// （ブラウザのクリップボードは使わないので、ほかのタブやアプリには貼り付けられない）
let clipboard: Fragment | undefined;

type Handlers = {
  // 選んでいる要素（ノードを選んでいなければ undefined）
  copy: () => Fragment | undefined;
  // 切り取った要素を図から消す
  remove: (fragment: Fragment) => void;
  paste: (fragment: Fragment) => void;
};

// Ctrl/Cmd+X で切り取り、Ctrl/Cmd+C でコピー、Ctrl/Cmd+V で貼り付け。
// テキスト入力中と、パネルの文字を選んでいるときは、ブラウザ標準の動作に任せる。
// enabled が false の間は何もしない（タブで隠れている図）
export function useClipboardShortcuts(handlers: Handlers, enabled = true) {
  const latest = useRef(handlers);
  useEffect(() => {
    latest.current = handlers;
  });

  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || isEditableTarget(event.target)) return;
      const key = event.key.toLowerCase();
      if (key === "x" || key === "c") {
        // ノードを押しても文字の選択は外れないが、フォーカスはノードに移るので、そのときはノードをコピーする
        const onNode = event.target instanceof Element && event.target.closest(".react-flow__node, .react-flow__nodesselection");
        if (!onNode && !(window.getSelection()?.isCollapsed ?? true)) return;
        const fragment = latest.current.copy();
        if (!fragment) return;
        event.preventDefault();
        clipboard = fragment;
        if (key === "x") latest.current.remove(fragment);
      } else if (key === "v" && clipboard) {
        event.preventDefault();
        latest.current.paste(clipboard);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [enabled]);
}
