// 図を単体の SVG として書き出す。画面の見た目（CSS）に合わせて描く。

import type { Diagram, Point, Side } from "../core/model/types";
import { labelPosition, type Sizes } from "../core/routing/layout";
import { portLabel, portOffset, portSide, portsOf } from "../core/model/ports";
import { labelToTex } from "../core/tex/label";
import { escapeXml, renderTex, type MathSvg } from "../render/math";
import {
  ARROW_MARKER,
  ARROW_MARKER_ID,
  BRANCH_DOT_RADIUS,
  INK,
  MATH_FONT,
  MATH_SIZE,
  PAPER,
  PORT_LABEL_INSET,
  PORT_LABEL_SIZE,
  WORKSPACE_TEXT_SIZE,
  STROKE_WIDTH,
  pathData,
  round,
} from "../render/svg";

export type SvgImage = { svg: string; width: number; height: number };

const PADDING = 16;
const SIGN_SIZE = 14;

class Bounds {
  minX = Infinity;
  minY = Infinity;
  maxX = -Infinity;
  maxY = -Infinity;

  add(x: number, y: number, width = 0, height = 0) {
    this.minX = Math.min(this.minX, x);
    this.minY = Math.min(this.minY, y);
    this.maxX = Math.max(this.maxX, x + width);
    this.maxY = Math.max(this.maxY, y + height);
  }
}

const placeMath = (math: MathSvg, x: number, y: number) =>
  `<g transform="translate(${round(x)},${round(y)})">${math.svg.replaceAll("currentColor", INK)}</g>`;

// 加え合わせ点の符号。画面の .lc-sum-sign--* と同じ位置に置く
function sumSign(cx: number, cy: number, w: number, h: number, side: Side, sign: "+" | "-", bounds: Bounds) {
  const [x, y, anchor] = {
    left: [cx - w / 2 - 2, cy - 4, "end"],
    right: [cx + w / 2 + 2, cy - 4, "start"],
    top: [cx - 6, cy - h / 2 - 3, "end"],
    bottom: [cx - 6, cy + h / 2 + 12, "end"],
  }[side] as [number, number, string];
  bounds.add(x - SIGN_SIZE, y - SIGN_SIZE, SIGN_SIZE * 2, SIGN_SIZE + 4);
  return (
    `<text x="${round(x)}" y="${round(y)}" font-size="${SIGN_SIZE}" font-family='${MATH_FONT}' ` +
    `text-anchor="${anchor}" fill="${INK}">${sign === "+" ? "+" : "−"}</text>`
  );
}

