import { describe, expect, it } from "vitest";
import { sampleDiagram } from "../core/model/sample";
import { routeDiagram, type Sizes } from "../core/routing/layout";
import tankControl from "../../../../samples/tank_control.mld?raw";
import { parseDiagram } from "../core/model/serialize";
import { diagramToSvg } from "./svg";

const sizes: Sizes = {
  r: { width: 40, height: 24 },
  s: { width: 28, height: 28 },
  g: { width: 56, height: 40 },
  b: { width: 12, height: 12 },
  y: { width: 40, height: 24 },
  h: { width: 56, height: 40 },
};

describe("diagramToSvg", () => {
  const image = diagramToSvg(sampleDiagram, sizes, routeDiagram(sampleDiagram, sizes));
  const count = (pattern: RegExp) => image.svg.match(pattern)?.length ?? 0;

  it("ブロック・加え合わせ点・引き出し点・信号線を描く", () => {
    expect(count(/<rect /g)).toBe(2);
    expect(count(/<circle /g)).toBe(2);
    expect(count(/<path d="M[^"]*" fill="none"/g)).toBe(6);
  });

  it("引き出し点に入る線以外に矢印を付ける", () => {
    expect(count(/marker-end=/g)).toBe(5);
    expect(image.svg).toContain('<marker id="lc-arrow"');
  });

  it("加え合わせ点の符号を描く", () => {
    expect(image.svg).toContain(">+</text>");
    expect(image.svg).toContain(">−</text>");
  });

  it("図全体が入る大きさにする", () => {
    // 左端の R(s) から右端の Y(s) まで（x: -20〜460）と余白
    expect(image.width).toBeGreaterThanOrEqual(480);
    expect(image.svg).toMatch(new RegExp(`^<svg [^>]*width="${image.width}"`));
  });

  it("背景を指定すると、全面に矩形を敷く", () => {
    const withBackground = diagramToSvg(sampleDiagram, sizes, new Map(), { background: "#ffffff" });
    expect(withBackground.svg).toContain('fill="#ffffff"/>');
  });
});

it("多入出力のブロックと From / To Workspace を書き出す", () => {
  const d = parseDiagram(tankControl);
  const nodeSizes = Object.fromEntries(
    d.nodes.map((n) => [n.id, { block: n.id === "p" ? { width: 86, height: 60 } : { width: 56, height: 40 }, sum: { width: 28, height: 28 }, branch: { width: 8, height: 8 } }[n.kind as string] ?? { width: 56, height: 30 }]),
  );
  const routes = routeDiagram(d, nodeSizes);
  // P の 2 つの入力への線は、辺の中央から上下に 10 ずつずれた所に着く
  expect(["w5", "w6"].map((id) => routes.get(id)?.at(-1))).toEqual([
    { x: 337, y: 50 },
    { x: 337, y: 70 },
  ]);
  const { svg } = diagramToSvg(d, nodeSizes, routes, { background: "#ffffff" });
  // ラベルがあればラベルだけ、なければ変数の名前を書く
  expect(svg).not.toContain('font-family="monospace"');
  const plain = { ...d, nodes: d.nodes.map((n) => ("variable" in n ? { ...n, label: undefined } : n)) };
  expect(diagramToSvg(plain, nodeSizes, routes).svg.match(/font-family="monospace"/g)).toHaveLength(4);
  expect(svg).not.toContain('font-family="serif"');
});
