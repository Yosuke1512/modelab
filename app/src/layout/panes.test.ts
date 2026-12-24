import { describe, expect, it } from "vitest";
import { CONSOLE, closeTab, dropSide, emptyLayout, focusPane, moveTab, neighbor, nextTab, openTab, paneForFigure, panesOf, place, removePane, setRatio, showTab, splitPane, type Layout } from "./panes";

const open = (...tabs: string[]) => tabs.reduce((l, t) => openTab(l, t), emptyLayout());
const show = (l: Layout) => panesOf(l.root).map((p) => `${p.id}${p.id === l.focus ? "!" : ""}:${p.tabs.map((t) => (t === p.active ? `${t}*` : t)).join(",")}`);

describe("ペイン分割", () => {
  it("使っているペインの中で、隣のタブに移る", () => {
    const l = open("a", "b", "c");
    expect([nextTab(l, 1), nextTab(l, -1), nextTab(openTab(l, "a"), -1)]).toEqual(["a", "b", "c"]);
    expect([nextTab(open("a"), 1), nextTab(emptyLayout(), 1)]).toEqual([undefined, undefined]);
    // 分けたペインには移らない
    expect(nextTab(splitPane(l, 1, "right", "c"), 1)).toBeUndefined();
  });

  it("タブを新しいペインに移して分ける。空のペインも作れる", () => {
    const split = splitPane(open("a", "b"), 1, "right", "b");
    expect(show(split)).toEqual(["1:a*", "2!:b*"]);
    expect(show(splitPane(open("a", "b"), 1, "left", "b"))).toEqual(["2!:b*", "1:a*"]);
    expect(show(splitPane(open("a"), 1, "down"))).toEqual(["1:a*", "2!:"]);
    const one = open("a");
    expect(splitPane(one, 1, "right", "a")).toBe(one);
  });

  it("使っているペインに開く。もう開いているタブは、そのペインで前に出す", () => {
    const split = splitPane(open("a", "b"), 1, "right", "b");
    expect(show(openTab(split, "c"))).toEqual(["1:a*", "2!:b,c*"]);
    expect(show(openTab(openTab(split, "c"), "a"))).toEqual(["1!:a*", "2:b,c*"]);
    expect(show(showTab(split, "c", 1))).toEqual(["1:a,c*", "2!:b*"]);
  });

  it("閉じると左の隣を出し、空になったペインはなくす。最後の 1 つは残す", () => {
    expect(show(closeTab(open("a", "b", "c"), "c"))).toEqual(["1!:a,b*"]);
    const split = splitPane(open("a", "b"), 1, "right", "b");
    expect(show(closeTab(split, "b"))).toEqual(["1!:a*"]);
    expect(show(closeTab(split, "a"))).toEqual(["2!:b*"]);
    expect(show(["a", "b"].reduce(closeTab, split))).toEqual(["2!:"]);
    expect(show(removePane(splitPane(open("a"), 1, "right"), 2))).toEqual(["1!:a*"]);
  });

  it("タブを移す", () => {
    expect(show(moveTab(open("a", "b", "c"), "a", 1, 2))).toEqual(["1!:b,c,a*"]);
    const split = splitPane(open("a", "b", "c"), 1, "right", "c");
    expect(show(moveTab(split, "a", 2, 0))).toEqual(["1:b*", "2!:a*,c"]);
    // 最後のタブを移すと、元のペインはなくなる
    expect(show(moveTab(split, "c", 1, 1))).toEqual(["1!:a,c*,b"]);
    // 別のペインの端に落とす
    expect(show(splitPane(split, 1, "up", "c"))).toEqual(["4!:c*", "1:a,b*"]);
  });

  it("図は、図のあるペイン・空のペイン・使っているペインの順に出す", () => {
    const isFigure = (t: string) => t.startsWith("f");
    const split = splitPane(open("a", "b"), 1, "right", "b");
    expect(paneForFigure(split, isFigure)).toBe(2);
    expect(paneForFigure(showTab(split, "f1", 1), isFigure)).toBe(1);
    expect(paneForFigure(focusPane(splitPane(open("a"), 1, "right"), 1), isFigure)).toBe(2);
  });

  it("位置と、隣のペイン", () => {
    // 左に 1、右の上に 2、右の下に 4
    const l = splitPane(splitPane(open("a", "b", "c"), 1, "right", "b"), 2, "down");
    expect(place(l.root).panes.map(({ pane, rect }) => [pane.id, rect.x, rect.y, rect.w, rect.h])).toEqual([
      [1, 0, 0, 0.5, 1],
      [2, 0.5, 0, 0.5, 0.5],
      [4, 0.5, 0.5, 0.5, 0.5],
    ]);
    expect(neighbor(l, 1, "right", [4, 2, 1])).toBe(4);
    expect(neighbor(l, 1, "right", [2, 4, 1])).toBe(2);
    expect(neighbor(l, 2, "down", [])).toBe(4);
    expect(neighbor(l, 2, "left", [])).toBe(1);
    expect(neighbor(l, 1, "left", [])).toBeUndefined();
    expect(neighbor(l, 4, "down", [])).toBe(CONSOLE);
    expect(neighbor(l, 1, "down", [])).toBe(CONSOLE);
    // コンソールからは、下の端に接するうち最近使ったペインへ
    expect(neighbor(l, CONSOLE, "up", [2, 4, 1])).toBe(4);
    expect(neighbor(l, CONSOLE, "up", [1, 2, 4])).toBe(1);
    expect(neighbor(l, CONSOLE, "left", [])).toBeUndefined();
    // 割合が半端でも、隣と分かる
    expect(neighbor(setRatio(l, 3, 0.37), 2, "left", [])).toBe(1);
  });

  it("落とす場所", () => {
    expect([dropSide(0.5, 0.5), dropSide(0.1, 0.5), dropSide(0.9, 0.5), dropSide(0.5, 0.1), dropSide(0.5, 0.95)]).toEqual(["center", "left", "right", "up", "down"]);
  });
});
