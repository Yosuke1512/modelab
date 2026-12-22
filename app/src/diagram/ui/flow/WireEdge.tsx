// 信号線。経路は routeDiagram で計算済みのものを描く。
// 1 本だけ選ばれているときは各区間の中央につまみを出し、ドラッグでその区間を平行移動して経路を調整できる。

import { BaseEdge, useReactFlow, type EdgeProps } from "@xyflow/react";
import { useContext, type PointerEvent as ReactPointerEvent } from "react";
import type { Point } from "../../core/model/types";
import { labelPosition } from "../../core/routing/layout";
import { dragSegment } from "../../core/routing/manual";
import { labelToTex } from "../../core/tex/label";
import { renderTex } from "../../render/math";
import { MATH_SIZE, TONE_COLOR, arrowMarkerId, pathData, type Tone } from "../../render/svg";
import { GRID } from "./grid";
import type { WireFlowEdge } from "./toFlow";
import { WireEditingContext } from "./wireEditing";

// これより短い区間にはつまみを出さない（端点のそばの短い区間で、矢印をつまみで隠さないように）
const MIN_SEGMENT = 24;
const HANDLE_LONG = 14;
const HANDLE_SHORT = 6;
// 指で操作する端末では、つまみの周りのこの幅も押せるようにする（見えない当たりの枠）
const TOUCH_PAD = 12;

const snap = (v: number) => Math.round(v / GRID) * GRID;

function WireLabel({ points, label, tone }: { points: Point[]; label: string; tone?: Tone }) {
  const math = renderTex(labelToTex(label), MATH_SIZE.label);
  const p = labelPosition(points, math);
  return (
    <g
      className="lc-wire-label"
      style={tone ? { color: TONE_COLOR[tone] } : undefined}
      transform={`translate(${p.x},${p.y})`}
      dangerouslySetInnerHTML={{ __html: math.svg }}
    />
  );
}

function SegmentHandles({ wireId, points }: { wireId: string; points: Point[] }) {
  const editing = useContext(WireEditingContext);
  const { screenToFlowPosition } = useReactFlow();
  if (!editing) return null;

  const startDrag = (event: ReactPointerEvent, index: number) => {
    event.stopPropagation();
    event.preventDefault();
    // ドラッグを始めた時点の経路と位置を基準に、移動量だけを毎回計算し直す
    const origin = points;
    const start = screenToFlowPosition({ x: event.clientX, y: event.clientY });
    const horizontal = origin[index].y === origin[index + 1].y;
    const base = horizontal ? origin[index].y : origin[index].x;
    editing.begin();

    // 経路の形が変わるとつまみが作り直されることがあるので、window で受け取る
    const onMove = (e: PointerEvent) => {
      const p = screenToFlowPosition({ x: e.clientX, y: e.clientY });
      const offset = snap(base + (horizontal ? p.y - start.y : p.x - start.x)) - base;
      editing.setWaypoints(wireId, dragSegment(origin, index, offset).slice(1, -1));
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
      editing.end();
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
  };

  return (
    <>
      {points.slice(0, -1).map((a, i) => {
        const b = points[i + 1];
        if (Math.abs(b.x - a.x) + Math.abs(b.y - a.y) < MIN_SEGMENT) return null;
        const horizontal = a.y === b.y;
        const [w, h] = horizontal ? [HANDLE_LONG, HANDLE_SHORT] : [HANDLE_SHORT, HANDLE_LONG];
        const [cx, cy] = [(a.x + b.x) / 2, (a.y + b.y) / 2];
        return (
          <g key={i} className={horizontal ? "lc-segment-handle--h" : "lc-segment-handle--v"}>
            <rect
              className="lc-segment-hit nodrag nopan"
              x={cx - w / 2 - TOUCH_PAD}
              y={cy - h / 2 - TOUCH_PAD}
              width={w + 2 * TOUCH_PAD}
              height={h + 2 * TOUCH_PAD}
              onPointerDown={(event) => startDrag(event, i)}
            />
            <rect
              className="lc-segment-handle nodrag nopan"
              data-segment={i}
              x={cx - w / 2}
              y={cy - h / 2}
              width={w}
              height={h}
              rx={2}
              onPointerDown={(event) => startDrag(event, i)}
            />
          </g>
        );
      })}
    </>
  );
}

export function WireEdge({ id, data, interactionWidth }: EdgeProps<WireFlowEdge>) {
  const points = data?.points;
  if (!points || points.length < 2) return null;
  const { tone } = data;
  return (
    <>
      <BaseEdge
        path={pathData(points)}
        markerEnd={data.arrow ? `url(#${arrowMarkerId(tone)})` : undefined}
        style={tone ? { stroke: TONE_COLOR[tone], strokeWidth: 2.5 } : undefined}
        interactionWidth={interactionWidth}
      />
      {data.label && <WireLabel points={points} label={data.label} tone={tone} />}
      {data.editable && <SegmentHandles wireId={id} points={points} />}
    </>
  );
}

export const edgeTypes = { wire: WireEdge };
