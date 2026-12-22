import { describe, expect, it } from "vitest";
import { apply, begin, createHistory, end, redo, rewrite, undo } from "./history";

describe("history", () => {
  it("apply した変更を undo / redo で行き来できる", () => {
    let h = createHistory("a");
    h = apply(h, "b");
    h = apply(h, "c");
    h = undo(h);
    expect(h.present).toBe("b");
    h = undo(h);
    expect(h.present).toBe("a");
    h = redo(h);
    expect(h.present).toBe("b");
  });

  it("undo の後に apply すると、やり直し履歴は消える", () => {
    let h = createHistory("a");
    h = apply(h, "b");
    h = undo(h);
    h = apply(h, "c");
    expect(h.future).toEqual([]);
    expect(redo(h)).toBe(h);
  });

  it("同じ状態を apply しても履歴は増えない", () => {
    const h = createHistory("a");
    expect(apply(h, "a")).toBe(h);
  });

  it("履歴の端では undo / redo しても変わらない", () => {
    const h = createHistory("a");
    expect(undo(h)).toBe(h);
    expect(redo(h)).toBe(h);
  });

  describe("begin〜end", () => {
    it("間の編集を 1 回分の履歴にまとめる", () => {
      let h = createHistory("a");
      h = begin(h);
      h = apply(h, "b");
      h = apply(h, "c");
      h = end(h);
      expect(h.present).toBe("c");
      expect(h.past).toEqual(["a"]);
      expect(undo(h).present).toBe("a");
    });

    it("何も変わらなければ履歴を積まない", () => {
      let h = createHistory("a");
      h = begin(h);
      h = end(h);
      expect(h.past).toEqual([]);
      expect(h.batchBase).toBeUndefined();
    });

    it("最後に元の状態へ戻っていれば履歴を積まない", () => {
      let h = createHistory("a");
      h = begin(h);
      h = apply(h, "b");
      h = apply(h, "a");
      h = end(h);
      expect(h.past).toEqual([]);
    });

    it("途中では undo / redo を受け付けない", () => {
      let h = apply(createHistory("a"), "b");
      h = begin(h);
      expect(undo(h)).toBe(h);
    });
  });
});

describe("rewrite", () => {
  const same = (a: { x: number; k: number }, b: { x: number; k: number }) => a.x === b.x && a.k === b.k;
  const setK = (k: number) => (s: { x: number; k: number }) => (s.k === k ? s : { ...s, k });

  it("すべての状態を編集し、履歴には積まない。変化のない段は除く", () => {
    let h = createHistory({ x: 0, k: 1 });
    h = apply(h, { x: 1, k: 1 });
    h = apply(h, { x: 1, k: 5 });
    const r = rewrite(h, setK(9), same);
    expect(r).toEqual({ past: [{ x: 0, k: 9 }], present: { x: 1, k: 9 }, future: [] });
    expect(rewrite(r, setK(9), same)).toBe(r);
  });
  it("まとめ編集の途中でも、編集がなければ end で積まない", () => {
    const h = end(rewrite(begin(createHistory({ x: 0, k: 1 })), setK(2), same));
    expect(h.past).toEqual([]);
  });
});
