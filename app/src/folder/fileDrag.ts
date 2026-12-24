// 現在のフォルダのファイルとフォルダを、ドラッグでほかのフォルダに移す。落とす先は、data-drop-dir にフォルダのパスを持つ要素。
// Windows の Tauri では HTML のドラッグ＆ドロップが使えないので、ポインターの動きで作る（documents/tabDrag.ts と同じ）。

import type { PointerEvent } from "react";
import { dirName, samePath } from "../backend";

// これより動かしたらドラッグ（それまではクリック）
const THRESHOLD = 5;

/** パスの、上のフォルダからの並び（C:\Users\a → C:\、Users、a） */
export function breadcrumbs(path: string): { label: string; path: string }[] {
  const root = /^(?:[A-Za-z]:[\\/]?|[\\/]{2}[^\\/]+[\\/][^\\/]+[\\/]?|[\\/])/.exec(path)?.[0] ?? "";
  const crumbs = root ? [{ label: root, path: root }] : [];
  for (const match of path.slice(root.length).matchAll(/[^\\/]+/g)) {
    crumbs.push({ label: match[0], path: path.slice(0, root.length + match.index + match[0].length) });
  }
  return crumbs;
}

/** source をフォルダ dir に落とせるか（今あるフォルダと、自分自身とその中には落とせない） */
export function canDrop(source: string, dir: string): boolean {
  const normal = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  return !samePath(dirName(source), dir) && !`${normal(dir)}/`.startsWith(`${normal(source)}/`);
}

type Handlers = {
  // ドラッグしている間の、ポインターの位置と落とす先（終わったら undefined）
  onDrag: (state: { x: number; y: number; dir?: string } | undefined) => void;
  onDrop: (dir: string) => void;
};

/** 一覧の行の onPointerDown。Esc でやめる */
export function startFileDrag(event: PointerEvent<HTMLElement>, source: string, { onDrag, onDrop }: Handlers): void {
  if (event.button !== 0 || event.pointerType === "touch") return;
  const row = event.currentTarget;
  const { pointerId, clientX: startX, clientY: startY } = event;
  let dragging = false;
  let target: string | undefined;
  const move = (e: globalThis.PointerEvent) => {
    if (!dragging) {
      if (Math.hypot(e.clientX - startX, e.clientY - startY) < THRESHOLD) return;
      dragging = true;
      row.setPointerCapture(pointerId);
    }
    const dir = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-drop-dir]")?.dataset.dropDir;
    target = dir !== undefined && canDrop(source, dir) ? dir : undefined;
    onDrag({ x: e.clientX, y: e.clientY, dir: target });
  };
  const end = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", drop);
    window.removeEventListener("pointercancel", end);
    window.removeEventListener("keydown", cancel, true);
    if (dragging) onDrag(undefined);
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
