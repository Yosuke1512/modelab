import { createContext } from "react";
import type { Point } from "../../core/model/types";

// 信号線の経路を手動で調整するための操作。信号線（WireEdge）から使う
export type WireEditing = {
  // ドラッグ中の連続した変更を、1 回の編集として履歴に積む
  begin: () => void;
  end: () => void;
  setWaypoints: (wireId: string, waypoints: Point[]) => void;
};

export const WireEditingContext = createContext<WireEditing | null>(null);
