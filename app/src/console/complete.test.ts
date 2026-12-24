import { describe, expect, it } from "vitest";
import { completionContext } from "./complete";

describe("completionContext", () => {
  it("名前を補う", () => {
    expect(completionContext("lins")).toEqual({ kind: "name", prefix: "lins" });
    expect(completionContext("y = sin(x) + co")).toEqual({ kind: "name", prefix: "co" });
    expect(completionContext("a = 1; b")).toEqual({ kind: "name", prefix: "b" });
    expect(completionContext("disp(")).toBeUndefined();
    // 式（演算子の後ろに空白）はコマンド形式ではない
    expect(completionContext("a + b")).toEqual({ kind: "name", prefix: "b" });
    expect(completionContext("x = st")).toEqual({ kind: "name", prefix: "st" });
  });

  it("コマンドの引数はパスを補う（cd・addpath・rmpath はフォルダだけ）", () => {
    expect(completionContext("cd Doc")).toEqual({ kind: "path", token: "Doc", dirsOnly: true });
    expect(completionContext("cd ")).toEqual({ kind: "path", token: "", dirsOnly: true });
    expect(completionContext("cd ~/de")).toEqual({ kind: "path", token: "~/de", dirsOnly: true });
    expect(completionContext("open samples/se")).toEqual({ kind: "path", token: "samples/se", dirsOnly: false });
    expect(completionContext("load data A")).toEqual({ kind: "path", token: "A", dirsOnly: false });
    expect(completionContext("x = 1; run ../les")).toEqual({ kind: "path", token: "../les", dirsOnly: false });
  });

  it("help・doc・clear の引数は名前を補う", () => {
    expect(completionContext("help bo")).toEqual({ kind: "name", prefix: "bo" });
    expect(completionContext("clear x y")).toEqual({ kind: "name", prefix: "y" });
    expect(completionContext("help ")).toBeUndefined();
  });

  it("文字列の中はパスを補う", () => {
    expect(completionContext("mv * su")).toEqual({ kind: "path", token: "su", dirsOnly: false });
    expect(completionContext("load('da")).toEqual({ kind: "path", token: "da", dirsOnly: false });
    expect(completionContext("cd('~/Doc")).toEqual({ kind: "path", token: "~/Doc", dirsOnly: false });
    expect(completionContext('M = readmatrix("sub/me')).toEqual({ kind: "path", token: "sub/me", dirsOnly: false });
    expect(completionContext("disp 'a b")).toEqual({ kind: "path", token: "a b", dirsOnly: false });
    // 閉じた文字列の後ろと、転置の「'」
    expect(completionContext("s = 'abc'; t")).toEqual({ kind: "name", prefix: "t" });
    expect(completionContext("B = A' * x")).toEqual({ kind: "name", prefix: "x" });
    expect(completionContext("s = 'it''s ok")).toEqual({ kind: "path", token: "it''s ok", dirsOnly: false });
  });

  it("キーワードの後ろは名前、コメントの中は補わない", () => {
    expect(completionContext("if le")).toEqual({ kind: "name", prefix: "le" });
    expect(completionContext("function y = na")).toEqual({ kind: "name", prefix: "na" });
    expect(completionContext("x = 1; % co")).toBeUndefined();
    expect(completionContext("% it's\nli")).toEqual({ kind: "name", prefix: "li" });
    expect(completionContext("fprintf('%d da")).toEqual({ kind: "path", token: "%d da", dirsOnly: false });
  });
});
