// 図のツールバーで開いているタブ。図ごとに切り替え、最後の状態を localStorage に覚えて、次に開く図の初めの状態にする。

import { useState } from "react";

export type ToolbarTab = "file" | "elements";

const STORAGE_KEY = "modelab.diagram.toolbar";

// 初めは、要素をすぐ置けるように「要素」を開いておく
function stored(): ToolbarTab | undefined {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    if (value === "closed") return undefined;
    return value === "file" ? "file" : "elements";
  } catch {
    return "elements";
  }
}

/** 開いているタブ（閉じていれば undefined）と、タブを押したときの動き（開いているタブなら閉じる） */
export function useToolbarTab(): [tab: ToolbarTab | undefined, select: (tab: ToolbarTab) => void] {
  const [tab, setTab] = useState(stored);
  const select = (pressed: ToolbarTab) => {
    const next = pressed === tab ? undefined : pressed;
    setTab(next);
    try {
      localStorage.setItem(STORAGE_KEY, next ?? "closed");
    } catch {
      // 覚えられなくても、今の図は切り替える
    }
  };
  return [tab, select];
}
