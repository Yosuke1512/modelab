import { describe, expect, it } from "vitest";
import {
  addSumInput,
  canConnect,
  connect,
  moveNodes,
  removeElements,
  removeSumInput,
  setParameter,
  updateNode,
  updateSumInput,
  updateWire,
} from "./edit";
import { sampleDiagram } from "./sample";
import type { Diagram, SumNode } from "./types";

const nodeById = (diagram: Diagram, id: string) => diagram.nodes.find((n) => n.id === id);
const port = (nodeId: string, port: string) => ({ nodeId, port });

describe("moveNodes", () => {
  it("指定したノードだけを移動する", () => {
    const moved = moveNodes(sampleDiagram, new Map([["g", { x: 230, y: 10 }]]));
    expect(nodeById(moved, "g")?.position).toEqual({ x: 230, y: 10 });
    expect(nodeById(moved, "h")).toBe(nodeById(sampleDiagram, "h"));
  });

  it("位置が変わらなければ同じ図を返す", () => {
    expect(moveNodes(sampleDiagram, new Map([["g", { x: 220, y: 0 }]]))).toBe(sampleDiagram);
    expect(moveNodes(sampleDiagram, new Map())).toBe(sampleDiagram);
  });
});

describe("removeElements", () => {
  it("ノードを消すと、つながっている信号線も消える", () => {
    const removed = removeElements(sampleDiagram, ["b"], []);
    expect(removed.nodes.map((n) => n.id)).not.toContain("b");
    expect(removed.wires.map((w) => w.id)).toEqual(["w1", "w2", "w6"]);
  });

  it("信号線だけを消せる", () => {
    const removed = removeElements(sampleDiagram, [], ["w2"]);
    expect(removed.nodes).toEqual(sampleDiagram.nodes);
    expect(removed.wires.map((w) => w.id)).toEqual(["w1", "w3", "w4", "w5", "w6"]);
  });

  it("該当がなければ同じ図を返す", () => {
    expect(removeElements(sampleDiagram, ["missing"], ["missing"])).toBe(sampleDiagram);
  });
});

describe("updateNode / updateWire", () => {
  it("指定した種類のノードの値を書き換える", () => {
    const updated = updateNode(sampleDiagram, "g", "block", { symbol: "G_1", flipped: true });
    expect(nodeById(updated, "g")).toMatchObject({ symbol: "G_1", flipped: true });
  });

  it("種類が違う・値が同じなら同じ図を返す", () => {
    expect(updateNode(sampleDiagram, "g", "input", { label: "X" })).toBe(sampleDiagram);
    expect(updateNode(sampleDiagram, "g", "block", { symbol: "G" })).toBe(sampleDiagram);
  });

  it("信号線のラベルを書き換え・消去できる", () => {
    const updated = updateWire(sampleDiagram, "w2", { label: undefined });
    expect(updated.wires.find((w) => w.id === "w2")?.label).toBeUndefined();
    expect(updateWire(sampleDiagram, "w2", { label: "E(s)" })).toBe(sampleDiagram);
  });
});

describe("canConnect / connect", () => {
  const withoutW2 = removeElements(sampleDiagram, [], ["w2"]);

  it("空いている出力から空いている入力へつなげる", () => {
    expect(canConnect(withoutW2, port("s", "out"), port("g", "in"))).toBe(true);
    const connected = connect(withoutW2, port("s", "out"), port("g", "in"));
    expect(connected.wires.at(-1)).toEqual({ id: "w2", from: port("s", "out"), to: port("g", "in") });
  });

  it("入力から出力へは向きが逆なのでつなげない", () => {
    expect(canConnect(withoutW2, port("g", "in"), port("s", "out"))).toBe(false);
  });

  it("すでに信号線がつながっている入力にはつなげない", () => {
    expect(canConnect(withoutW2, port("r", "out"), port("s", "in1"))).toBe(false);
  });

  it("引き出し点以外の出力から 2 本目は出せない", () => {
    expect(canConnect(withoutW2, port("r", "out"), port("g", "in"))).toBe(false);
  });

  it("引き出し点の出力からは何本でも出せる", () => {
    expect(canConnect(withoutW2, port("b", "out"), port("g", "in"))).toBe(true);
  });

  it("同じノードの中ではつなげない", () => {
    expect(canConnect(sampleDiagram, port("g", "out"), port("g", "in"))).toBe(false);
  });

  it("つなげないときは同じ図を返す", () => {
    expect(connect(sampleDiagram, port("g", "in"), port("s", "out"))).toBe(sampleDiagram);
  });
});

describe("setParameter", () => {
  it("文字パラメータの値を設定する", () => {
    const set = setParameter(sampleDiagram, "K", 10);
    expect(set.parameters).toEqual({ K: 10 });
    expect(setParameter(set, "T", 2).parameters).toEqual({ K: 10, T: 2 });
  });

  it("いまの値と同じなら同じ図を返す（未設定は 1 とみなす）", () => {
    expect(setParameter(sampleDiagram, "K", 1)).toBe(sampleDiagram);
    const set = setParameter(sampleDiagram, "K", 10);
    expect(setParameter(set, "K", 10)).toBe(set);
  });
});

describe("加え合わせ点の入力の編集", () => {
  const sumOf = (diagram: Diagram) => nodeById(diagram, "s") as SumNode;

  it("入力を追加・変更できる", () => {
    const added = addSumInput(sampleDiagram, "s", { side: "top", sign: "+" });
    expect(sumOf(added).inputs).toHaveLength(3);
    const flipped = updateSumInput(added, "s", 2, { sign: "-" });
    expect(sumOf(flipped).inputs[2]).toEqual({ side: "top", sign: "-" });
  });

  it("入力を消すと、その入力の信号線を消し、後ろの入力のポート名を詰める", () => {
    const removed = removeSumInput(sampleDiagram, "s", 0);
    expect(sumOf(removed).inputs).toEqual([{ side: "bottom", sign: "-" }]);
    expect(removed.wires.find((w) => w.id === "w1")).toBeUndefined();
    expect(removed.wires.find((w) => w.id === "w6")?.to).toEqual(port("s", "in0"));
  });

  it("存在しない入力を指定したら同じ図を返す", () => {
    expect(removeSumInput(sampleDiagram, "s", 5)).toBe(sampleDiagram);
    expect(updateSumInput(sampleDiagram, "s", 5, { sign: "-" })).toBe(sampleDiagram);
  });
});
