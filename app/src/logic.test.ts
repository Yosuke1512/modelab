// 画面に依存しない処理のテスト（出力の順番、セクション、字下げ、実行のしかた、表の貼り付け、パス）。

import { describe, expect, it } from "vitest";
import type { EvalReply, OutputItem } from "./backend";
import { baseName, dirName, joinPath, samePath } from "./backend";
import { StreamAssembler, type StreamEvent } from "./console/stream";
import { indentDepth, isSectionHeader, runCommand, sectionAt } from "./editor/text";
import { variableNameOf } from "./folder/FolderPanel";
import { cellStatement, isNumberText, parseTsv, pasteStatement, toTsv } from "./workspace/grid";

const text = (t: string): OutputItem => ({ kind: "text", text: t });
const reply = (streamed: number, output: OutputItem[] = []): EvalReply => ({
  output,
  streamed,
  error: null,
  clearConsole: false,
  variables: [],
  cwd: "/",
  open: [],
  moved: [],
  exit: false,
});

describe("StreamAssembler", () => {
  it("結果がかたまりより先に届いても、残りの出力は最後に足す", () => {
    const events: StreamEvent[] = [];
    const assembler = new StreamAssembler((e) => events.push(e));
    assembler.chunk(0, [text("a")]);
    assembler.done(reply(2, [text("c")]));
    expect(events.map((e) => e.type)).toEqual(["items"]);
    assembler.chunk(1, [text("b")]);
    expect(events).toEqual([
      { type: "items", items: [text("a")] },
      { type: "items", items: [text("b")] },
      { type: "done", reply: reply(2, [text("c")]) },
    ]);
  });

  it("かたまりが入れ違っても番号の順に出す", () => {
    const events: StreamEvent[] = [];
    const assembler = new StreamAssembler((e) => events.push(e));
    assembler.chunk(1, [text("b")]);
    assembler.chunk(0, [text("a")]);
    assembler.done(reply(2));
    expect(events.map((e) => (e.type === "items" ? e.items : "done"))).toEqual([[text("a")], [text("b")], "done"]);
  });
});

describe("エディタ", () => {
  const lines = ["% はじめ", "x = 1;", "%% 計算", "y = x + 1;", "z = y * 2;", "%% 表示", "disp(z)"];

  it("カーソルのあるセクションを探す", () => {
    expect(isSectionHeader("%% 計算")).toBe(true);
    expect(isSectionHeader("%%")).toBe(true);
    expect(isSectionHeader("% ふつうのコメント")).toBe(false);
    expect(sectionAt(lines, 1)).toEqual({ start: 0, end: 1, title: "" });
    expect(sectionAt(lines, 4)).toEqual({ start: 2, end: 4, title: "計算" });
    expect(sectionAt(lines, 6)).toEqual({ start: 5, end: 6, title: "表示" });
  });

  it("ブロックの中は 1 段深く、end や else の行は 1 段浅く", () => {
    expect(indentDepth("for k = 1:10", 0, "")).toBe(1);
    expect(indentDepth("    s = s + k;", 1, "end")).toBe(0);
    expect(indentDepth("if x > 0 % 正なら", 0, "")).toBe(1);
    expect(indentDepth("if x, y = 1; end", 0, "")).toBe(0);
    expect(indentDepth("else", 0, "")).toBe(1);
    expect(indentDepth("    y = 1;", 1, "else")).toBe(0);
    expect(indentDepth("function y = f(x)", 0, "")).toBe(1);
    expect(indentDepth("disp('for')", 0, "")).toBe(0);
    expect(indentDepth("x = a';", 0, "")).toBe(0);
  });

  it("現在のフォルダのファイルは名前で、ほかは run で実行する", () => {
    expect(runCommand("/home/u/work/fib.m", "/home/u/work", samePath)).toBe("fib");
    expect(runCommand("/home/u/other/fib.m", "/home/u/work", samePath)).toBe("run('/home/u/other/fib.m')");
    expect(runCommand("C:\\Users\\u\\a b\\x.m", "C:\\Users\\u", samePath)).toBe("run('C:\\Users\\u\\a b\\x.m')");
    expect(runCommand("/w/my-script.m", "/w", samePath)).toBe("run('/w/my-script.m')");
  });
});

describe("行列エディタ", () => {
  it("Excel からの貼り付けを読み、代入の文にする", () => {
    expect(parseTsv("1\t2\r\n3\t4\r\n")).toEqual([
      ["1", "2"],
      ["3", "4"],
    ]);
    expect(pasteStatement("A", 0, 1, [["1", "2"], ["3", "4"]])).toEqual({ code: "A(1:2, 2:3) = [1 2; 3 4];" });
    expect(pasteStatement("A", 2, 0, [["5"]])).toEqual({ code: "A(3, 1) = [5];" });
    expect(pasteStatement("A", 0, 0, [["1", "abc"]])).toEqual({ error: "「abc」は数値として貼り付けられません。" });
    expect(toTsv([["1", "2"], ["3", "4"]])).toBe("1\t2\n3\t4");
  });

  it("数値として書ける値", () => {
    for (const ok of ["1", "-2.5", "1e-3", ".5", "Inf", "NaN", "1+2i", "3.5-0.5j", "2i", "-i"]) expect(isNumberText(ok), ok).toBe(true);
    for (const bad of ["abc", "1,2", "", "1 2"]) expect(isNumberText(bad), bad).toBe(false);
    expect(cellStatement("M", 1, 2, " 3.5 ")).toBe("M(2, 3) = 3.5;");
  });
});

describe("現在のフォルダ", () => {
  it("ファイル名から変数名を作る", () => {
    expect(variableNameOf("data.csv")).toBe("data");
    expect(variableNameOf("data-1.csv")).toBe("data_1");
    expect(variableNameOf("2024 年.txt")).toBe("X2024__");
  });
});

describe("パス", () => {
  it("Windows とほかのパスを扱う", () => {
    expect(joinPath("/home/u", "a.m")).toBe("/home/u/a.m");
    expect(joinPath("C:\\Users\\u", "a.m")).toBe("C:\\Users\\u\\a.m");
    expect(baseName("C:\\Users\\u\\a.m")).toBe("a.m");
    expect(dirName("/home/u/a.m")).toBe("/home/u");
    expect(dirName("/a")).toBe("/");
    expect(dirName("C:\\a")).toBe("C:\\");
    expect(samePath("C:\\Users\\U\\", "c:/users/u")).toBe(true);
  });
});
