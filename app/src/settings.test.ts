import { describe, expect, it } from "vitest";
import { cssVariables, DEFAULTS, startupCommands, type Settings } from "./settings";

const make = (patch: Partial<Settings>): Settings => ({ ...DEFAULTS, ...patch });

describe("cssVariables", () => {
  it("設定していなければ、何も変えない", () => {
    expect(cssVariables(DEFAULTS, false)).toEqual({});
    expect(cssVariables(make({ appearance: { font: null, zoom: null }, colors: { light: { accent: null }, dark: {} } }), false)).toEqual({});
  });

  it("今の明暗の色だけを使う", () => {
    const s = make({ colors: { light: { text: "#111111" }, dark: { keyword: "#ff00ff" } } });
    expect(cssVariables(s, false)).toEqual({ "--lc-text": "#111111", "--lc-ink": "#111111" });
    expect(cssVariables(s, true)).toEqual({ "--ml-syntax-keyword": "#ff00ff" });
  });

  it("フォントと文字の大きさ", () => {
    const s = make({ appearance: { font: 'My "Mono"', font_size: 16 } });
    expect(cssVariables(s, false)).toEqual({ "--ml-mono": '"My \\"Mono\\"", var(--ml-mono-default)', "--ml-code-size": "16px" });
  });
});

it("起動したときの命令", () => {
  const s = make({ startup: { folder: "~/it's", path: ["a", "b"], commands: ["format long", " "] } });
  expect(startupCommands(s, false)).toEqual({ setup: ["cd('~/it''s');", "addpath('b');", "addpath('a');"], commands: ["format long"] });
  expect(startupCommands(s, true).setup).toEqual(["addpath('b');", "addpath('a');"]);
});
