// ペインの間の仕切り。ドラッグでペインの幅（高さ）を変え、大きさはアプリを閉じても残す。

import { useCallback, useState, type CSSProperties, type PointerEvent } from "react";

const STORAGE_KEY = "modelab.layout";

// folder は左の列（現在のフォルダとワークスペース）の幅、workspaceHeight と console は高さ
export type PaneSizes = { folder: number; workspaceHeight: number; console: number };

const DEFAULT_SIZES: PaneSizes = { folder: 300, workspaceHeight: 320, console: 260 };
const LIMITS: Record<keyof PaneSizes, [number, number]> = { folder: [140, 600], workspaceHeight: [100, 900], console: [100, 900] };

function load(): PaneSizes {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    if (parsed && typeof parsed === "object") {
      const sizes = { ...DEFAULT_SIZES };
      for (const key of Object.keys(DEFAULT_SIZES) as (keyof PaneSizes)[]) {
        const value = (parsed as Record<string, unknown>)[key];
        if (typeof value === "number" && Number.isFinite(value)) sizes[key] = value;
      }
      return sizes;
    }
  } catch {
    // 読めなければ既定の大きさ
  }
  return { ...DEFAULT_SIZES };
}

export function usePaneSizes() {
  const [sizes, setSizes] = useState<PaneSizes>(load);
  const resize = useCallback((key: keyof PaneSizes, value: number) => {
    setSizes((prev) => {
      const [min, max] = LIMITS[key];
      const next = { ...prev, [key]: Math.round(Math.min(max, Math.max(min, value))) };
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
      } catch {
        // 保存できなくても、このセッションでは使える
      }
      return next;
    });
  }, []);
  return { sizes, resize };
}

type Props = {
  // x は左右に動く縦の仕切り、y は上下に動く横の仕切り
  axis: "x" | "y";
  // ドラッグを始めたときからの移動量（px）を受け取る
  onDrag: (delta: number) => void;
  onStart: () => void;
  label: string;
  // 重ねて置くときの位置（文書の領域のペインの境）
  style?: CSSProperties;
};

export function Splitter({ axis, onDrag, onStart, label, style }: Props) {
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    const origin = axis === "x" ? event.clientX : event.clientY;
    onStart();
    const target = event.currentTarget;
    target.setPointerCapture(event.pointerId);
    const move = (e: globalThis.PointerEvent) => onDrag((axis === "x" ? e.clientX : e.clientY) - origin);
    const up = () => {
      target.removeEventListener("pointermove", move);
      target.removeEventListener("pointerup", up);
      document.body.classList.remove("ml-resizing");
    };
    document.body.classList.add("ml-resizing");
    target.addEventListener("pointermove", move);
    target.addEventListener("pointerup", up);
  };
  return <div className={`ml-splitter ml-splitter--${axis}`} style={style} role="separator" aria-label={label} onPointerDown={onPointerDown} />;
}
