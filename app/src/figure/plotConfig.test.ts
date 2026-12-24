import { describe, expect, it } from "vitest";
import type { Axes, Figure, Series } from "../backend";
import { COLOR_ORDER, colorOf, plotConfig, stemPaths, strictlyIncreasing } from "./plotConfig";
import { markerShape, markerSvg } from "./markers";
import { degreeTicks, equalRanges } from "./extras";
import { figureToSvg, formatTick, linearTicks } from "./svgExport";

const style = { color: null, line: "-", marker: null };
const line = (x: (number | null)[], y: (number | null)[], extra: Partial<Series> = {}): Series => ({ x, y, style, kind: "line", label: null, ...extra });

const axes = (series: Series[], extra: Partial<Axes> = {}): Axes => ({
  position: 1,
  title: "",
  xlabel: "",
  ylabel: "",
  series,
  hold: false,
  xscale: "linear",
  yscale: "linear",
  grid: false,
  legend: false,
  xlim: null,
  ylim: null,
  xlink: null,
  ytickDegrees: false,
  equal: false,
  marks: [],
  ...extra,
});

describe("plotConfig", () => {
  it("x が増える順なら mode 1 で、x をまとめて y を揃える", () => {
    const config = plotConfig(axes([line([0, 1, 2], [0, 1, 4]), line([1, 3], [5, null])]), 600, 400);
    expect(config.mode).toBe(1);
    expect(config.data).toEqual([
      [0, 1, 2, 3],
      [0, 1, 4, undefined],
      [undefined, 5, undefined, null],
    ]);
  });

  it("x が増える順でない線があれば mode 2 で、点を順につなぐ", () => {
    const config = plotConfig(axes([line([1, 0, -1, 0, 1], [0, 1, 0, -1, 0])]), 600, 400);
    expect(config.mode).toBe(2);
    expect(config.data[1]).toEqual([
      [1, 0, -1, 0, 1],
      [0, 1, 0, -1, 0],
    ]);
  });

  it("対数の軸は 0 以下を描かず、範囲の指定は固定の範囲にする", () => {
    const config = plotConfig(axes([line([0, 1, 10, 100], [1, 2, 3, 4])], { xscale: "log", ylim: [0, 5] }), 600, 400);
    expect(config.data[0]).toEqual([1, 10, 100]);
    expect(config.options.scales?.x?.distr).toBe(3);
    expect(config.options.scales?.y?.range).toEqual([0, 5]);
    expect(config.options.scales?.y?.auto).toBe(false);
  });

  it("stem と印だけの線", () => {
    const config = plotConfig(axes([line([0, 1], [1, 2], { kind: "stem" }), line([0, 1], [0, 1], { style: { color: "r", line: null, marker: "o" } })]), 600, 400);
    expect(config.options.series[1].paths).toBe(stemPaths);
    expect(config.options.series[1].points?.show).toBe(true);
    expect(config.options.series[2].width).toBe(0);
    expect(config.options.series[2].stroke).toBe("#FF0000");
  });

  it("凡例は legend を使ったときだけ、文字は label か data1, data2, …", () => {
    expect(plotConfig(axes([line([0], [0])]), 600, 400).options.legend?.show).toBe(false);
    const config = plotConfig(axes([line([0], [0], { label: "sin" }), line([0], [0])], { legend: true }), 600, 400);
    expect(config.options.legend?.show).toBe(true);
    expect([config.options.series[1].label, config.options.series[2].label]).toEqual(["sin", "data2"]);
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
    // #RRGGBB はそのまま（伝達関数の図で、系ごとに色をそろえる）。ほかの文字は色の順番
    expect(colorOf({ ...style, color: "#D95319" }, 0)).toBe("#D95319");
    expect(colorOf({ ...style, color: "orange" }, 2)).toBe(COLOR_ORDER[2]);
  });
});

