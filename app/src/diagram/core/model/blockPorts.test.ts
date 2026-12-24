import { describe, expect, it } from "vitest";
import { syncBlockPorts, terminalsOf } from "./blockPorts";
import { portOffset, portSide, portsOf } from "./ports";
import { parseDiagram, serializeDiagram } from "./serialize";
import type { BlockNode, Diagram, DiagramNode } from "./types";

const terminal = (kind: "input" | "output", id: string, y: number): DiagramNode => ({ id, kind, label: id.toUpperCase(), position: { x: 0, y } });
const child = (...nodes: DiagramNode[]): Diagram => ({ version: 2, nodes, wires: [] });
const single = child(terminal("input", "u", 0), terminal("output", "y", 0));
// u2 は後から、u の上に置いた
const double = child(terminal("input", "u", 0), terminal("output", "y", 0), terminal("input", "u2", -40), terminal("output", "y2", 40));

const parent: Diagram = {
  version: 2,
  nodes: [
    { id: "r", kind: "input", label: "R", position: { x: 0, y: 0 } },
    { id: "g", kind: "block", symbol: "G", ref: "g.mld", flipped: false, position: { x: 100, y: 0 } },
    { id: "z", kind: "output", label: "Z", position: { x: 200, y: 0 } },
  ],
  wires: [
    { id: "w1", from: { nodeId: "r", port: "out" }, to: { nodeId: "g", port: "in" } },
    { id: "w2", from: { nodeId: "g", port: "out" }, to: { nodeId: "z", port: "in" } },
  ],
};
const ends = (d: Diagram) => d.wires.map((w) => `${w.from.port}>${w.to.port}`);
const block = (d: Diagram) => d.nodes[1] as BlockNode;

describe("中身の図の端子とブロックのポート", () => {
  it("1 入力 1 出力なら、何も変えない", () => {
    expect(syncBlockPorts(parent, "g", terminalsOf(single))).toBe(parent);
  });

  it("端子を増やすとポートが増え、線は元の端子につながったまま", () => {
    const next = syncBlockPorts(parent, "g", terminalsOf(double));
    expect(block(next).ports).toEqual({ inputs: [{ id: "u2", label: "U2" }, { id: "u", label: "U" }], outputs: [{ id: "y", label: "Y" }, { id: "y2", label: "Y2" }] });
    expect(ends(next)).toEqual(["out>in_u", "out_y>in"]);
    expect(syncBlockPorts(next, "g", terminalsOf(double))).toBe(next);
    expect(portsOf(block(next)).map((p) => `${p.direction}:${p.id}`)).toEqual(["in:in_u2", "in:in_u", "out:out_y", "out:out_y2"]);
    expect([portOffset(block(next), "in_u2"), portOffset(block(next), "in_u"), portSide(block(next), "out_y")]).toEqual([-10, 10, "right"]);
    expect(parseDiagram(serializeDiagram(next))).toEqual(next);
  });

  it("端子を減らすと、なくなったポートの線だけを消す", () => {
    const wired = syncBlockPorts(parent, "g", terminalsOf(double));
    expect(ends(syncBlockPorts(wired, "g", terminalsOf(single)))).toEqual(["out>in", "out>in"]);
    const other = child(terminal("input", "u2", 0), terminal("output", "y", 0));
    const next = syncBlockPorts(wired, "g", terminalsOf(other));
    expect(ends(next)).toEqual(["out>in"]);
    expect("ports" in block(next)).toBe(false);
  });

  it("中身の図を外すと、いちばん上のポートだけが残る", () => {
    expect(ends(syncBlockPorts(syncBlockPorts(parent, "g", terminalsOf(double)), "g"))).toEqual(["out>in"]);
  });

  it("壊れたポートのファイルは読まない", () => {
    const text = serializeDiagram(syncBlockPorts(parent, "g", terminalsOf(double)));
    expect(() => parseDiagram(text.replace('"in_u"', '"in_nothing"'))).toThrow();
    expect(() => parseDiagram(text.replace('"inputs": [', '"inputs": [1,'))).toThrow();
  });
});

it("From Workspace と To Workspace を読み書きする", () => {
  const d: Diagram = {
    version: 2,
    nodes: [
      { id: "a", kind: "fromWorkspace", variable: "r", position: { x: 0, y: 0 } },
      { id: "b", kind: "toWorkspace", variable: "y", label: "Y(s)", position: { x: 100, y: 0 } },
    ],
    wires: [{ id: "w1", from: { nodeId: "a", port: "out" }, to: { nodeId: "b", port: "in" } }],
  };
  expect(parseDiagram(serializeDiagram(d))).toEqual(d);
});
