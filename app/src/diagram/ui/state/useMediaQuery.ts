// 画面の幅や操作の手段（マウスか指か）に応じて、画面の作りと操作を切り替える。

import { useSyncExternalStore } from "react";

export function useMediaQuery(query: string): boolean {
  return useSyncExternalStore(
    (onChange) => {
      const list = window.matchMedia(query);
      list.addEventListener("change", onChange);
      return () => list.removeEventListener("change", onChange);
    },
    () => window.matchMedia(query).matches,
  );
}

// スマホの画面（幅が狭いか、横向きで高さが低い）。ヘッダを 1 行に詰め、パネルをキャンバスの下に出す
export const useCompactLayout = () => useMediaQuery("(max-width: 720px), (max-height: 500px)");

// 主に指で操作する端末。1 本指のドラッグで画面を動かし、範囲選択は切り替えて使う
export const useTouch = () => useMediaQuery("(pointer: coarse)");
