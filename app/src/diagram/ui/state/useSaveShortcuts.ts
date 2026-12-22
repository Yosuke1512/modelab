import { useEffect, useRef } from "react";
import { isEditableTarget } from "./useUndoRedoShortcuts";

// Ctrl/Cmd+S で上書き保存、Ctrl/Cmd+Shift+S で名前を付けて保存（ブラウザの「ページを保存」の代わりに）。
// 入力欄で編集中なら、フォーカスを外して入力を確定させ、図に反映されてから保存する。
// enabled が false の間は何もしない（タブで隠れている図）
export function useSaveShortcuts(save: () => void, saveAs: () => void, enabled = true) {
  const latest = useRef({ save, saveAs });
  useEffect(() => {
    latest.current = { save, saveAs };
  });

  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.key.toLowerCase() !== "s") return;
      event.preventDefault();
      if (event.repeat) return;
      const run = () => (event.shiftKey ? latest.current.saveAs() : latest.current.save());
      if (isEditableTarget(event.target)) {
        (event.target as HTMLElement).blur();
        setTimeout(run);
      } else {
        run();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [enabled]);
}
