import { describe, expect, it } from "vitest";
import { addNode } from "./edit";
import { createNode, nextId } from "./factory";
import type { Diagram } from "./types";

const empty: Diagram = { version: 2, nodes: [], wires: [] };
const origin = { x: 0, y: 0 };

describe("nextId", () => {
  it("使われていない最小の番号を付ける", () => {
    expect(nextId([], "n")).toBe("n1");
    expect(nextId(["n1", "n3"], "n")).toBe("n2");
  });
});

describe("createNode", () => {
  it("ノードごとに重ならない ID を付ける", () => {
    const first = createNode(empty, "sum", origin);
    const second = createNode(addNode(empty, first), "branch", origin);
    expect([first.id, second.id]).toEqual(["n1", "n2"]);
  });

  it("ブロックの記号は G_1, G_2, ... と順に付ける", () => {
    const first = createNode(empty, "block", origin);
    const second = createNode(addNode(empty, first), "block", origin);
    expect([first, second].map((node) => node.kind === "block" && node.symbol)).toEqual(["G_1", "G_2"]);
  });

  it("加え合わせ点は、左から＋・下から−の 2 入力で作る", () => {
    expect(createNode(empty, "sum", origin)).toMatchObject({
      inputs: [
        { side: "left", sign: "+" },
        { side: "bottom", sign: "-" },
      ],
      outputSide: "right",
    });
  });
});
