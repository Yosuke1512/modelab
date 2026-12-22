import type { Point } from "../../core/model/types";

export const GRID = 10;

// ノードの中心をグリッドに合わせる。中心が揃うので、横に並べた要素の間の線がまっすぐになる。
// （React Flow の snapToGrid はノードの左上を合わせるので、大きさの違うノード同士では中心が揃わない）
export const snapToGrid = (p: Point): Point => ({
  x: Math.round(p.x / GRID) * GRID,
  y: Math.round(p.y / GRID) * GRID,
});
