import { describe, expect, it } from "vitest";
import { sampleDiagram } from "./sample";
import { parseDiagram, serializeDiagram } from "./serialize";

describe("serializeDiagram / parseDiagram", () => {
  it("保存した図をそのまま読み込める", () => {
    expect(parseDiagram(serializeDiagram(sampleDiagram))).toEqual(sampleDiagram);
  });

  it("文字パラメータの値も保存・読込する", () => {
    const withParameters = { ...sampleDiagram, parameters: { K: 10, T_1: 0.5 } };
    expect(parseDiagram(serializeDiagram(withParameters))).toEqual(withParameters);
  });

  it("文字パラメータの値が数値でなければエラーにする", () => {
    const broken = { ...sampleDiagram, parameters: { K: "10" } };
    expect(() => parseDiagram(JSON.stringify(broken))).toThrow("parameters");
  });

  it("JSON でなければエラーにする", () => {
    expect(() => parseDiagram("not json")).toThrow("JSON ではありません");
  });

  it("形式が違えば、どこが不正かを示してエラーにする", () => {
    const broken = { ...sampleDiagram, nodes: [{ id: "x", kind: "unknown", position: { x: 0, y: 0 } }] };
    expect(() => parseDiagram(JSON.stringify(broken))).toThrow("nodes[0]");
    expect(() => parseDiagram(JSON.stringify({ version: 2, nodes: [], wires: [] }))).toThrow("ファイル全体");
  });

  it("存在しないノードや、向きの合わないポートを参照する信号線はエラーにする", () => {
    const missing = { ...sampleDiagram, wires: [{ id: "x", from: { nodeId: "r", port: "out" }, to: { nodeId: "zz", port: "in" } }] };
    expect(() => parseDiagram(JSON.stringify(missing))).toThrow("wires[0].to");
    const reversed = { ...sampleDiagram, wires: [{ id: "x", from: { nodeId: "g", port: "in" }, to: { nodeId: "h", port: "in" } }] };
    expect(() => parseDiagram(JSON.stringify(reversed))).toThrow("wires[0].from");
  });

  it("ID が重複していればエラーにする", () => {
    const duplicated = { ...sampleDiagram, nodes: [...sampleDiagram.nodes, sampleDiagram.nodes[0]] };
    expect(() => parseDiagram(JSON.stringify(duplicated))).toThrow("重複");
  });
});
