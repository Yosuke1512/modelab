import { describe, expect, it } from "vitest";
import { formatCsv, parseSignalCsv, timeSignalName } from "./csv";

describe("parseSignalCsv", () => {
  it("見出しの行と 3 列目以降は読み飛ばす", () => {
    expect(parseSignalCsv("time,u,memo\n0,0,a\n0.5,1,b\n1,1,c\n")).toEqual({
      header: { time: "time", value: "u" },
      t: [0, 0.5, 1],
      u: [0, 1, 1],
    });
  });

  it("見出しなし・タブ区切り・BOM・CRLF・引用符・空行・# の行", () => {
    const text = '﻿# 入力信号\r\n"0"\t"1e-3"\r\n\r\n 1 \t -2.5 \r\n';
    expect(parseSignalCsv(text)).toEqual({ header: undefined, t: [0, 1], u: [0.001, -2.5] });
  });

  it("読めない値・時刻の順・列や行の不足は、行番号つきで知らせる", () => {
    expect(() => parseSignalCsv("t,u\n0,1\n1,abc\n")).toThrow("3 行目: 「abc」を数値として読めません");
    expect(() => parseSignalCsv("0,1\n1,\n")).toThrow("2 行目: 「」を数値として読めません");
    expect(() => parseSignalCsv("0,1\n1,1\n1,2\n")).toThrow("3 行目: 時刻が前の行より大きくありません");
    expect(() => parseSignalCsv("0\n1\n")).toThrow("1 行目: 2 列目");
    expect(() => parseSignalCsv("t,u\n0,1\n")).toThrow("2 行以上");
  });
});

describe("formatCsv", () => {
  it("1 行目に見出し、値は有効数字 12 桁、求められない値は空欄", () => {
    const csv = formatCsv([
      { name: "t", values: [0, 0.1 + 0.2] },
      { name: 'a,"b"', values: [1 / 3, NaN] },
    ]);
    expect(csv).toBe('t,"a,""b"""\n0,0.333333333333\n0.3,\n');
  });
});

it("timeSignalName: Y(s) → Y(t)", () => {
  expect(timeSignalName("Y(s)")).toBe("Y(t)");
  expect(timeSignalName("u")).toBe("u");
});
