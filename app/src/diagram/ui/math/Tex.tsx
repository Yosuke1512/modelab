import { useMemo } from "react";
import { renderTex } from "../../render/math";

export function Tex({ tex, size }: { tex: string; size: number }) {
  const math = useMemo(() => renderTex(tex, size), [tex, size]);
  return (
    <span
      className="lc-math"
      style={{ width: math.width, height: math.height }}
      dangerouslySetInnerHTML={{ __html: math.svg }}
    />
  );
}
