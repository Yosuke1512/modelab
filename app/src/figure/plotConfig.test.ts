import { describe, expect, it } from "vitest";
import type { Axes, Figure, Series } from "../backend";
import { COLOR_ORDER, colorOf, plotConfig, stemPaths, strictlyIncreasing } from "./plotConfig";
import { markerShape, markerSvg } from "./markers";
import { degreeTicks, equalRanges } from "./extras";
import { figureDigits } from "./exportRequests";
import { figureToSvg, formatTick } from "./svgExport";
import { formatValue, linearTicks, tickLabels } from "./ticks";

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
  xtickFormat: null,
  ytickFormat: null,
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
      digits: null,
      digitsSet: 0,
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
      digits: null,
      digitsSet: 0,
      current: 0,
      axes: [axes([line([0, 1, 2], [-170, -100, -10])], { ytickDegrees: true, marks: [{ x: 1, y: -100, label: "最大値 1", series: 0 }] })],
    };
    const plain = figureToSvg(figure, [{ x: [0, 2], y: [-180, 0] }], 400, 300).svg;
    expect(plain).toContain(">-135<");
    expect(plain).not.toContain("最大値 1");
    expect(figureToSvg(figure, [{ x: [0, 2], y: [-180, 0] }], 400, 300, true).svg).toContain("最大値 1");
  });
});

describe("tickLabels", () => {
  const range = (min: number, max: number, digits = 2) => tickLabels(linearTicks(min, max), digits).labels;

  it("いちばん大きい目盛りを有効数字 2 桁にし、小数点以下の桁をそろえる", () => {
    expect(range(0, 1)).toEqual(["0", "0.2", "0.4", "0.6", "0.8", "1.0"]);
    expect(range(-0.05, 0.05)).toEqual(["-0.040", "-0.020", "0", "0.020", "0.040"]);
    expect(range(0, 12)).toEqual(["0", "2", "4", "6", "8", "10", "12"]);
    expect(range(0, 86400)).toEqual(["0", "20000", "40000", "60000", "80000"]);
  });

  it("桁数を変えられる", () => {
    expect(range(0, 5, 1)).toEqual(["0", "1", "2", "3", "4", "5"]);
    expect(range(0, 5, 2)).toEqual(["0", "1.0", "2.0", "3.0", "4.0", "5.0"]);
    expect(range(0, 1, 3)).toEqual(["0", "0.20", "0.40", "0.60", "0.80", "1.00"]);
  });

  it("大きい値と小さい値は、10 のべき乗を軸でまとめる", () => {
    expect(tickLabels(linearTicks(0, 3e5), 2)).toEqual({ labels: ["0", "0.5", "1.0", "1.5", "2.0", "2.5", "3.0"], scale: "×10⁵" });
    expect(tickLabels(linearTicks(0, 4e-5), 2)).toEqual({ labels: ["0", "1.0", "2.0", "3.0", "4.0"], scale: "×10⁻⁵" });
    expect(tickLabels(linearTicks(0, 86400), 2).scale).toBe("");
  });

  it("指定の桁では区別できない目盛りは、足りる分だけ桁を増やす", () => {
    expect(range(100, 101)).toEqual(["100.0", "100.2", "100.4", "100.6", "100.8", "101.0"]);
    expect(range(1000000, 1000010)).toEqual(["1000000", "1000002", "1000004", "1000006", "1000008", "1000010"]);
    expect(tickLabels([-180, -135, -90, -45, 0], 2).labels).toEqual(["-180", "-135", "-90", "-45", "0"]);
  });

  it("どの範囲でも、目盛りの数値は互いに違い、位置と合う", () => {
    for (let k = -12; k <= 12; k++)
      for (const [lo, hi] of [[0, 1], [-3, 7], [1, 1.01], [9.99, 10.02], [0, 3.7]] as const)
        for (const digits of [1, 2, 5]) {
          const ticks = linearTicks(lo * 10 ** k, hi * 10 ** k);
          const { labels, scale } = tickLabels(ticks, digits);
          expect(new Set(labels).size).toBe(ticks.length);
          const power = scale && Number([...scale.slice(3)].map((c) => (c === "⁻" ? "-" : "⁰¹²³⁴⁵⁶⁷⁸⁹".indexOf(c))).join(""));
          const back = labels.map((s) => Number(`${s}e${power || 0}`));
          back.forEach((v, i) => expect(Math.abs(v - ticks[i])).toBeLessThan((hi - lo) * 10 ** k * 1e-3));
        }
  });

  it("SVG の目盛りにも使う", () => {
    const figure = { id: 1, rows: 1, cols: 1, axes: [axes([line([0, 1], [0, 3e5])])] } as unknown as Figure;
    const svg = figureToSvg(figure, []).svg;
    expect(svg).toContain(">1.5<");
    expect(svg.match(/×10/g)).toHaveLength(1);
    expect(figureToSvg(figure, [], 800, 600, false, 3).svg).toContain(">1.50<");
  });
});

