import { describe, expect, it } from "vitest";
import { derive } from "../mason/derive";
import { updateNode } from "../model/edit";
import { sampleDiagram } from "../model/sample";
import { buildFrequencyModel } from "./model";
import { add, constant, degree, div, evaluate, laplace, mul, normalize, pow, type Rational } from "./rational";
import { expm, timeResponse } from "./time";

// 1 / (s + 1)
const firstOrder: Rational = { num: [1], den: [1, 1] };
const at = (r: { t: number[]; y: number[] }, t: number) => r.y[r.t.findIndex((x) => Math.abs(x - t) < 1e-9)];

describe("rational", () => {
  it("四則演算と累乗", () => {
    const r = div(constant(1), add(mul(laplace, laplace), constant(1))); // 1 / (s^2 + 1)
    expect(r).toEqual({ num: [1], den: [1, 0, 1] });
    expect(pow(laplace, -2)).toEqual({ num: [1], den: [0, 0, 1] });
    expect(() => pow(laplace, 0.5)).toThrow();
  });

  it("共通の s のべきを約し、分母の最高次の係数を 1 にする", () => {
    expect(normalize({ num: [0, 2, 2], den: [0, 0, 4, 2] })).toEqual({ num: [1, 1], den: [0, 2, 1] });
  });
});

describe("expm", () => {
  it("回転の行列: e^{A π/2} は 90° の回転", () => {
    const e = expm([
      [0, Math.PI / 2],
      [-Math.PI / 2, 0],
    ]);
    expect(e[0][0]).toBeCloseTo(0, 10);
    expect(e[0][1]).toBeCloseTo(1, 10);
    expect(e[1][0]).toBeCloseTo(-1, 10);
  });
});

describe("timeResponse", () => {
  it("1 次遅れ系: インパルス e^{-t}、ステップ 1 - e^{-t}、ランプ t - 1 + e^{-t}", () => {
    const impulse = timeResponse(firstOrder, "impulse", 5);
    const step = timeResponse(firstOrder, "step", 5);
    const ramp = timeResponse(firstOrder, "ramp", 5);
    for (const t of [0, 1, 2.5, 5]) {
      expect(at(impulse, t)).toBeCloseTo(Math.exp(-t), 10);
      expect(at(step, t)).toBeCloseTo(1 - Math.exp(-t), 10);
      expect(at(ramp, t)).toBeCloseTo(t - 1 + Math.exp(-t), 10);
    }
    expect(at({ t: step.t, y: step.input! }, 2.5)).toBe(1);
    expect(at({ t: ramp.t, y: ramp.input! }, 2.5)).toBe(2.5);
    expect(impulse.input).toBeUndefined();
  });

  it("2 次系のステップ応答: 行き過ぎ量は e^{-πζ/√(1-ζ²)}", () => {
    // ω_n^2 / (s^2 + 2ζω_n s + ω_n^2)、ω_n = 2、ζ = 0.2
    const wn = 2;
    const zeta = 0.2;
    const r = timeResponse({ num: [wn * wn], den: [wn * wn, 2 * zeta * wn, 1] }, "step", 20, 4001);
    const overshoot = Math.max(...r.y) - 1;
    expect(overshoot).toBeCloseTo(Math.exp((-Math.PI * zeta) / Math.sqrt(1 - zeta * zeta)), 3);
    expect(r.y.at(-1)!).toBeCloseTo(1, 2);
  });

  it("分子と分母の次数が同じなら、インパルス成分を分けて知らせる", () => {
    // (s + 2) / (s + 1) = 1 + 1/(s + 1)
    const r = timeResponse({ num: [2, 1], den: [1, 1] }, "impulse", 2);
    expect(r.impulseWeight).toBeCloseTo(1);
    expect(at(r, 1)).toBeCloseTo(Math.exp(-1), 10);
  });

  it("プロパーでない伝達関数はエラーにする", () => {
    expect(() => timeResponse({ num: [0, 0, 1], den: [1, 1] }, "impulse", 1)).toThrow("プロパー");
  });
});

describe("FrequencyModel.rational", () => {
  // G = K/(s(s+1))、H = 1、K = 10 の閉ループ: 10 / (s^2 + s + 10)
  const diagram = updateNode(updateNode(sampleDiagram, "g", "block", { expr: "K/(s(s+1))" }), "h", "block", { expr: "1" });
  const result = derive(diagram, "r", { kind: "output", nodeId: "y" }).result!;
  const { model } = buildFrequencyModel(diagram, result.numerator, result.denominator);
  const values = new Map([["K", 10]]);
  const tf = model!.rational(values);

  it("s に値を入れると、複素数で直接計算した値と一致する", () => {
    const s = { re: 0.3, im: 2 };
    const n = evaluate(tf.num, s);
    const d = evaluate(tf.den, s);
    const direct = model!.evaluate(s, values);
    const den2 = d.re * d.re + d.im * d.im;
    expect((n.re * d.re + n.im * d.im) / den2).toBeCloseTo(direct.re, 10);
    expect((n.im * d.re - n.re * d.im) / den2).toBeCloseTo(direct.im, 10);
  });

  it("原点の極と零点は約される（積分器が打ち消し合う）", () => {
    expect(tf.den[0]).not.toBe(0);
    expect(degree(tf.num)).toBeLessThan(degree(tf.den));
  });

  it("ステップ応答は 1 に落ち着き、行き過ぎ量は ζ = 1/(2√10) の 2 次系と同じ", () => {
    const r = timeResponse(tf, "step", 30, 6001);
    const zeta = 1 / (2 * Math.sqrt(10));
    expect(Math.max(...r.y) - 1).toBeCloseTo(Math.exp((-Math.PI * zeta) / Math.sqrt(1 - zeta * zeta)), 3);
    expect(r.y.at(-1)!).toBeCloseTo(1, 3);
  });
});
