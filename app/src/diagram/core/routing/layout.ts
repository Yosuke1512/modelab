// 図全体の配線と、信号線ラベルの配置。

import { portOffset, portSide } from "../model/ports";
import { SIDES, type Diagram, type DiagramNode, type Point, type Side, type Wire } from "../model/types";
import { fitWaypoints, sideToward } from "./manual";
import { routeOrthogonal, type Rect, type Terminal } from "./route";

export type Size = { width: number; height: number };
export type Sizes = Readonly<Record<string, Size | undefined>>;

// 信号線とノードの間にあける距離
const CLEARANCE = 12;
// 信号線とラベルの間隔
const LABEL_GAP = 4;

const NORMAL: Record<Side, Point> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  top: { x: 0, y: -1 },
  bottom: { x: 0, y: 1 },
};

export function nodeRect(node: DiagramNode, size: Size, margin = 0): Rect {
  const hw = size.width / 2 + margin;
  const hh = size.height / 2 + margin;
  const { x, y } = node.position;
  return { left: x - hw, right: x + hw, top: y - hh, bottom: y + hh };
}

function terminal(node: DiagramNode, size: Size, side: Side, port: string): Terminal {
  const { x } = node.position;
  const y = node.position.y + portOffset(node, port);
  const n = NORMAL[side];
  const hw = size.width / 2;
  const hh = size.height / 2;
  // 引き出し点では中心から線を出す（線の端は点の下に隠れる）
  const anchor = node.kind === "branch" ? { x, y } : { x: x + n.x * hw, y: y + n.y * hh };
  // nodeRect(node, size, CLEARANCE) の縁にちょうど乗るように、同じ式で計算する
  const stub = { x: x + n.x * (size.width / 2 + CLEARANCE), y: y + n.y * (size.height / 2 + CLEARANCE) };
  return { side, anchor, stub };
}

// 手動で調整した経路を、いまのノードの位置に合わせて引く
function manualRoute(
  from: DiagramNode,
  fromSize: Size,
  fromPort: string,
  to: DiagramNode,
  toSize: Size,
  toPort: string,
  waypoints: readonly Point[],
): Point[] {
  // 引き出し点は辺が決まっていないので、最初（最後）の折れ点の方向から決める
  const sourceSide = portSide(from, fromPort) ?? sideToward(from.position, waypoints[0]);
  const targetSide = portSide(to, toPort) ?? sideToward(to.position, waypoints[waypoints.length - 1]);
  return fitWaypoints(
    { anchor: terminal(from, fromSize, sourceSide, fromPort).anchor, side: sourceSide },
    { anchor: terminal(to, toSize, targetSide, toPort).anchor, side: targetSide },
    waypoints,
  );
}

// 各信号線の経路（折れ点の列）。サイズが未計測のノードにつながる線は含まない。
// waypoints を持つ線は手動で調整した経路を、それ以外は自動配線の経路を使う
export function routeDiagram(diagram: Diagram, sizes: Sizes): Map<string, Point[]> {
  const nodesById = new Map(diagram.nodes.map((node) => [node.id, node]));
  const obstacles = diagram.nodes.flatMap((node) => {
    const size = sizes[node.id];
    return size ? [nodeRect(node, size, CLEARANCE)] : [];
  });

  const terminals = (node: DiagramNode, size: Size, port: string, exclude?: Side) => {
    const side = portSide(node, port);
    const sides = side ? [side] : SIDES.filter((s) => s !== exclude);
    return sides.map((s) => terminal(node, size, s, port));
  };

  // 引き出し点に入る線を先に引き、その線が入ってきた辺からは出る線を出さない（線が重ならないように）
  const intoBranch = (wire: Wire) => nodesById.get(wire.to.nodeId)?.kind === "branch";
  const ordered = [...diagram.wires.filter(intoBranch), ...diagram.wires.filter((wire) => !intoBranch(wire))];
  const arrivalSide = new Map<string, Side>();

  const routes = new Map<string, Point[]>();
  for (const wire of ordered) {
    const from = nodesById.get(wire.from.nodeId);
    const to = nodesById.get(wire.to.nodeId);
    const fromSize = from && sizes[from.id];
    const toSize = to && sizes[to.id];
    if (!from || !to || !fromSize || !toSize) continue;
    if (wire.waypoints?.length) {
      const points = manualRoute(from, fromSize, wire.from.port, to, toSize, wire.to.port, wire.waypoints);
      if (to.kind === "branch") arrivalSide.set(to.id, sideToward(to.position, points[points.length - 2]));
      routes.set(wire.id, points);
      continue;
    }
    const route = routeOrthogonal(
      terminals(from, fromSize, wire.from.port, arrivalSide.get(from.id)),
      terminals(to, toSize, wire.to.port),
      obstacles,
    );
    if (to.kind === "branch") arrivalSide.set(to.id, route.target.side);
    routes.set(wire.id, route.points);
  }
  return routes;
}

// 信号線ラベルの左上の位置。いちばん長い区間の中央に置き、水平なら線の上、垂直なら線の右に寄せる
export function labelPosition(points: Point[], size: Size): Point {
  let longest = 0;
  let longestLength = -1;
  for (let i = 0; i + 1 < points.length; i++) {
    const length = Math.abs(points[i + 1].x - points[i].x) + Math.abs(points[i + 1].y - points[i].y);
    if (length > longestLength) {
      longest = i;
      longestLength = length;
    }
  }
  const a = points[longest];
  const b = points[longest + 1] ?? a;
  const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  return a.y === b.y
    ? { x: mid.x - size.width / 2, y: mid.y - LABEL_GAP - size.height }
    : { x: mid.x + LABEL_GAP, y: mid.y - size.height / 2 };
}