// coreutils の printf の出力（ちょうど中間の値の丸めは、C と違って 0 から遠い方なので除く）
// prettier-ignore
const PRINTF: [string, number, string][] = [["%g", 0, "0"], ["%g", 1, "1"], ["%g", -2.5, "-2.5"], ["%g", 0.1, "0.1"], ["%g", 123456, "123456"], ["%g", 1234567, "1.23457e+06"], ["%g", 1e-05, "1e-05"], ["%g", 0.00012345, "0.00012345"], ["%g", 30000000000.0, "3e+10"], ["%g", -1e-07, "-1e-07"], ["%g", 100, "100"], ["%.3g", 0, "0"], ["%.3g", 1, "1"], ["%.3g", -2.5, "-2.5"], ["%.3g", 0.1, "0.1"], ["%.3g", 123456, "1.23e+05"], ["%.3g", 1234567, "1.23e+06"], ["%.3g", 1e-05, "1e-05"], ["%.3g", 0.00012345, "0.000123"], ["%.3g", 30000000000.0, "3e+10"], ["%.3g", -1e-07, "-1e-07"], ["%.3g", 100, "100"], ["%f", 0, "0.000000"], ["%f", 1, "1.000000"], ["%f", -2.5, "-2.500000"], ["%f", 0.1, "0.100000"], ["%f", 123456, "123456.000000"], ["%f", 1234567, "1234567.000000"], ["%f", 1e-05, "0.000010"], ["%f", 0.00012345, "0.000123"], ["%f", 30000000000.0, "30000000000.000000"], ["%f", 100, "100.000000"], ["%.2f", 0, "0.00"], ["%.2f", 1, "1.00"], ["%.2f", -2.5, "-2.50"], ["%.2f", 0.1, "0.10"], ["%.2f", 123456, "123456.00"], ["%.2f", 1234567, "1234567.00"], ["%.2f", 1e-05, "0.00"], ["%.2f", 0.00012345, "0.00"], ["%.2f", 30000000000.0, "30000000000.00"], ["%.2f", 100, "100.00"], ["%8.3f", 0, "   0.000"], ["%8.3f", 1, "   1.000"], ["%8.3f", -2.5, "  -2.500"], ["%8.3f", 0.1, "   0.100"], ["%8.3f", 123456, "123456.000"], ["%8.3f", 1234567, "1234567.000"], ["%8.3f", 1e-05, "   0.000"], ["%8.3f", 0.00012345, "   0.000"], ["%8.3f", 30000000000.0, "30000000000.000"], ["%8.3f", 100, " 100.000"], ["%-8.1fx", 0, "0.0     x"], ["%-8.1fx", 1, "1.0     x"], ["%-8.1fx", -2.5, "-2.5    x"], ["%-8.1fx", 0.1, "0.1     x"], ["%-8.1fx", 123456, "123456.0x"], ["%-8.1fx", 1234567, "1234567.0x"], ["%-8.1fx", 1e-05, "0.0     x"], ["%-8.1fx", 0.00012345, "0.0     x"], ["%-8.1fx", 30000000000.0, "30000000000.0x"], ["%-8.1fx", 100, "100.0   x"], ["%08.2f", 0, "00000.00"], ["%08.2f", 1, "00001.00"], ["%08.2f", -2.5, "-0002.50"], ["%08.2f", 0.1, "00000.10"], ["%08.2f", 123456, "123456.00"], ["%08.2f", 1234567, "1234567.00"], ["%08.2f", 1e-05, "00000.00"], ["%08.2f", 0.00012345, "00000.00"], ["%08.2f", 30000000000.0, "30000000000.00"], ["%08.2f", 100, "00100.00"], ["%+.1f", 0, "+0.0"], ["%+.1f", 1, "+1.0"], ["%+.1f", -2.5, "-2.5"], ["%+.1f", 0.1, "+0.1"], ["%+.1f", 123456, "+123456.0"], ["%+.1f", 1234567, "+1234567.0"], ["%+.1f", 1e-05, "+0.0"], ["%+.1f", 0.00012345, "+0.0"], ["%+.1f", 30000000000.0, "+30000000000.0"], ["%+.1f", 100, "+100.0"], ["% .1f", 0, " 0.0"], ["% .1f", 1, " 1.0"], ["% .1f", -2.5, "-2.5"], ["% .1f", 0.1, " 0.1"], ["% .1f", 123456, " 123456.0"], ["% .1f", 1234567, " 1234567.0"], ["% .1f", 1e-05, " 0.0"], ["% .1f", 0.00012345, " 0.0"], ["% .1f", 30000000000.0, " 30000000000.0"], ["% .1f", 100, " 100.0"], ["%e", 0, "0.000000e+00"], ["%e", 1, "1.000000e+00"], ["%e", -2.5, "-2.500000e+00"], ["%e", 0.1, "1.000000e-01"], ["%e", 123456, "1.234560e+05"], ["%e", 1234567, "1.234567e+06"], ["%e", 1e-05, "1.000000e-05"], ["%e", 0.00012345, "1.234500e-04"], ["%e", 30000000000.0, "3.000000e+10"], ["%e", -1e-07, "-1.000000e-07"], ["%e", 100, "1.000000e+02"], ["%.1e", 0, "0.0e+00"], ["%.1e", 1, "1.0e+00"], ["%.1e", -2.5, "-2.5e+00"], ["%.1e", 0.1, "1.0e-01"], ["%.1e", 123456, "1.2e+05"], ["%.1e", 1234567, "1.2e+06"], ["%.1e", 1e-05, "1.0e-05"], ["%.1e", 0.00012345, "1.2e-04"], ["%.1e", 30000000000.0, "3.0e+10"], ["%.1e", -1e-07, "-1.0e-07"], ["%.1e", 100, "1.0e+02"], ["%E", 0, "0.000000E+00"], ["%E", 1, "1.000000E+00"], ["%E", -2.5, "-2.500000E+00"], ["%E", 0.1, "1.000000E-01"], ["%E", 123456, "1.234560E+05"], ["%E", 1234567, "1.234567E+06"], ["%E", 1e-05, "1.000000E-05"], ["%E", 0.00012345, "1.234500E-04"], ["%E", 30000000000.0, "3.000000E+10"], ["%E", -1e-07, "-1.000000E-07"], ["%E", 100, "1.000000E+02"], ["%G", 0, "0"], ["%G", 1, "1"], ["%G", -2.5, "-2.5"], ["%G", 0.1, "0.1"], ["%G", 123456, "123456"], ["%G", 1234567, "1.23457E+06"], ["%G", 1e-05, "1E-05"], ["%G", 0.00012345, "0.00012345"], ["%G", 30000000000.0, "3E+10"], ["%G", -1e-07, "-1E-07"], ["%G", 100, "100"], ["%#.4g", 0, "0.000"], ["%#.4g", 1, "1.000"], ["%#.4g", -2.5, "-2.500"], ["%#.4g", 0.1, "0.1000"], ["%#.4g", 123456, "1.235e+05"], ["%#.4g", 1234567, "1.235e+06"], ["%#.4g", 1e-05, "1.000e-05"], ["%#.4g", 0.00012345, "0.0001234"], ["%#.4g", 30000000000.0, "3.000e+10"], ["%#.4g", -1e-07, "-1.000e-07"], ["%#.4g", 100, "100.0"], ["%.0f", 0, "0"], ["%.0f", 1, "1"], ["%.0f", 0.1, "0"], ["%.0f", 123456, "123456"], ["%.0f", 1234567, "1234567"], ["%.0f", 1e-05, "0"], ["%.0f", 0.00012345, "0"], ["%.0f", 30000000000.0, "30000000000"], ["%.0f", 100, "100"], ["%g%%", 0, "0%"], ["%g%%", 1, "1%"], ["%g%%", -2.5, "-2.5%"], ["%g%%", 0.1, "0.1%"], ["%g%%", 123456, "123456%"], ["%g%%", 1234567, "1.23457e+06%"], ["%g%%", 1e-05, "1e-05%"], ["%g%%", 0.00012345, "0.00012345%"], ["%g%%", 30000000000.0, "3e+10%"], ["%g%%", -1e-07, "-1e-07%"], ["%g%%", 100, "100%"], ["a%.1fb", 0, "a0.0b"], ["a%.1fb", 1, "a1.0b"], ["a%.1fb", -2.5, "a-2.5b"], ["a%.1fb", 0.1, "a0.1b"], ["a%.1fb", 123456, "a123456.0b"], ["a%.1fb", 1234567, "a1234567.0b"], ["a%.1fb", 1e-05, "a0.0b"], ["a%.1fb", 0.00012345, "a0.0b"], ["a%.1fb", 30000000000.0, "a30000000000.0b"], ["a%.1fb", 100, "a100.0b"]];

