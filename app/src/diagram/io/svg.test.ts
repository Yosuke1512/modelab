import { describe, expect, it } from "vitest";
import { sampleDiagram } from "../core/model/sample";
import { routeDiagram, type Sizes } from "../core/routing/layout";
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
