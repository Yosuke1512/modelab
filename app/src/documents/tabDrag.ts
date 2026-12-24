// タブをドラッグして動かす。Windows の Tauri では HTML のドラッグ＆ドロップが使えない（ファイルを落とす処理に取られる）ので、
// ポインターの動きで作る。自分のタブの帯の中では、ドラッグしている間に並びを変える。ほかのペインや、ペインの端の上では、
// 落とす場所を見せて、離したときに移す。

import type { PointerEvent } from "react";

// これより動かしたらドラッグ（それまではクリック）
const THRESHOLD = 5;

/** ポインターが x にあるとき、from 番目のタブの行き先。隣のタブの真ん中を越えたら入れ替える */
export function dropIndex(tabs: readonly { left: number; right: number }[], from: number, x: number): number {
  const center = (i: number) => (tabs[i].left + tabs[i].right) / 2;
  let to = from;
  while (to + 1 < tabs.length && x > center(to + 1)) to++;
  while (to > 0 && x < center(to - 1)) to--;
  return to;
}

type Handlers<T> = {
  onStart: () => void;
  // 自分のタブの帯の中で、to 番目へ
  onMove: (to: number) => void;
  // 帯の外で、ポインターの下にある落とす場所（なければ undefined）
  locate: (x: number, y: number) => T | undefined;
  onHover: (target: T | undefined) => void;
  onDrop: (target: T) => void;
};

/** タブの onPointerDown。Esc でやめる */
export function startTabDrag<T>(event: PointerEvent<HTMLElement>, { onStart, onMove, locate, onHover, onDrop }: Handlers<T>): void {
  if (event.button !== 0 || (event.target as Element).closest("button")) return;
  const tab = event.currentTarget;
  const { pointerId, clientX: startX, clientY: startY } = event;
  let dragging = false;
  let target: T | undefined;
  const move = (e: globalThis.PointerEvent) => {
    if (!dragging) {
      if (Math.hypot(e.clientX - startX, e.clientY - startY) < THRESHOLD) return;
      dragging = true;
      tab.setPointerCapture(pointerId);
      tab.classList.add("ml-tab--dragging");
      onStart();
    }
    const bar = tab.parentElement?.getBoundingClientRect();
    const inside = bar && e.clientX >= bar.left && e.clientX <= bar.right && e.clientY >= bar.top && e.clientY <= bar.bottom;
    target = inside ? undefined : locate(e.clientX, e.clientY);
    onHover(target);
    if (!inside) return;
    const tabs = [...(tab.parentElement?.children ?? [])];
    const from = tabs.indexOf(tab);
    const to = dropIndex(
      tabs.map((t) => t.getBoundingClientRect()),
      from,
      e.clientX,
    );
    if (from >= 0 && to !== from) onMove(to);
  };
  const end = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", drop);
    window.removeEventListener("pointercancel", end);
    window.removeEventListener("keydown", cancel, true);
    tab.classList.remove("ml-tab--dragging");
    onHover(undefined);
  };
  const drop = () => {
    end();
    if (target !== undefined) onDrop(target);
  };
  const cancel = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || !dragging) return;
    e.preventDefault();
    e.stopPropagation();
    end();
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", drop);
  window.addEventListener("pointercancel", end);
  window.addEventListener("keydown", cancel, true);
}