describe("formatValue", () => {
  it("printf と同じに書く", () => {
    const cases: [string, number, string][] = PRINTF;
    for (const [format, value, expected] of cases) expect([format, value, formatValue(format, value)]).toEqual([format, value, expected]);
  });

  it("MATLAB の桁区切りと、整数でない値の %d", () => {
    expect(formatValue("$%,.2f", 1234567.891)).toBe("$1,234,567.89");
    expect(formatValue("%,d", -86400)).toBe("-86,400");
    expect(formatValue("%,.0f", 999)).toBe("999");
    expect(formatValue("%d", 0.5)).toBe("0.5");
    expect(formatValue("%.1f", -0.01)).toBe("0.0");
  });

  it("書式があれば、桁数の代わりに使う。整数・指数・桁区切りの書式は ×10ᵏ でまとめない", () => {
    const ticks = linearTicks(0, 2e5);
    expect(tickLabels(ticks, 2, "%.2f")).toEqual({ labels: ["0.00", "0.50", "1.00", "1.50", "2.00"], scale: "×10⁵" });
    expect(tickLabels(ticks, 2, "%,.0f")).toEqual({ labels: ["0", "50,000", "100,000", "150,000", "200,000"], scale: "" });
    expect(tickLabels(linearTicks(0, 4), 2, "%g kg").labels).toEqual(["0 kg", "1 kg", "2 kg", "3 kg", "4 kg"]);
  });
});

describe("figureDigits", () => {
  it("ツールバーと figdigits のうち後の方を使う", () => {
    const figure = (digits: number | null, digitsSet: number) => ({ digits, digitsSet }) as Figure;
    expect(figureDigits(figure(null, 0), undefined, null)).toBe(2);
    expect(figureDigits(figure(null, 0), undefined, 4)).toBe(4);
    expect(figureDigits(figure(3, 1), undefined, 4)).toBe(3);
    expect(figureDigits(figure(3, 1), { digits: 5, digitsSet: 1 }, 4)).toBe(5);
    expect(figureDigits(figure(3, 2), { digits: 5, digitsSet: 1 }, 4)).toBe(3);
    expect(figureDigits(figure(null, 2), { digits: 5, digitsSet: 1 }, 4)).toBe(4);
  });
});
