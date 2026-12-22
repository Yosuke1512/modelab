// 図の JSON 形式での保存・読込。

import { portDirection } from "./ports";
import { SIDES, type Diagram, type DiagramNode, type Wire } from "./types";

export function serializeDiagram(diagram: Diagram): string {
  return `${JSON.stringify(diagram, null, 2)}\n`;
}

type Obj = Record<string, unknown>;

const isObj = (v: unknown): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);
const isPoint = (v: unknown) => isObj(v) && typeof v.x === "number" && typeof v.y === "number";
const isSide = (v: unknown) => SIDES.includes(v as never);
const isOptionalString = (v: unknown) => v === undefined || typeof v === "string";
const isPortRef = (v: unknown) => isObj(v) && typeof v.nodeId === "string" && typeof v.port === "string";

function fail(where: string): never {
  throw new Error(`図のファイルとして読み込めません（${where} の形式が不正です）`);
}

function checkNode(v: unknown, where: string): DiagramNode {
  if (!isObj(v) || typeof v.id !== "string" || !isPoint(v.position)) fail(where);
  switch (v.kind) {
    case "input":
    case "output":
      if (typeof v.label !== "string") fail(where);
      break;
    case "block":
      if (
        typeof v.symbol !== "string" ||
        typeof v.flipped !== "boolean" ||
        !isOptionalString(v.expr) ||
        !isOptionalString(v.ref)
      )
        fail(where);
      break;
    case "sum":
      if (
        !Array.isArray(v.inputs) ||
        !v.inputs.every((input) => isObj(input) && isSide(input.side) && (input.sign === "+" || input.sign === "-")) ||
        !isSide(v.outputSide)
      )
        fail(where);
      break;
    case "branch":
      break;
    default:
      fail(where);
  }
  return v as DiagramNode;
}

function checkWire(v: unknown, where: string): Wire {
  if (
    !isObj(v) ||
    typeof v.id !== "string" ||
    !isPortRef(v.from) ||
    !isPortRef(v.to) ||
    !isOptionalString(v.label) ||
    !(v.waypoints === undefined || (Array.isArray(v.waypoints) && v.waypoints.every(isPoint)))
  )
    fail(where);
  return v as Wire;
}

export function parseDiagram(text: string): Diagram {
  let json: unknown;
  try {
    json = JSON.parse(text);
  } catch {
    throw new Error("図のファイルとして読み込めません（JSON ではありません）");
  }
  if (!isObj(json) || json.version !== 1 || !Array.isArray(json.nodes) || !Array.isArray(json.wires)) {
    fail("ファイル全体");
  }

  const parameters = json.parameters;
  if (
    parameters !== undefined &&
    !(isObj(parameters) && Object.values(parameters).every((v) => typeof v === "number" && Number.isFinite(v)))
  ) {
    fail("parameters");
  }

  const nodes = json.nodes.map((node, i) => checkNode(node, `nodes[${i}]`));
  const wires = json.wires.map((wire, i) => checkWire(wire, `wires[${i}]`));

  const nodesById = new Map(nodes.map((node) => [node.id, node]));
  if (nodesById.size !== nodes.length) fail("nodes の id（重複）");
  if (new Set(wires.map((wire) => wire.id)).size !== wires.length) fail("wires の id（重複）");
  wires.forEach((wire, i) => {
    const from = nodesById.get(wire.from.nodeId);
    const to = nodesById.get(wire.to.nodeId);
    if (!from || portDirection(from, wire.from.port) !== "out") fail(`wires[${i}].from`);
    if (!to || portDirection(to, wire.to.port) !== "in") fail(`wires[${i}].to`);
  });

  return { version: 1, nodes, wires, ...(parameters ? { parameters: parameters as Record<string, number> } : {}) };
}
