import { describe, expect, it } from "vitest";
import * as C from "./complex";
import { nyquist, nyquistExtent } from "./nyquist";

const jw = (w: number) => C.complex(0, w);

describe("nyquist", () => {
  it("1 次遅れ系 1/(s+1) は、中心 0.5・半径 0.5 の半円（ω = 1 で 0.5 - 0.5j）", () => {
    const data = nyquist((w) => C.div(C.complex(1), C.add(jw(w), C.complex(1))), 0.01, 100);
    const i = data.w.findIndex((w) => Math.abs(w - 1) < 1e-9);
    expect(data.re[i]).toBeCloseTo(0.5, 10);
    expect(data.im[i]).toBeCloseTo(-0.5, 10);
    for (let k = 0; k < data.w.length; k += 40) {
      expect(Math.hypot(data.re[k] - 0.5, data.im[k])).toBeCloseTo(0.5, 10);
    }
  });

  it("極の上の点は NaN にする", () => {
    // 1 / (s^2 + 1) は ω = 1 で発散する
    const data = nyquist((w) => C.div(C.complex(1), C.add(C.mul(jw(w), jw(w)), C.complex(1))), 0.1, 10);
    const i = data.w.findIndex((w) => Math.abs(w - 1) < 1e-9);
    expect(Number.isNaN(data.re[i])).toBe(true);
  });
});

describe("nyquistExtent", () => {
  it("-1 と原点、ω < 0 の部分を含む", () => {
    const data = nyquist((w) => C.div(C.complex(1), C.add(jw(w), C.complex(1))), 0.01, 100);
    const e = nyquistExtent(data);
    expect(e.xMin).toBeLessThan(-1);
    expect(e.xMax).toBeGreaterThan(1);
    expect(e.yMax).toBeGreaterThan(0.5);
    expect(e.yMin).toBeLessThan(-0.5);
  });

  it("積分器で遠くへ伸びる部分は、表示範囲に含めない", () => {
    // 1 / (s(s+1)): ω → 0 で虚部が -∞ に伸びる
    const data = nyquist((w) => C.div(C.complex(1), C.mul(jw(w), C.add(jw(w), C.complex(1)))), 0.001, 100);
    const e = nyquistExtent(data);
    expect(e.yMin).toBeGreaterThan(-20);
    expect(e.yMin).toBeLessThan(-1);
  });

  it("共振のピークのような有限の盛り上がりは、全体を含める", () => {
    // 10 / (s^2 + s + 10): ω ≈ 3.1 で大きさが約 3.2 になる
    const data = nyquist(
      (w) => C.div(C.complex(10), C.add(C.add(C.mul(jw(w), jw(w)), jw(w)), C.complex(10))),
      0.01,
      1000,
    );
    const e = nyquistExtent(data);
    const peak = Math.max(...data.im.map(Math.abs));
    expect(e.yMax).toBeGreaterThan(peak);
    expect(e.yMin).toBeLessThan(-peak);
  });
});
