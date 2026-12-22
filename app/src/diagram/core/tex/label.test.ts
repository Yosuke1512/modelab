import { describe, expect, it } from "vitest";
import { labelToTex } from "./label";

describe("labelToTex", () => {
  it("波括弧なしの添字を TeX の形にする", () => {
    expect(labelToTex("G_12")).toBe("G_{12}");
    expect(labelToTex("\\omega_n")).toBe("\\omega_{n}");
  });

  it("TeX の書き方はそのまま通す", () => {
    expect(labelToTex("G_{12}")).toBe("G_{12}");
    expect(labelToTex("R(s)")).toBe("R(s)");
  });
});
