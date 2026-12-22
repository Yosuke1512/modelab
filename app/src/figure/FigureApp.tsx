// 図のウィンドウ。開いたときに今の図を読み、その後は更新の知らせ（figure-updated）を受けて描き直す。
// MATLAB と同じく、OS の配色によらず白地に描く。

import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import uPlot from "uplot";
import { getFigure, type FigureView } from "../backend";
import { plotConfig } from "./plotConfig";

export function figureIdFromHash(hash: string): number | undefined {
  const match = /^#figure=(\d+)$/.exec(hash);
  return match ? Number(match[1]) : undefined;
}

export function FigureApp({ id }: { id: number }) {
  const [figure, setFigure] = useState<FigureView | null>();

  useEffect(() => {
    let disposed = false;
    // 読み込みと知らせが前後しても、新しい図で古い図を上書きしない
    const accept = (next: FigureView) => setFigure((prev) => (prev && prev.revision >= next.revision ? prev : next));
    const unlisten = listen<FigureView>("figure-updated", (event) => {
      if (event.payload.id === id) accept(event.payload);
    });
    void getFigure(id).then((loaded) => {
      if (disposed) return;
      if (loaded) accept(loaded);
      else setFigure((prev) => prev ?? null);
    });
    return () => {
      disposed = true;
      void unlisten.then((off) => off());
    };
  }, [id]);

  return (
    <div className="ml-figure">
      {figure ? (
        <Plot figure={figure} />
      ) : (
        <p className="ml-figure-empty">{figure === null ? `図 ${id} はありません。` : "図を読み込んでいます…"}</p>
      )}
    </div>
  );
}

function Plot({ figure }: { figure: FigureView }) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const linear = uPlot.paths.linear!();
    const { options, data } = plotConfig(figure, element.clientWidth, element.clientHeight, linear);
    const chart = new uPlot(options, data, element);
    const observer = new ResizeObserver(() => {
      const resized = plotConfig(figure, element.clientWidth, element.clientHeight, linear).options;
      chart.setSize({ width: resized.width, height: resized.height });
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      chart.destroy();
    };
  }, [figure]);

  return <div className="ml-plot" ref={ref} />;
}