export function diagramToSvg(
  diagram: Diagram,
  sizes: Sizes,
  routes: ReadonlyMap<string, Point[]>,
  options: { background?: string } = {},
): SvgImage {
  const bounds = new Bounds();
  const parts: string[] = [];
  const nodesById = new Map(diagram.nodes.map((node) => [node.id, node]));

  for (const wire of diagram.wires) {
    const points = routes.get(wire.id);
    if (!points || points.length < 2) continue;
    for (const p of points) bounds.add(p.x, p.y);
    const arrow = nodesById.get(wire.to.nodeId)?.kind !== "branch";
    parts.push(
      `<path d="${pathData(points)}" fill="none" stroke="${INK}" stroke-width="${STROKE_WIDTH}"` +
        `${arrow ? ` marker-end="url(#${ARROW_MARKER_ID})"` : ""}/>`,
    );
    if (wire.label) {
      const math = renderTex(labelToTex(wire.label), MATH_SIZE.label);
      const p = labelPosition(points, math);
      bounds.add(p.x, p.y, math.width, math.height);
      parts.push(placeMath(math, p.x, p.y));
    }
  }

  // ノードは信号線の上に描く（引き出し点で線の端を隠すため）
  for (const node of diagram.nodes) {
    const size = sizes[node.id];
    if (!size) continue;
    const { x, y } = node.position;
    const { width: w, height: h } = size;
    bounds.add(x - w / 2, y - h / 2, w, h);
    switch (node.kind) {
      case "input":
      case "output": {
        const math = renderTex(labelToTex(node.label), MATH_SIZE.terminal);
        parts.push(placeMath(math, x - math.width / 2, y - math.height / 2));
        break;
      }
      case "block": {
        const inset = STROKE_WIDTH / 2;
        parts.push(
          `<rect x="${round(x - w / 2 + inset)}" y="${round(y - h / 2 + inset)}" ` +
            `width="${round(w - STROKE_WIDTH)}" height="${round(h - STROKE_WIDTH)}" ` +
            `fill="${PAPER}" stroke="${INK}" stroke-width="${STROKE_WIDTH}"/>`,
        );
        const math = renderTex(labelToTex(node.symbol), MATH_SIZE.block);
        // 記号は、画面と同じく左右のポートの名前の間の中央に置く
        const width = { left: 0, right: 0 };
        for (const port of node.ports ? portsOf(node) : []) {
          const terminal = [...node.ports!.inputs, ...node.ports!.outputs].find((t) => port.id === `${port.direction}_${t.id}`)!;
          const label = renderTex(labelToTex(portLabel(terminal.label)), PORT_LABEL_SIZE);
          const side = portSide(node, port.id) === "left" ? "left" : "right";
          width[side] = Math.max(width[side], label.width);
          const labelX = side === "left" ? x - w / 2 + PORT_LABEL_INSET : x + w / 2 - PORT_LABEL_INSET - label.width;
          parts.push(placeMath(label, labelX, y + portOffset(node, port.id) - label.height / 2));
        }
        parts.push(placeMath(math, x + (width.left - width.right) / 2 - math.width / 2, y - math.height / 2));
        break;
      }
      case "fromWorkspace":
      case "toWorkspace": {
        const inset = STROKE_WIDTH / 2;
        parts.push(
          `<rect x="${round(x - w / 2 + inset)}" y="${round(y - h / 2 + inset)}" ` +
            `width="${round(w - STROKE_WIDTH)}" height="${round(h - STROKE_WIDTH)}" rx="${round((h - STROKE_WIDTH) / 2)}" ` +
            `fill="${PAPER}" stroke="${INK}" stroke-width="${STROKE_WIDTH}"/>`,
        );
        if (node.label) {
          const math = renderTex(labelToTex(node.label), MATH_SIZE.label);
          parts.push(placeMath(math, x - math.width / 2, y - math.height / 2));
        } else {
          parts.push(
            `<text x="${round(x)}" y="${round(y + WORKSPACE_TEXT_SIZE * 0.35)}" font-size="${WORKSPACE_TEXT_SIZE}" font-family="monospace" ` +
              `text-anchor="middle" fill="${INK}">${escapeXml(node.variable)}</text>`,
          );
        }
        break;
      }
      case "sum":
        parts.push(
          `<circle cx="${round(x)}" cy="${round(y)}" r="${round(w / 2 - STROKE_WIDTH / 2)}" ` +
            `fill="${PAPER}" stroke="${INK}" stroke-width="${STROKE_WIDTH}"/>`,
        );
        for (const input of node.inputs) parts.push(sumSign(x, y, w, h, input.side, input.sign, bounds));
        break;
      case "branch":
        parts.push(`<circle cx="${round(x)}" cy="${round(y)}" r="${BRANCH_DOT_RADIUS}" fill="${INK}"/>`);
        break;
    }
  }

  if (bounds.minX === Infinity) bounds.add(0, 0);
  const left = Math.floor(bounds.minX - PADDING);
  const top = Math.floor(bounds.minY - PADDING);
  const width = Math.ceil(bounds.maxX + PADDING) - left;
  const height = Math.ceil(bounds.maxY + PADDING) - top;
  const background = options.background
    ? `<rect x="${left}" y="${top}" width="${width}" height="${height}" fill="${options.background}"/>`
    : "";

  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="${left} ${top} ${width} ${height}">` +
    `<defs>${ARROW_MARKER}</defs>${background}${parts.join("")}</svg>\n`;
  return { svg, width, height };
}
