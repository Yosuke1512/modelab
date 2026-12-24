import { describe, expect, it } from "vitest";
import { baseName, isDiagramPath, withDiagramExtension } from "./file";

describe("withDiagramExtension", () => {
  it("拡張子がなければ .mld を付ける", () => {
    expect(withDiagramExtension("feedback")).toBe("feedback.mld");
    expect(withDiagramExtension(" feedback.MLD ")).toBe("feedback.MLD");
  });

  it("空なら undefined", () => {
    expect(withDiagramExtension("  ")).toBeUndefined();
  });
});

describe("baseName / isDiagramPath", () => {
  it("拡張子を除く", () => {
    expect(baseName("feedback.mld")).toBe("feedback");
    expect(baseName("v1.2.json")).toBe("v1.2");
    expect(baseName(".mld")).toBe("diagram");
  });

  it("図のファイル（.mld と loop-canvas の .json）か", () => {
    expect(isDiagramPath("/a/loop.mld")).toBe(true);
    expect(isDiagramPath("C:\\a\\loop.JSON")).toBe(true);
    expect(isDiagramPath("/a/run.m")).toBe(false);
  });
});
