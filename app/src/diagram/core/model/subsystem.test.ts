import { describe, expect, it } from "vitest";
import { diagramFileNameInFolder, subsystemFileName, subsystemTemplate } from "./subsystem";
import type { BlockNode } from "./types";

const block: BlockNode = { id: "b", kind: "block", symbol: "G_{1}", expr: "K/s", flipped: false, position: { x: 0, y: 0 } };

describe("subsystem", () => {
  it("子の図は 入力 → 同じ記号・式のブロック → 出力 で、連続・離散も親と同じ", () => {
    const d = subsystemTemplate(block);
    expect(d.nodes.map((n) => n.kind)).toEqual(["input", "block", "output"]);
    expect(d.nodes[1]).toMatchObject({ symbol: "G_{1}", expr: "K/s" });
    expect(d.ts).toBeUndefined();
    const discrete = subsystemTemplate({ ...block, expr: undefined }, 0.1);
    expect(discrete.ts).toBe(0.1);
    expect(discrete.nodes[0]).toMatchObject({ label: "U(z)" });
    expect(discrete.nodes[1]).not.toHaveProperty("expr");
  });

  it("ファイル名", () => {
    expect(subsystemFileName("G_{1}")).toBe("G_1.mld");
    expect(subsystemFileName("\\omega")).toBe("omega.mld");
    expect(subsystemFileName("{}")).toBe("subsystem.mld");
    expect(diagramFileNameInFolder(" plant ")).toBe("plant.mld");
    expect(diagramFileNameInFolder("plant.MLD")).toBe("plant.MLD");
    expect(diagramFileNameInFolder("dir/plant")).toBeUndefined();
    expect(diagramFileNameInFolder("..\\plant")).toBeUndefined();
    expect(diagramFileNameInFolder(".hidden")).toBeUndefined();
    expect(diagramFileNameInFolder("  ")).toBeUndefined();
  });
});
