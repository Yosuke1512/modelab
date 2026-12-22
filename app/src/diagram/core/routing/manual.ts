// 手動で調整した配線経路。
// 経路は折れ点の列（両端の点を含む）で表し、図には両端を除いた折れ点を Wire.waypoints として保存する。

import type { Point, Side } from "../model/types";
import { simplify } from "./route";

// 端点につながる区間を動かすときに、端点のそばに足す折れ点までの距離
const STUB = 16;

export const isHorizontalSide = (side: Side) => side === "left" || side === "right";

// anchor から next へ向かうとき、anchor のどの辺から出ることになるか（引き出し点のように辺が決まっていない端点用）
export function sideToward(anchor: Point, next: Point): Side {
  const dx = next.x - anchor.x;
  const dy = next.y - anchor.y;
  if (Math.abs(dx) >= Math.abs(dy)) return dx >= 0 ? "right" : "left";
  return dy >= 0 ? "bottom" : "top";
}

// 斜めの区間に折れ点を入れて直角にする。折れ点で水平と垂直が交互になるようにし、最初の区間は firstHorizontal に従う
export function orthogonalize(points: Point[], firstHorizontal: boolean): Point[] {
  const result = [points[0]];
  let lastHorizontal: boolean | undefined;
  for (const q of points.slice(1)) {
    const p = result[result.length - 1];
    if (p.x !== q.x && p.y !== q.y) {
      const horizontalFirst = lastHorizontal === undefined ? firstHorizontal : !lastHorizontal;
      result.push(horizontalFirst ? { x: q.x, y: p.y } : { x: p.x, y: q.y });
      lastHorizontal = !horizontalFirst;
    } else if (p.y === q.y && p.x !== q.x) {
      lastHorizontal = true;
    } else if (p.x === q.x && p.y !== q.y) {
      lastHorizontal = false;
    }
    result.push(q);
  }
  return result;
}

type End = { anchor: Point; side: Side };

// 保存した折れ点を、いまの端点の位置に合わせた経路にする。
// 最初と最後の折れ点を、端点から辺の向きにまっすぐ出入りするようにずらし、それでも斜めになる区間には折れ点を足す
export function fitWaypoints(source: End, target: End, waypoints: readonly Point[]): Point[] {
  const inner = waypoints.map((p) => ({ x: p.x, y: p.y }));
  if (inner.length > 0) {
    const first = inner[0];
    if (isHorizontalSide(source.side)) first.y = source.anchor.y;
    else first.x = source.anchor.x;
    const last = inner[inner.length - 1];
    if (isHorizontalSide(target.side)) last.y = target.anchor.y;
    else last.x = target.anchor.x;
  }
  return simplify(orthogonalize([source.anchor, ...inner, target.anchor], isHorizontalSide(source.side)));
}

// from から to へ向かって STUB だけ進んだ点（区間が短ければ中点まで）
function toward(from: Point, to: Point): Point {
  const d = Math.min(STUB, (Math.abs(to.x - from.x) + Math.abs(to.y - from.y)) / 2);
  return { x: from.x + Math.sign(to.x - from.x) * d, y: from.y + Math.sign(to.y - from.y) * d };
}

// 区間 index（points[index] → points[index + 1]）を、その区間に垂直な向きに offset だけ平行移動する。
// 前後の区間は伸び縮みする。端点につながる区間を動かすときは、端点のそばに折れ点を足して、
// 端点から出入りする向きを保つ。
export function dragSegment(points: readonly Point[], index: number, offset: number): Point[] {
  const a = points[index];
  const b = points[index + 1];
  const horizontal = a.y === b.y;
  const move = (p: Point): Point => (horizontal ? { x: p.x, y: p.y + offset } : { x: p.x + offset, y: p.y });

  const start = index === 0 ? [a, toward(a, b), move(toward(a, b))] : [move(a)];
  const end = index + 1 === points.length - 1 ? [move(toward(b, a)), toward(b, a), b] : [move(b)];
  return simplify([...points.slice(0, index), ...start, ...end, ...points.slice(index + 2)]);
}
