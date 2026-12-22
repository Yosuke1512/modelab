// 要素の切り取り・コピー・貼り付け。選んだノードと、その間をつなぐ信号線をひとまとまり（Fragment）として扱う。

import { nextId } from "./factory";
import type { Diagram, DiagramNode, Point, Wire } from "./types";

export type Fragment = { nodes: DiagramNode[]; wires: Wire[] };

// 選んだノードと、両端とも選んだノードにつながる信号線を取り出す。ノードを選んでいなければ undefined
export function copyFragment(diagram: Diagram, nodeIds: ReadonlySet<string>): Fragment | undefined {
  const nodes = diagram.nodes.filter((node) => nodeIds.has(node.id));
  if (nodes.length === 0) return undefined;
  const wires = diagram.wires.filter((wire) => nodeIds.has(wire.from.nodeId) && nodeIds.has(wire.to.nodeId));
  return { nodes, wires };
}

// 貼り付けるときのずらし幅。元の位置のノードが表示中の範囲（view）に 1 つもなければ、範囲の中央に移す。
// 同じ位置にノードがあれば、斜めにずらす（同じ図に続けて貼り付けても重ならないように）。ずらし幅は grid の倍数にする
export function pasteOffset(diagram: Diagram, fragment: Fragment, view: { min: Point; max: Point }, grid: number): Point {
  const round = (v: number) => Math.round(v / grid) * grid;
  const inView = ({ x, y }: Point) => x >= view.min.x && x <= view.max.x && y >= view.min.y && y <= view.max.y;
  let offset: Point = { x: 0, y: 0 };
  if (!fragment.nodes.some((node) => inView(node.position))) {
    const xs = fragment.nodes.map((node) => node.position.x);
    const ys = fragment.nodes.map((node) => node.position.y);
    offset = {
      x: round((view.min.x + view.max.x - Math.min(...xs) - Math.max(...xs)) / 2),
      y: round((view.min.y + view.max.y - Math.min(...ys) - Math.max(...ys)) / 2),
    };
  }
  const taken = new Set(diagram.nodes.map(({ position }) => `${position.x},${position.y}`));
  const collides = (o: Point) => fragment.nodes.some(({ position }) => taken.has(`${position.x + o.x},${position.y + o.y}`));
  while (collides(offset)) offset = { x: offset.x + 2 * grid, y: offset.y + 2 * grid };
  return offset;
}

// fragment を offset だけずらして図に加える。ノードと信号線には、図の中でまだ使われていない id を付け直す
export function pasteFragment(diagram: Diagram, fragment: Fragment, offset: Point): { diagram: Diagram; nodeIds: string[] } {
  const shift = ({ x, y }: Point): Point => ({ x: x + offset.x, y: y + offset.y });
  const usedNodeIds = diagram.nodes.map((node) => node.id);
  const ids = new Map<string, string>();
  const nodes = fragment.nodes.map((node): DiagramNode => {
    const id = nextId(usedNodeIds, "n");
    usedNodeIds.push(id);
    ids.set(node.id, id);
    return { ...node, id, position: shift(node.position) };
  });
  const usedWireIds = diagram.wires.map((wire) => wire.id);
  const wires = fragment.wires.flatMap((wire): Wire[] => {
    const from = ids.get(wire.from.nodeId);
    const to = ids.get(wire.to.nodeId);
    if (!from || !to) return [];
    const id = nextId(usedWireIds, "w");
    usedWireIds.push(id);
    return [
      {
        ...wire,
        id,
        from: { ...wire.from, nodeId: from },
        to: { ...wire.to, nodeId: to },
        ...(wire.waypoints && { waypoints: wire.waypoints.map(shift) }),
      },
    ];
  });
  return {
    diagram: { ...diagram, nodes: [...diagram.nodes, ...nodes], wires: [...diagram.wires, ...wires] },
    nodeIds: nodes.map((node) => node.id),
  };
}
