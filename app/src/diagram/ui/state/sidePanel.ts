// 伝達関数と応答のパネルを出しているか。図ごとに切り替え、最後の状態を localStorage に覚えて、次に開く図の初めの状態にする。

import { useState } from "react";

const STORAGE_KEY = "modelab.diagram.analysis";

function stored(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) !== "off";
  } catch {
    return true;
  }
}

export function useSidePanel(): [open: boolean, toggle: () => void] {
  const [open, setOpen] = useState(stored);
  const toggle = () => {
    setOpen(!open);
    try {
      localStorage.setItem(STORAGE_KEY, open ? "off" : "on");
    } catch {
      // 覚えられなくても、今の図は切り替える
    }
  };
  return [open, toggle];
}
