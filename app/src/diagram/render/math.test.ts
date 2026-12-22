import { describe, expect, it } from "vitest";
import { renderTex } from "./math";

describe("renderTex", () => {
  it("TeX を px 単位の大きさを持つ SVG にする", () => {
    const math = renderTex("G_{1}", 20);
    expect(math.svg).toMatch(/^<svg /);
    expect(math.svg).toContain(`width="${math.width}"`);
    expect(math.svg).not.toContain("vertical-align");
    // 字形はパスとして埋め込む（外部フォントや <use> に頼らない）
    expect(math.svg).toContain("<path");
    expect(math.svg).not.toContain("<use");
  });

  it("文字サイズに比例した大きさになる", () => {
    const small = renderTex("R(s)", 10);
    const large = renderTex("R(s)", 20);
    expect(large.width).toBeCloseTo(small.width * 2, 1);
  });

  it("「=」を含む式も途中で切れずに 1 つの SVG になる", () => {
    const whole = renderTex("\\frac{Y}{R} = \\frac{G}{1 + G H}", 16);
    const left = renderTex("\\frac{Y}{R}", 16);
    expect(whole.svg.match(/<svg/g)).toHaveLength(1);
    expect(whole.width).toBeGreaterThan(left.width * 3);
  });

  it("同じ入力には同じ結果を返す", () => {
    expect(renderTex("K", 16)).toBe(renderTex("K", 16));
  });
});
