import { expect, it } from "vitest";
import { detectLang, lang, setLang, tr } from "./i18n";

it("OS の言語から既定の言語を決める（分からなければ日本語）", () => {
  expect(detectLang("ja-JP", false)).toBe("ja");
  expect(detectLang("ja", false)).toBe("ja");
  expect(detectLang("en-US", false)).toBe("en");
  expect(detectLang("de-DE", false)).toBe("en");
  expect(detectLang("en-US", true)).toBe("ja");
  expect(detectLang(undefined, false)).toBe("ja");
});

it("切り替えた言語の文を使う", () => {
  setLang("en");
  expect(lang()).toBe("en");
  expect(tr("保存", "Save")).toBe("Save");
  setLang("ja");
  expect(tr("保存", "Save")).toBe("保存");
});

it("英語にすると、画面の部品のエラーも英語になる", async () => {
  const { parseExpr } = await import("./diagram/core/expr/parse");
  const { parseSignalCsv } = await import("./diagram/io/csv");
  setLang("en");
  try {
    expect(() => parseExpr("1+")).toThrow("The expression ends too early");
    expect(() => parseSignalCsv("0,1\n")).toThrow("At least 2 rows of numbers are needed");
  } finally {
    setLang("ja");
  }
  expect(() => parseExpr("1+")).toThrow("式が途中で終わっています");
});
