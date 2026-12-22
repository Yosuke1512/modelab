import { describe, expect, it } from "vitest";
import type { Rational } from "./rational";
import { simulate } from "./simulate";
import { timeResponse } from "./time";

// 1 / (s + 1)
const firstOrder: Rational = { num: [1], den: [1, 1] };
const range = (count: number, h: number, t0 = 0) => Array.from({ length: count }, (_, i) => t0 + i * h);

describe("simulate", () => {
  it("一定の入力は 1 次遅れのステップ応答 1 − e^{-t} に厳密に一致する", () => {
    const t = range(51, 0.1);
    const y = simulate(firstOrder, t, t.map(() => 1));
    t.forEach((ti, i) => expect(y[i]).toBeCloseTo(1 - Math.exp(-ti), 10));
  });

  it("直線の入力は、間隔がばらばらでもランプ応答 t − 1 + e^{-t} に厳密に一致する", () => {
    const t = [0, 0.05, 0.3, 0.31, 1, 1.7, 2.5, 4];
    const y = simulate(firstOrder, t, t);
    t.forEach((ti, i) => expect(y[i]).toBeCloseTo(ti - 1 + Math.exp(-ti), 10));
  });

  it("正弦波の入力: (sin t − cos t + e^{-t}) / 2 に近い", () => {
    const t = range(1001, 0.01);
    const y = simulate(firstOrder, t, t.map(Math.sin));
    t.forEach((ti, i) => expect(y[i]).toBeCloseTo((Math.sin(ti) - Math.cos(ti) + Math.exp(-ti)) / 2, 4));
  });

  it("2 次系のステップ応答は timeResponse と同じ", () => {
    const closedLoop: Rational = { num: [10], den: [10, 1, 1] }; // 10 / (s^2 + s + 10)
    const reference = timeResponse(closedLoop, "step", 10);
    const y = simulate(closedLoop, reference.t, reference.t.map(() => 1));
    reference.y.forEach((v, i) => expect(y[i]).toBeCloseTo(v, 8));
  });

  it("直達項: (s + 2) / (s + 1) に 1 を入れると 2 − e^{-t}", () => {
    const t = range(31, 0.1);
    const y = simulate({ num: [2, 1], den: [1, 1] }, t, t.map(() => 1));
    t.forEach((ti, i) => expect(y[i]).toBeCloseTo(2 - Math.exp(-ti), 10));
  });

  it("定数の伝達関数は入力の定数倍、積分器は入力の積分", () => {
    const t = range(11, 0.5);
    expect(simulate({ num: [3], den: [1] }, t, t.map(Math.cos))).toEqual(t.map((ti) => 3 * Math.cos(ti)));
    const y = simulate({ num: [1], den: [0, 1] }, t, t.map(() => 2));
    t.forEach((ti, i) => expect(y[i]).toBeCloseTo(2 * ti, 10));
  });

  it("最初の時刻が 0 でなくても、その時刻で静止しているとして計算する", () => {
    const t = range(21, 0.25, 1);
    const y = simulate(firstOrder, t, t.map(() => 1));
    t.forEach((ti, i) => expect(y[i]).toBeCloseTo(1 - Math.exp(-(ti - 1)), 10));
  });

  it("時刻が増えていない・プロパーでないときは例外", () => {
    expect(() => simulate(firstOrder, [0, 1, 1], [0, 0, 0])).toThrow("増える順");
    expect(() => simulate({ num: [0, 0, 1], den: [1, 1] }, [0, 1], [0, 0])).toThrow("プロパー");
  });
});
