import { describe, expect, it } from "vitest";
import { setParameters, updateNode } from "./model/edit";
import { sampleDiagram } from "./model/sample";
import { changedParameters, linkedDiagrams, parameterUses, relevantParameters, sharedParameters, usedParameters } from "./parameters";

const parent = updateNode(sampleDiagram, "g", "block", { expr: "K/(T*s+1)", ref: "sub.json" });
const child = updateNode(sampleDiagram, "g", "block", { expr: "K/(s+a)" });

describe("usedParameters", () => {
  it("式の変数と、式のないブロックの記号（s と読めない式は除く）", () => {
    expect([...usedParameters(parent)].sort()).toEqual(["H", "K", "T"]);
    expect([...usedParameters(updateNode(parent, "g", "block", { expr: "K/(" }))]).toEqual(["H"]);
  });
});

describe("parameterUses", () => {
  it("名前の順に、使っているブロックの記号と並べる", () => {
    const diagram = updateNode(parent, "h", "block", { expr: "K*K_2" });
    expect(parameterUses(diagram)).toEqual([
      { name: "K", tex: "K", symbols: ["G", "H"] },
      { name: "K_2", tex: "K_{2}", symbols: ["H"] },
      { name: "T", tex: "T", symbols: ["G"] },
    ]);
  });
});

describe("sharedParameters", () => {
  it("親の値を優先し、親で未設定なら子の値。片方だけで使うものは含めない", () => {
    const p = setParameters(parent, { K: 2, T: 3 });
    const c = setParameters(child, { K: 10, H: 5, a: 7 });
    expect(sharedParameters(p, c)).toEqual({ K: 2, H: 5 });
    expect(sharedParameters(parent, child)).toEqual({});
  });
});

describe("changedParameters / relevantParameters", () => {
  it("未設定に戻ったものは初期値になる", () => {
    const before = setParameters(parent, { K: 2, T: 3 });
    expect(changedParameters(before, setParameters(parent, { T: 3 }))).toEqual({ K: 1 });
    expect(changedParameters(before, before)).toEqual({});
  });

  it("使っていない名前は、値を持っているときだけ残す", () => {
    expect(relevantParameters(child, { K: 2, T: 3 })).toEqual({ K: 2 });
    expect(relevantParameters(setParameters(child, { T: 5 }), { T: 3 })).toEqual({ T: 3 });
  });
});

describe("linkedDiagrams", () => {
  it("結び付きを両方向にたどる", () => {
    const tabs = [
      { key: "main", name: "main.json", diagram: parent },
      { key: "sub", name: "sub.json", diagram: updateNode(child, "h", "block", { ref: "inner.json" }) },
      { key: "inner", name: "inner.json", diagram: sampleDiagram },
      { key: "other", name: "other.json", diagram: sampleDiagram },
    ];
    expect([...linkedDiagrams(tabs, "inner")].sort()).toEqual(["inner", "main", "sub"]);
    expect([...linkedDiagrams(tabs, "other")]).toEqual(["other"]);
  });
});
