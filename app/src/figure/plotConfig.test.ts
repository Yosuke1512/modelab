import { describe, expect, it } from "vitest";
import type { Figure } from "../backend";
import { COLOR_ORDER, colorOf, plotConfig, strictlyIncreasing } from "./plotConfig";

const linear = () => null;
const style = { color: null, line: "-", marker: null };

const figure = (series: Figure["series"]): Figure => ({ id: 1, title: "", xlabel: "", ylabel: "", series, hold: false });

describe("plotConfig", () => {
  it("x が増える順なら mode 1 で、x をまとめて y を揃える", () => {
    const config = plotConfig(
      figure([
        { x: [0, 1, 2], y: [0, 1, 4], style },
        { x: [1, 3], y: [5, null], style },
      ]),
      600,
      400,
      linear,
    );
    expect(config.mode).toBe(1);
    expect(config.data).toEqual([
      [0, 1, 2, 3],
      [0, 1, 4, undefined],
      [undefined, 5, undefined, null],
    ]);
  });

  it("x が増える順でない線があれば mode 2 で、点を順につなぐ", () => {
    const config = plotConfig(figure([{ x: [1, 0, -1, 0, 1], y: [0, 1, 0, -1, 0], style }]), 600, 400, linear);
    expect(config.mode).toBe(2);
    expect(config.data[1]).toEqual([
      [1, 0, -1, 0, 1],
      [0, 1, 0, -1, 0],
    ]);
    expect(config.options.series[1].paths).toBe(linear);
  });

  it("印だけの線は線を引かずに点を描く", () => {
    const config = plotConfig(figure([{ x: [0, 1], y: [0, 1], style: { color: "r", line: null, marker: "o" } }]), 600, 400, linear);
    const series = config.options.series[1];
    expect(series.points?.show).toBe(true);
    expect(series.width).toBe(0);
    expect(series.stroke).toBe("#FF0000");
  });
});

describe("strictlyIncreasing / colorOf", () => {
  it("等しい値や NaN（null）があれば増える順ではない", () => {
    expect(strictlyIncreasing([0, 1, 2])).toBe(true);
    expect(strictlyIncreasing([0, 1, 1])).toBe(false);
    expect(strictlyIncreasing([0, null, 2])).toBe(false);
  });

  it("色の指定がなければ MATLAB の色の順番", () => {
    expect(colorOf(style, 0)).toBe(COLOR_ORDER[0]);
    expect(colorOf(style, 8)).toBe(COLOR_ORDER[1]);
    expect(colorOf({ ...style, color: "k" }, 0)).toBe("#000000");
  });
});
