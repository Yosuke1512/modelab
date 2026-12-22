import { describe, expect, it } from "vitest";
import { derive } from "../mason/derive";
import { updateNode } from "../model/edit";
import { sampleDiagram } from "../model/sample";
import { analyzeResponse } from "./characteristics";
import { buildFrequencyModel } from "./model";
import { polyRoots, transferPoles } from "./roots";

const sorted = (roots: { re: number; im: number }[]) => [...roots].sort((a, b) => a.re - b.re || a.im - b.im);

describe("polyRoots", () => {
  it("実数の根と、共役な複素数の根を求める", () => {
    const real = sorted(polyRoots([2, 3, 1])); // (s+1)(s+2)
    expect(real[0].re).toBeCloseTo(-2, 10);
    expect(real[1].re).toBeCloseTo(-1, 10);
    const complex = sorted(polyRoots([10, 1, 1])); // s^2 + s + 10
    expect(complex[0].re).toBeCloseTo(-0.5, 10);
    expect(Math.abs(complex[0].im)).toBeCloseTo(Math.sqrt(39) / 2, 10);
    expect(complex[0].im).toBeCloseTo(-complex[1].im, 10);
  });

  it("重根もおおよそ求める", () => {
    for (const r of polyRoots([1, 3, 3, 1])) expect(r.re).toBeCloseTo(-1, 3); // (s+1)^3
  });
});

describe("transferPoles", () => {
  it("分子と分母に共通の因子があれば、その極は打ち消す", () => {
    // (s+1) / ((s+1)(s+2))
    expect(transferPoles({ num: [1, 1], den: [2, 3, 1] }).map((p) => p.re)).toEqual([expect.closeTo(-2, 8)]);
  });
});

describe("analyzeResponse", () => {
  it("1 次遅れ系 1/(s+1): 立ち上がり時間 ln9、遅れ時間 ln2、整定時間 -ln0.02 / -ln0.05、行き過ぎなし", () => {
    const a = analyzeResponse({ num: [1], den: [1, 1] });
    expect(a.stable).toBe(true);
    expect(a.step!.finalValue).toBe(1);
    expect(a.step!.riseTime).toBeCloseTo(Math.log(9), 3);
    expect(a.step!.delayTime).toBeCloseTo(Math.log(2), 3);
    expect(a.step!.settlingTime2).toBeCloseTo(-Math.log(0.02), 3);
    expect(a.step!.settlingTime5).toBeCloseTo(-Math.log(0.05), 3);
    expect(a.step!.overshootPercent).toBe(0);
    expect(a.step!.peakTime).toBeUndefined();
  });

  it("2 次系: 行き過ぎ量 100 e^{-πζ/√(1-ζ²)} %、行き過ぎ時間 π/ω_d", () => {
    const wn = 2;
    const zeta = 0.2;
    const a = analyzeResponse({ num: [wn * wn], den: [wn * wn, 2 * zeta * wn, 1] });
    const wd = wn * Math.sqrt(1 - zeta * zeta);
    expect(a.step!.overshootPercent).toBeCloseTo(100 * Math.exp((-Math.PI * zeta) / Math.sqrt(1 - zeta * zeta)), 2);
    expect(a.step!.peakTime).toBeCloseTo(Math.PI / wd, 3);
    // 包絡線から見積もる目安 4/(ζω_n) = 10 の近く
    expect(a.step!.settlingTime2).toBeGreaterThan(8);
    expect(a.step!.settlingTime2).toBeLessThan(11);
  });

  it("ゲインが 1 でなければ、定常値を基準に測る", () => {
    const a = analyzeResponse({ num: [3], den: [1, 1] }); // 3/(s+1)
    expect(a.step!.finalValue).toBe(3);
    expect(a.step!.riseTime).toBeCloseTo(Math.log(9), 3);
  });

  it("不安定な系では特性値を求めない", () => {
    const a = analyzeResponse({ num: [1], den: [-1, 1] }); // 1/(s-1)
    expect(a.stable).toBe(false);
    expect(a.step).toBeUndefined();
    expect(analyzeResponse({ num: [1], den: [1, 0, 1] }).stable).toBe(false); // 1/(s^2+1)
  });

  it("ランプ入力の定常偏差: T(0) = 1 なら (d1 - n1)/d0、そうでなければ無限大", () => {
    expect(analyzeResponse({ num: [10], den: [10, 1, 1] }).rampError).toBeCloseTo(0.1, 12); // 10/(s^2+s+10)
    expect(analyzeResponse({ num: [1], den: [2, 1] }).rampError).toBe(Infinity); // 1/(s+2)
  });

  it("フィードバック系 K/(s(s+1))、K = 10: 極は -0.5 ± j√39/2 の 2 つだけ（共通因子 (s+1) の極は出ない）", () => {
    const diagram = updateNode(updateNode(sampleDiagram, "g", "block", { expr: "K/(s(s+1))" }), "h", "block", { expr: "1" });
    const result = derive(diagram, "r", { kind: "output", nodeId: "y" }).result!;
    const tf = buildFrequencyModel(diagram, result.numerator, result.denominator).model!.rational(new Map([["K", 10]]));
    const a = analyzeResponse(tf);
    expect(a.poles).toHaveLength(2);
    for (const p of a.poles) expect(p.re).toBeCloseTo(-0.5, 6);
    expect(a.step!.finalValue).toBeCloseTo(1, 12);
    expect(a.rampError).toBeCloseTo(0.1, 12);
  });
});