describe("SVG の書き出し", () => {
  it("目盛りは範囲の中のきりのよい値", () => {
    expect(linearTicks(0, 1)).toEqual([0, 0.2, 0.4, 0.6, 0.8, 1]);
    expect(linearTicks(-3, 7)).toEqual([-2, 0, 2, 4, 6]);
    expect(formatTick(0.25)).toBe("0.25");
    expect(formatTick(123456)).toBe("1.2e5");
  });

  it("subplot の軸ごとに、題名・目盛り・線・凡例を描く", () => {
    const figure: Figure = {
      id: 1,
      rows: 2,
      cols: 1,
      current: 0,
      axes: [
        axes([line([0, 1, 2], [0, 1, 4], { label: "x²" })], { position: 1, title: "上 & 下", legend: true, grid: true }),
        axes([line([1, 10, 100], [1, 2, 3])], { position: 2, xscale: "log", xlabel: "周波数" }),
      ],
    };
    const { svg } = figureToSvg(figure, [undefined, undefined], 800, 600);
    expect(svg).toContain("上 &amp; 下");
    expect(svg).toContain(">x²</text>");
    expect(svg).toContain(">周波数</text>");
    expect(svg.match(/<path /g)).toHaveLength(2);
    // 対数の軸の目盛りは 10 のべき乗
    expect(svg).toContain(">10</text>");
    expect(svg).toContain(">100</text>");
  });
});

describe("印の形", () => {
  it("MATLAB の印の文字ごとに形を決める", () => {
    expect(markerShape("o")).toEqual({ kind: "circle", r: 0.85, filled: false });
    expect(markerShape(".")).toMatchObject({ kind: "circle", filled: true });
    expect(markerShape("x")).toMatchObject({ kind: "lines" });
    expect((markerShape("*") as { segments: unknown[] }).segments).toHaveLength(4);
    expect((markerShape("p") as { points: unknown[] }).points).toHaveLength(10);
    expect((markerShape("^") as { points: [number, number][] }).points[0]).toEqual([0, -1]);
  });

  it("SVG では輪郭だけ（'.' は塗りつぶし）", () => {
    expect(markerSvg(markerShape("o"), 10, 20, 4, "#f00")).toBe('<circle cx="10" cy="20" r="3.4" fill="none" stroke="#f00" stroke-width="1.5"/>');
    expect(markerSvg(markerShape("."), 10, 20, 4, "#f00")).toBe('<circle cx="10" cy="20" r="1.8" fill="#f00"/>');
    expect(markerSvg(markerShape("+"), 10, 20, 4, "#f00")).toBe('<path d="M6,20L14,20M10,16L10,24" fill="none" stroke="#f00" stroke-width="1.5"/>');
    expect(markerSvg(markerShape("s"), 0, 0, 1, "#000")).toContain('points="-0.8,-0.8 0.8,-0.8 0.8,0.8 -0.8,0.8"');
  });
});

describe("角度の目盛り・縦横の比・特性値の点", () => {
  it("角度の目盛りは 15・30・45・90・180° の倍数で、間が 5 つまで", () => {
    expect(degreeTicks(-180, 0)).toEqual([-180, -135, -90, -45, 0]);
    expect(degreeTicks(-100, -10)).toEqual([-90, -60, -30]);
    expect(degreeTicks(-40, 0)).toEqual([-30, -15, 0]);
    expect(degreeTicks(-400, 10)).toEqual([-360, -270, -180, -90, 0]);
  });

  it("縦と横の 1 目盛りの長さをそろえる（範囲をすべて入れ、足りない方を広げる）", () => {
    expect(equalRanges([0, 10], [0, 1], 200, 100)).toEqual({ x: [0, 10], y: [-2, 3] });
    expect(equalRanges([-1, 1], [-4, 4], 100, 100)).toEqual({ x: [-4, 4], y: [-4, 4] });
    expect(equalRanges([0, 1], [0, 1], 0, 100)).toEqual({ x: [0, 1], y: [0, 1] });
  });

  it("SVG: 位相の目盛りと、特性値の点（出すときだけ）", () => {
    const figure: Figure = {
      id: 1,
      rows: 1,
      cols: 1,
      current: 0,
      axes: [axes([line([0, 1, 2], [-170, -100, -10])], { ytickDegrees: true, marks: [{ x: 1, y: -100, label: "最大値 1", series: 0 }] })],
    };
    const plain = figureToSvg(figure, [{ x: [0, 2], y: [-180, 0] }], 400, 300).svg;
    expect(plain).toContain(">-135<");
    expect(plain).not.toContain("最大値 1");
    expect(figureToSvg(figure, [{ x: [0, 2], y: [-180, 0] }], 400, 300, true).svg).toContain("最大値 1");
  });
});
