import { describe, expect, it } from "vitest";
import { bode, logspace } from "./bode";
import * as C from "./complex";

const jw = (w: number) => C.complex(0, w);
// 1 / (s + 1)
const firstOrder = (w: number) => C.div(C.complex(1), C.add(jw(w), C.complex(1)));
const at = (data: ReturnType<typeof bode>, w: number) => {
  const i = data.w.findIndex((x) => Math.abs(Math.log10(x / w)) < 1e-9);
  return { magnitudeDb: data.magnitudeDb[i], phaseDeg: data.phaseDeg[i] };
};

describe("logspace", () => {
  it("decade ごとに決まった数の点を、両端を含めて並べる", () => {
    const ws = logspace(0.1, 10, 2);
    expect(ws).toHaveLength(5);
    expect(ws[0]).toBeCloseTo(0.1);
    expect(ws[2]).toBeCloseTo(1);
    expect(ws[4]).toBeCloseTo(10);
  });
});

describe("bode", () => {
  it("1 次遅れ系: ω = 1 で -3 dB・-45°、高い周波数で -20 dB/dec・-90° に近づく", () => {
    const data = bode(firstOrder, 0.01, 1000);
    expect(at(data, 1).magnitudeDb).toBeCloseTo(-3.0103, 3);
    expect(at(data, 1).phaseDeg).toBeCloseTo(-45, 6);
    expect(at(data, 100).magnitudeDb).toBeCloseTo(-40, 2);
    expect(at(data, 1000).phaseDeg).toBeCloseTo(-89.94, 1);
  });

  it("位相を連続につなぐ: 1/(s+1)^3 は高い周波数で -270° に近づく（+90° にはならない）", () => {
    const data = bode((w) => C.pow(firstOrder(w), C.complex(3)), 0.01, 1000);
    expect(data.phaseDeg.at(-1)!).toBeCloseTo(-270, 0);
  });

  it("積分器の数から位相の始まりを決める: 1/s² は -180°、K/(s(s+1)) は -90° から始まる", () => {
    const doubleIntegrator = bode((w) => C.div(C.complex(1), C.pow(jw(w), C.complex(2))), 0.01, 100);
    expect(doubleIntegrator.phaseDeg[0]).toBeCloseTo(-180, 6);
    const typeOne = bode((w) => C.div(C.complex(1), C.mul(jw(w), C.add(jw(w), C.complex(1)))), 0.01, 100);
    expect(typeOne.phaseDeg[0]).toBeCloseTo(-90.6, 1);
    expect(typeOne.phaseDeg.at(-1)!).toBeCloseTo(-179.4, 1);
  });

  it("求められない点は NaN にする", () => {
    // 1 / (s^2 + 1) は ω = 1 で発散する
    const data = bode((w) => C.div(C.complex(1), C.add(C.pow(jw(w), C.complex(2)), C.complex(1))), 0.1, 10);
    expect(Number.isNaN(at(data, 1).magnitudeDb)).toBe(true);
  });
});
