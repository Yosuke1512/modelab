import { describe, expect, it } from "vitest";
import { historyPrefix, pairKey } from "./pairs";

// 「|」をカーソルとして、キーを順に打った結果
function type(initial: string, ...keys: string[]): string {
  let start = initial.indexOf("|");
  let text = initial.replace("|", "");
  let end = start;
  for (const key of keys) {
    const edit = pairKey(text, start, end, key);
    if (edit) {
      text = text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
      ({ start, end } = edit);
    } else if (key === "Backspace") {
      text = text.slice(0, start - 1) + text.slice(end);
      start = end = start - 1;
    } else {
      text = text.slice(0, start) + key + text.slice(end);
      start = end = start + 1;
    }
  }
  return `${text.slice(0, start)}|${text.slice(start)}`;
}

describe("pairKey", () => {
  it("かっこと引用符を組で入れる", () => {
    expect(type("sin|", "(")).toBe("sin(|)");
    expect(type("|", "[")).toBe("[|]");
    expect(type("|", "{")).toBe("{|}");
    expect(type("|", '"')).toBe('"|"');
    expect(type("|", ..."load('a')")).toBe("load('a')|");
    expect(type("|", ..."f((a))")).toBe("f((a))|");
  });

  it("語の前では、開く方だけを入れる", () => {
    expect(type("|abc", "(")).toBe("(|abc");
  });

  it("足りない閉じるかっこは入れる", () => {
    expect(type("f((a|)", ")")).toBe("f((a)|)");
  });

  it("転置の「'」は組にしない", () => {
    expect(type("A|", "'")).toBe("A'|");
    expect(type("(A + B)|", "'")).toBe("(A + B)'|");
    expect(type("|", ..."[1 2]'")).toBe("[1 2]'|");
    expect(type("A.|", "'")).toBe("A.'|");
  });

  it("文字列とコメントの中では組にしない", () => {
    expect(type("|", ..."'a(b'")).toBe("'a(b'|");
    expect(type("% a |", "(")).toBe("% a (|");
    expect(type("fprintf('%d|')", "(")).toBe("fprintf('%d(|')");
  });

  it("Backspace で空の組を消す", () => {
    expect(type("f(|)", "Backspace")).toBe("f|");
    expect(type("'|'", "Backspace")).toBe("|");
    expect(type("f(a|)", "Backspace")).toBe("f(|)");
    // 閉じた文字列の後ろの「'」は消さない
    expect(type("'a'|'", "Backspace")).toBe("'a|'");
  });

  it("選んだ範囲を囲む", () => {
    expect(pairKey("a + b", 0, 5, "(")).toEqual({ from: 0, to: 5, insert: "(a + b)", start: 1, end: 6 });
  });
});

it("履歴は、自動で入れた閉じるかっこを除いて探す", () => {
  expect(historyPrefix("plot()", 5)).toBe("plot(");
  expect(historyPrefix("load('')", 6)).toBe("load('");
  expect(historyPrefix("plot(x)", 7)).toBe("plot(x)");
});
