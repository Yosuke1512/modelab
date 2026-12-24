// 画面表示と SVG 書き出しで共通の、描画用の定数と部品。

import type { Point } from "../core/model/types";

export const INK = "#1a1a1a";
export const PAPER = "#ffffff";
export const STROKE_WIDTH = 1.5;
export const MATH_FONT = '"Times New Roman", "Noto Serif", serif';

// 数式の文字サイズ（px）
export const MATH_SIZE = { terminal: 18, block: 20, label: 16 } as const;

// 多入力多出力のブロックの、ポートの名前の文字サイズと、枠からの距離（.lc-block--ports の padding と合わせる）
export const PORT_LABEL_SIZE = 12;
export const PORT_LABEL_INSET = 8;

// From Workspace・To Workspace の変数の名前（.lc-workspace-text と合わせる）
export const WORKSPACE_TEXT_SIZE = 13;

export const BRANCH_DOT_RADIUS = 4;

// 図上の強調表示の色（path: 前向き経路・ループ、error: 図の問題箇所）
export const TONE_COLOR = { path: "#ea580c", error: "#dc2626" } as const;
export type Tone = keyof typeof TONE_COLOR;

const arrowMarker = (id: string, color: string) =>
  `<marker id="${id}" viewBox="-10 -5 10 10" refX="0" refY="0" markerWidth="10" markerHeight="10" ` +
  `markerUnits="userSpaceOnUse" orient="auto"><path d="M-10,-4L0,0L-10,4z" fill="${color}"/></marker>`;

// 画面上の信号線の色。キャンバスの背景は OS のダークモードに追従して暗くなることがあるので、
// 明るい背景でも暗い背景でも見える緑にする（styles.css の --lc-wire と合わせる）。SVG 書き出しは INK のまま
export const SCREEN_WIRE_COLOR = "#16a34a";

export const ARROW_MARKER_ID = "lc-arrow";
// SVG 書き出し用
export const ARROW_MARKER = arrowMarker(ARROW_MARKER_ID, INK);
export const arrowMarkerId = (tone?: Tone) => (tone ? `${ARROW_MARKER_ID}-${tone}` : ARROW_MARKER_ID);
// 画面表示用。強調表示の色の矢印も含む
export const ARROW_MARKERS =
  arrowMarker(ARROW_MARKER_ID, SCREEN_WIRE_COLOR) +
  Object.entries(TONE_COLOR)
    .map(([tone, color]) => arrowMarker(arrowMarkerId(tone as Tone), color))
    .join("");

export const round = (v: number) => Math.round(v * 100) / 100;

export const pathData = (points: Point[]) =>
  points.map((p, i) => `${i === 0 ? "M" : "L"}${round(p.x)},${round(p.y)}`).join("");
