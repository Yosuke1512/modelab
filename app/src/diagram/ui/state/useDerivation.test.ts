import { describe, expect, it } from "vitest";
import { moveNodes, updateNode, updateWire } from "../../core/model/edit";
import { sampleDiagram } from "../../core/model/sample";
import { structureKey } from "./useDerivation";

describe("structureKey", () => {
  it("ノードを動かしたり信号線の経路を変えたりしただけでは変わらず、式やサンプル時間を変えると変わる", () => {
    const key = structureKey(sampleDiagram);
    expect(structureKey(moveNodes(sampleDiagram, new Map([["g", { x: 40, y: 20 }]])))).toBe(key);
    expect(structureKey(updateWire(sampleDiagram, "w2", { waypoints: [{ x: 1, y: 2 }] }))).toBe(key);
    expect(structureKey(updateNode(sampleDiagram, "g", "block", { expr: "K/s" }))).not.toBe(key);
    expect(structureKey({ ...sampleDiagram, ts: 0.1 })).not.toBe(key);
  });
});
