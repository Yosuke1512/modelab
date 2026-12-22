import { expect, it } from "vitest";
import { errorText } from "./Console";

const at = (file: string | null, line: number, fn: string | null = null) => ({ file, function: fn, line, column: 1 });

it("ファイルの中のエラーは、場所と呼び出しの経路を書く", () => {
  const error = { message: "大きすぎます", identifier: "", location: at("/home/u/inner.m", 3, "inner"), stack: [at("C:\\\\w\\\\outer.m", 3, "outer"), at(null, 2)] };
  expect(errorText(error, "a = 1;\nouter")).toBe(
    "エラー: 大きすぎます\n  場所: inner.m 3 行目（関数 inner）\n  呼び出し元: outer.m 3 行目（関数 outer）\n  呼び出し元: 入力の 2 行目\n",
  );
});

it("1 行の入力のエラーは、文だけを書く", () => {
  const error = { message: "x がありません", identifier: "", location: at(null, 1), stack: [] };
  expect(errorText(error, "x + 1")).toBe("エラー: x がありません\n");
});
