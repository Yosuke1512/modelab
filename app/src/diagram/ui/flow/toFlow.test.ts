import { describe, expect, it } from "vitest";
import { sampleDiagram } from "../../core/model/sample";
import type { Diagram } from "../../core/model/types";
import { portRefOf, toFlowEdges, toFlowNodes } from "./toFlow";

describe("toFlowNodes", () => {
  it("ノードの種類を、接頭辞付きの React Flow のノードタイプに対応づける", () => {
    const nodes = toFlowNodes(sampleDiagram);
    expect(nodes.map((n) => [n.id, n.type])).toEqual([
      ["r", "lc-input"],
      ["s", "lc-sum"],
      ["g", "lc-block"],
      ["b", "lc-branch"],
      ["y", "lc-output"],
      ["h", "lc-block"],
    ]);
  });
});

describe("toFlowEdges", () => {
  const routes = new Map([["w2", [{ x: 104, y: 0 }, { x: 192, y: 0 }]]]);
  const edges = toFlowEdges(sampleDiagram, routes);
  const edge = (id: string) => edges.find((e) => e.id === id);

  it("ポート名をハンドル ID に使う。引き出し点の出力だけは辺付きのハンドルを使う", () => {
    expect(edge("w6")).toMatchObject({ sourceHandle: "out", targetHandle: "in1" });
    expect(edge("w3")?.targetHandle).toBe("in");
    expect(edge("w4")?.sourceHandle).toBe("out:right");
  });

  it("経路・ラベル・矢印の有無をエッジのデータに入れる", () => {
    expect(edge("w2")?.data).toEqual({ points: routes.get("w2"), label: "E(s)", arrow: true });
    expect(edge("w3")?.data?.arrow).toBe(false);
  });

  it("存在しないノードを参照する信号線があればエラーにする", () => {
    const broken: Diagram = {
      ...sampleDiagram,
      wires: [{ id: "x", from: { nodeId: "r", port: "out" }, to: { nodeId: "missing", port: "in" } }],
    };
    expect(() => toFlowEdges(broken, new Map())).toThrow("missing");
  });
});

describe("portRefOf", () => {
  it("ハンドル ID からポート名を取り出す", () => {
    expect(portRefOf("b", "out:bottom")).toEqual({ nodeId: "b", port: "out" });
    expect(portRefOf("s", "in1")).toEqual({ nodeId: "s", port: "in1" });
    expect(portRefOf("s", null)).toEqual({ nodeId: "s", port: "" });
  });
});
