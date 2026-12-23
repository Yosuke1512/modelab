import type { Diagram } from "./types";

// 動作確認用のフィードバック系: Y/R = G/(1+GH)
export const sampleDiagram: Diagram = {
  version: 2,
  nodes: [
    { id: "r", kind: "input", label: "R(s)", position: { x: 0, y: 0 } },
    {
      id: "s",
      kind: "sum",
      inputs: [
        { side: "left", sign: "+" },
        { side: "bottom", sign: "-" },
      ],
      outputSide: "right",
      position: { x: 90, y: 0 },
    },
    { id: "g", kind: "block", symbol: "G", flipped: false, position: { x: 220, y: 0 } },
    { id: "b", kind: "branch", position: { x: 340, y: 0 } },
    { id: "y", kind: "output", label: "Y(s)", position: { x: 440, y: 0 } },
    { id: "h", kind: "block", symbol: "H", flipped: true, position: { x: 220, y: 100 } },
  ],
  wires: [
    { id: "w1", from: { nodeId: "r", port: "out" }, to: { nodeId: "s", port: "in0" } },
    { id: "w2", from: { nodeId: "s", port: "out" }, to: { nodeId: "g", port: "in" }, label: "E(s)" },
    { id: "w3", from: { nodeId: "g", port: "out" }, to: { nodeId: "b", port: "in" } },
    { id: "w4", from: { nodeId: "b", port: "out" }, to: { nodeId: "y", port: "in" } },
    { id: "w5", from: { nodeId: "b", port: "out" }, to: { nodeId: "h", port: "in" } },
    { id: "w6", from: { nodeId: "h", port: "out" }, to: { nodeId: "s", port: "in1" } },
  ],
};
