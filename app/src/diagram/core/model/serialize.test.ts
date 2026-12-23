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

  it("loop-canvas の図（version 1）は version 2 として読み、サンプル時間も保存・読込する", () => {
    expect(parseDiagram(JSON.stringify({ ...sampleDiagram, version: 1 }))).toEqual(sampleDiagram);
    const discrete = { ...sampleDiagram, ts: 0.1 };
    expect(parseDiagram(serializeDiagram(discrete))).toEqual(discrete);
  });

  it("キーの順を固定して書く（ノードの中のキーの順が違っても、同じ文字になる）", () => {
    const shuffled = { ...sampleDiagram, nodes: sampleDiagram.nodes.map((n) => Object.fromEntries(Object.entries(n).reverse()) as typeof n) };
    expect(serializeDiagram(shuffled)).toBe(serializeDiagram(sampleDiagram));
    expect(serializeDiagram({ ...sampleDiagram, ts: 0.5 }).split("\n").slice(0, 3)).toEqual(["{", '  "version": 2,', '  "ts": 0.5,']);
  });

  it("JSON でなければエラーにする", () => {
    expect(() => parseDiagram("not json")).toThrow("JSON ではありません");
  });

  it("形式が違えば、どこが不正かを示してエラーにする", () => {
    const broken = { ...sampleDiagram, nodes: [{ id: "x", kind: "unknown", position: { x: 0, y: 0 } }] };
    expect(() => parseDiagram(JSON.stringify(broken))).toThrow("nodes[0]");
    expect(() => parseDiagram(JSON.stringify({ version: 3, nodes: [], wires: [] }))).toThrow("ファイル全体");
    expect(() => parseDiagram(JSON.stringify({ version: 2, ts: -1, nodes: [], wires: [] }))).toThrow("ts");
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
