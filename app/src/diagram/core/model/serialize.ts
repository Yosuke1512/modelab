// 図の JSON 形式での保存・読込。

import { portDirection } from "./ports";
import { SIDES, type Diagram, type DiagramNode, type Terminal, type Wire } from "./types";
import { tr } from "../../../i18n";

const terminalJson = (t: Terminal) => ({ id: t.id, label: t.label });

// キーの順を固定して書く（git で差分を読めるように。仕様書 12 章）。省いてよい値（式のないブロックの expr など）は書かない
function nodeJson(node: DiagramNode): Record<string, unknown> {
  const position = { x: node.position.x, y: node.position.y };
  switch (node.kind) {
    case "input":
    case "output":
      return { id: node.id, kind: node.kind, label: node.label, position };
    case "block":
      return {
        id: node.id,
        kind: node.kind,
        symbol: node.symbol,
        ...(node.expr !== undefined ? { expr: node.expr } : {}),
        ...(node.ref !== undefined ? { ref: node.ref } : {}),
        ...(node.ports ? { ports: { inputs: node.ports.inputs.map(terminalJson), outputs: node.ports.outputs.map(terminalJson) } } : {}),
        flipped: node.flipped,
        position,
      };
    case "sum":
      return { id: node.id, kind: node.kind, inputs: node.inputs.map((i) => ({ side: i.side, sign: i.sign })), outputSide: node.outputSide, position };
    case "branch":
      return { id: node.id, kind: node.kind, position };
    case "fromWorkspace":
    case "toWorkspace":
      return { id: node.id, kind: node.kind, variable: node.variable, ...(node.label ? { label: node.label } : {}), position };
  }
}

function wireJson(wire: Wire): Record<string, unknown> {
  return {
    id: wire.id,
    from: { nodeId: wire.from.nodeId, port: wire.from.port },
    to: { nodeId: wire.to.nodeId, port: wire.to.port },
    ...(wire.label !== undefined ? { label: wire.label } : {}),
    ...(wire.waypoints ? { waypoints: wire.waypoints.map((p) => ({ x: p.x, y: p.y })) } : {}),
  };
}

export function serializeDiagram(diagram: Diagram): string {
  const parameters = diagram.parameters && Object.fromEntries(Object.entries(diagram.parameters).sort(([a], [b]) => a.localeCompare(b, "en")));
  const json = {
    version: 2,
    ...(diagram.ts !== undefined ? { ts: diagram.ts } : {}),
    nodes: diagram.nodes.map(nodeJson),
    wires: diagram.wires.map(wireJson),
    ...(parameters ? { parameters } : {}),
  };
  return `${JSON.stringify(json, null, 2)}\n`;
}

type Obj = Record<string, unknown>;

const isObj = (v: unknown): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);
const isPoint = (v: unknown) => isObj(v) && typeof v.x === "number" && typeof v.y === "number";
const isSide = (v: unknown) => SIDES.includes(v as never);
const isOptionalString = (v: unknown) => v === undefined || typeof v === "string";
const isTerminals = (v: unknown) => Array.isArray(v) && v.every((t) => isObj(t) && typeof t.id === "string" && typeof t.label === "string");
const isPortRef = (v: unknown) => isObj(v) && typeof v.nodeId === "string" && typeof v.port === "string";

function fail(where: string): never {
  throw new Error(tr(`図のファイルとして読み込めません（${where} の形式が不正です）`, `Cannot read this as a diagram file (${where} is malformed)`));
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
        !isOptionalString(v.ref) ||
        !(v.ports === undefined || (isObj(v.ports) && isTerminals(v.ports.inputs) && isTerminals(v.ports.outputs)))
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
    case "fromWorkspace":
    case "toWorkspace":
      if (typeof v.variable !== "string" || !isOptionalString(v.label)) fail(where);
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
    throw new Error(tr("図のファイルとして読み込めません（JSON ではありません）", "Cannot read this as a diagram file (it is not JSON)"));
  }
  if (!isObj(json) || (json.version !== 1 && json.version !== 2) || !Array.isArray(json.nodes) || !Array.isArray(json.wires)) {
    fail(tr("ファイル全体", "the whole file"));
  }
  const ts = json.ts;
  if (ts !== undefined && !(typeof ts === "number" && Number.isFinite(ts) && ts > 0)) fail(tr("ts（サンプル時間は正の数）", "ts (the sample time must be positive)"));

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
  if (nodesById.size !== nodes.length) fail(tr("nodes の id（重複）", "the ids of nodes (duplicated)"));
  if (new Set(wires.map((wire) => wire.id)).size !== wires.length) fail(tr("wires の id（重複）", "the ids of wires (duplicated)"));
  wires.forEach((wire, i) => {
    const from = nodesById.get(wire.from.nodeId);
    const to = nodesById.get(wire.to.nodeId);
    if (!from || portDirection(from, wire.from.port) !== "out") fail(`wires[${i}].from`);
    if (!to || portDirection(to, wire.to.port) !== "in") fail(`wires[${i}].to`);
  });

  return {
    version: 2,
    ...(ts !== undefined ? { ts: ts as number } : {}),
    nodes,
    wires,
    ...(parameters ? { parameters: parameters as Record<string, number> } : {}),
  };
}
