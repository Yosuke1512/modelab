import { describe, expect, it } from "vitest";
import { copyFragment, pasteFragment, pasteOffset, type Fragment } from "./clipboard";
import { sampleDiagram } from "./sample";

const ids = (items: { id: string }[]) => items.map((item) => item.id);
const view = { min: { x: -100, y: -100 }, max: { x: 600, y: 300 } };

describe("copyFragment", () => {
  it("選んだノードと、両端とも選んだノードにつながる信号線を取り出す", () => {
    const fragment = copyFragment(sampleDiagram, new Set(["g", "b", "h"]))!;
    expect(ids(fragment.nodes)).toEqual(["g", "b", "h"]);
    expect(ids(fragment.wires)).toEqual(["w3", "w5"]);
  });

  it("ノードを選んでいなければ undefined", () => {
    expect(copyFragment(sampleDiagram, new Set())).toBeUndefined();
  });
});

describe("pasteOffset", () => {
  const fragment = copyFragment(sampleDiagram, new Set(["g", "h"]))!;

  it("同じ位置にノードがあれば、斜めにずらす", () => {
    expect(pasteOffset(sampleDiagram, fragment, view, 10)).toEqual({ x: 20, y: 20 });
  });

  it("ずらした先にもノードがあれば、さらにずらす", () => {
    const pasted = pasteFragment(sampleDiagram, fragment, { x: 20, y: 20 }).diagram;
    expect(pasteOffset(pasted, fragment, view, 10)).toEqual({ x: 40, y: 40 });
  });

  it("同じ位置にノードがなければ、そのままの位置", () => {
    const empty = { ...sampleDiagram, nodes: [], wires: [] };
    expect(pasteOffset(empty, fragment, view, 10)).toEqual({ x: 0, y: 0 });
  });

  it("元の位置が表示中の範囲の外なら、範囲の中央に移す（グリッドに合わせる）", () => {
    const empty = { ...sampleDiagram, nodes: [], wires: [] };
    // g, h の範囲の中央は (220, 50)、表示中の範囲の中央は (1005, 2003)
    const far = { min: { x: 1000, y: 2000 }, max: { x: 1010, y: 2006 } };
    expect(pasteOffset(empty, fragment, far, 10)).toEqual({ x: 790, y: 1950 });
  });
});

describe("pasteFragment", () => {
  const fragment: Fragment = {
    nodes: sampleDiagram.nodes.filter((node) => ["s", "g"].includes(node.id)),
    wires: [{ ...sampleDiagram.wires[1], waypoints: [{ x: 150, y: 0 }] }],
  };
  const { diagram, nodeIds } = pasteFragment(sampleDiagram, fragment, { x: 20, y: 40 });

  it("使われていない id を付けて、ずらして加える", () => {
    expect(nodeIds).toEqual(["n1", "n2"]);
    const pasted = diagram.nodes.slice(sampleDiagram.nodes.length);
    expect(pasted.map((node) => [node.id, node.kind, node.position])).toEqual([
      ["n1", "sum", { x: 110, y: 40 }],
      ["n2", "block", { x: 240, y: 40 }],
    ]);
    expect(pasted[1]).toMatchObject({ symbol: "G", flipped: false });
  });

  it("信号線は、付け直した id のノードどうしをつなぎ、ラベルと経路も写す", () => {
    expect(diagram.wires.slice(sampleDiagram.wires.length)).toEqual([
      {
        id: "w7",
        from: { nodeId: "n1", port: "out" },
        to: { nodeId: "n2", port: "in" },
        label: "E(s)",
        waypoints: [{ x: 170, y: 40 }],
      },
    ]);
  });

  it("元の要素はそのまま", () => {
    expect(diagram.nodes.slice(0, sampleDiagram.nodes.length)).toEqual(sampleDiagram.nodes);
    expect(diagram.wires.slice(0, sampleDiagram.wires.length)).toEqual(sampleDiagram.wires);
  });
});
