// 図のウィンドウ。開いたときに今の図を読み、その後は更新の知らせ（figure-updated）を受けて描き直す。
// subplot の軸を格子に並べ、MATLAB と同じく OS の配色によらず白地に描く。
// 操作: ドラッグで拡大、ダブルクリックか「全体表示」で戻す、ホイールで拡大・縮小、
// 中ボタンか Shift を押しながらのドラッグで移動。カーソルの位置の値を下に出す。PNG・SVG で保存できる。
// 同じ xlink の軸（ボード線図のゲインと位相）は横軸の拡大・移動を連動させ、特性値の点（ステップ応答）は「特性値」で出し入れする。

import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import uPlot from "uplot";
import { getFigure, getLanguage, writeBinaryFile, type Axes, type FigureView } from "../backend";
import { svgToPng } from "../diagram/io/png";
import { marksPlugin } from "./extras";
import { plotConfig } from "./plotConfig";
import { figureToSvg, formatTick, type AxesRange } from "./svgExport";
import { isLang, setLang, tr, useLang } from "../i18n";

export function figureIdFromHash(hash: string): number | undefined {
  const match = /^#figure=(\d+)$/.exec(hash);
  return match ? Number(match[1]) : undefined;
}

export function FigureApp({ id }: { id: number }) {
  const [figure, setFigure] = useState<FigureView | null>();
  const [readout, setReadout] = useState<string>();
  const [message, setMessage] = useState<string>();
  // 軸ごとの uPlot（全体表示と、保存するときの今の範囲に使う）
  const charts = useRef(new Map<number, uPlot>());
  // 特性値の点を出すか
  const [showMarks, setShowMarks] = useState(false);
  // 横軸を連動させている途中（ほかの軸に合わせた変更で、また合わせ直さないように）
  const syncing = useRef(false);

  // 表示の言語は、Rust の側から読み、メインウィンドウで切り替えたら合わせる
  useLang();
  useEffect(() => {
    void getLanguage().then(setLang);
    const unlisten = listen<string>("language-changed", (event) => isLang(event.payload) && setLang(event.payload));
    return () => void unlisten.then((off) => off());
  }, []);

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

  if (!figure) {
    return (
      <div className="ml-figure">
        <p className="ml-figure-empty">{figure === null ? tr(`図 ${id} はありません。`, `Figure ${id} does not exist.`) : tr("図を読み込んでいます…", "Loading the figure…")}</p>
      </div>
    );
  }

  const resetZoom = () => charts.current.forEach((u) => u.setData(u.data, true));

  // 同じ xlink のほかの軸の横軸を、この範囲に合わせる
  const syncX = (index: number, min: number, max: number) => {
    const group = figure.axes[index]?.xlink;
    if (group == null || syncing.current) return;
    syncing.current = true;
    figure.axes.forEach((other, j) => {
      const u = charts.current.get(j);
      if (j !== index && other.xlink === group && u && (u.scales.x.min !== min || u.scales.x.max !== max)) u.setScale("x", { min, max });
    });
    syncing.current = false;
  };
  const hasMarks = figure.axes.some((a) => a.marks.length > 0);

  const currentRanges = (): (AxesRange | undefined)[] =>
    figure.axes.map((_, i) => {
      const u = charts.current.get(i);
      const x = u?.scales.x;
      const y = u?.scales.y;
      if (x?.min == null || x.max == null || y?.min == null || y.max == null) return undefined;
      return { x: [x.min, x.max], y: [y.min, y.max] };
    });

  const exportImage = async (format: "png" | "svg") => {
    const path = await save({ defaultPath: `figure${id}.${format}`, filters: [{ name: format.toUpperCase(), extensions: [format] }] });
    if (!path) return;
    const area = document.querySelector(".ml-figure-grid");
    const width = Math.round(area?.clientWidth ?? 800);
    const height = Math.round(area?.clientHeight ?? 600);
    const image = figureToSvg(figure, currentRanges(), width, height, showMarks);
    try {
      const bytes = format === "svg" ? new TextEncoder().encode(image.svg) : new Uint8Array(await (await svgToPng(image, 2)).arrayBuffer());
      await writeBinaryFile(path, bytes);
      setMessage(tr(`保存しました: ${path}`, `Saved: ${path}`));
    } catch (error) {
      setMessage(tr(`保存できませんでした: ${String(error)}`, `Could not save: ${String(error)}`));
    }
  };

  return (
    <div className="ml-figure">
      <div className="ml-figure-toolbar">
        <span className="ml-figure-name">Figure {id}</span>
        <button type="button" onClick={resetZoom} title={tr("拡大・移動を戻す（ダブルクリックでも戻る）", "Reset zoom and pan (or double-click)")}>
          {tr("全体表示", "Reset view")}
        </button>
        {hasMarks && (
          <button
            type="button"
            aria-pressed={showMarks}
            onClick={() => setShowMarks((on) => !on)}
            title={tr("ステップ応答の特性値（最大値・立ち上がり時間・整定時間・定常値）の点を出す", "Show the step response characteristics (peak, rise time, settling time, final value)")}
          >
            {tr("特性値", "Characteristics")}
          </button>
        )}
        <button type="button" onClick={() => void exportImage("png")}>
          {tr("PNG で保存", "Save PNG")}
        </button>
        <button type="button" onClick={() => void exportImage("svg")}>
          {tr("SVG で保存", "Save SVG")}
        </button>
      </div>
      <div className="ml-figure-grid" style={{ gridTemplateRows: `repeat(${figure.rows}, 1fr)`, gridTemplateColumns: `repeat(${figure.cols}, 1fr)` }}>
        {figure.axes.map((axes, i) => (
          <div
            key={`${axes.position}`}
            className="ml-plot-cell"
            style={{ gridRow: Math.floor((axes.position - 1) / figure.cols) + 1, gridColumn: ((axes.position - 1) % figure.cols) + 1 }}
          >
            <Plot
              axes={axes}
              revision={figure.revision}
              showMarks={showMarks}
              onChart={(u) => (u ? charts.current.set(i, u) : charts.current.delete(i))}
              onReadout={setReadout}
              onXScale={(min, max) => syncX(i, min, max)}
            />
          </div>
        ))}
      </div>
      <div className="ml-figure-status">{message ??
          readout ??
          tr(
            "ドラッグで拡大、ホイールで拡大・縮小、中ボタンか Shift＋ドラッグで移動、ダブルクリックで戻す",
            "Drag to zoom, wheel to zoom in and out, middle button or Shift+drag to pan, double-click to reset",
          )}</div>
    </div>
  );
}

type PlotProps = {
  axes: Axes;
  revision: number;
  showMarks: boolean;
  onChart: (u: uPlot | undefined) => void;
  onReadout: (text: string | undefined) => void;
  // 横軸の範囲が変わった（拡大・移動・全体表示）
  onXScale: (min: number, max: number) => void;
};

function Plot({ axes, revision, showMarks, onChart, onReadout, onXScale }: PlotProps) {
  const ref = useRef<HTMLDivElement>(null);
  const chartRef = useRef<uPlot>(undefined);
  const latest = useRef({ onChart, onReadout, onXScale, showMarks });
  latest.current = { onChart, onReadout, onXScale, showMarks };

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const config = plotConfig(axes, element.clientWidth, element.clientHeight);
    const link: uPlot.Plugin = {
      hooks: {
        setScale: (u, key) => {
          const { min, max } = u.scales.x;
          if (key === "x" && min != null && max != null) latest.current.onXScale(min, max);
        },
      },
    };
    config.options.plugins = [interaction((text) => latest.current.onReadout(text)), marksPlugin(axes, () => latest.current.showMarks), link];
    const chart = new uPlot(config.options, config.data, element);
    chartRef.current = chart;
    latest.current.onChart(chart);
    // axis equal の範囲は描く領域の大きさで決まるので、大きさが決まってから求め直す
    if (axes.equal) chart.setData(chart.data, true);
    const observer = new ResizeObserver(() => {
      const resized = plotConfig(axes, element.clientWidth, element.clientHeight).options;
      chart.setSize({ width: resized.width, height: resized.height });
      if (axes.equal) chart.setData(chart.data, true);
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      latest.current.onChart(undefined);
      chartRef.current = undefined;
      chart.destroy();
    };
  }, [axes, revision]);

  // 特性値の点の出し入れは、描き直すだけ
  useEffect(() => chartRef.current?.redraw(false), [showMarks]);

  return <div className="ml-plot" ref={ref} />;
}

// 対数の軸は、値の常用対数の上で拡大・移動する
const toLinear = (u: uPlot, key: string, v: number) => (u.scales[key].distr === 3 ? Math.log10(v) : v);
const fromLinear = (u: uPlot, key: string, v: number) => (u.scales[key].distr === 3 ? 10 ** v : v);

function zoomScale(u: uPlot, key: "x" | "y", center: number, factor: number) {
  const scale = u.scales[key];
  if (scale.min == null || scale.max == null) return;
  const [min, max, c] = [scale.min, scale.max, center].map((v) => toLinear(u, key, v));
  u.setScale(key, { min: fromLinear(u, key, c - (c - min) * factor), max: fromLinear(u, key, c + (max - c) * factor) });
}

// ホイールでの拡大・縮小、中ボタン（か Shift＋左）のドラッグでの移動、カーソルの値の表示
function interaction(onReadout: (text: string | undefined) => void): uPlot.Plugin {
  return {
    hooks: {
      ready: (u) => {
        const over = u.over;
        over.addEventListener(
          "wheel",
          (event) => {
            event.preventDefault();
            const rect = over.getBoundingClientRect();
            const factor = event.deltaY < 0 ? 0.8 : 1.25;
            zoomScale(u, "x", u.posToVal(event.clientX - rect.left, "x"), factor);
            zoomScale(u, "y", u.posToVal(event.clientY - rect.top, "y"), factor);
          },
          { passive: false },
        );
        // uPlot の拡大のドラッグより先に受け取るため、親で捕まえる
        u.root.addEventListener(
          "mousedown",
          (event) => {
            if (!over.contains(event.target as Node) || !(event.button === 1 || (event.button === 0 && event.shiftKey))) return;
            event.preventDefault();
            event.stopPropagation();
            const start = { x: event.clientX, y: event.clientY };
            const from = { x: [u.scales.x.min!, u.scales.x.max!], y: [u.scales.y.min!, u.scales.y.max!] };
            const move = (e: MouseEvent) => {
              for (const key of ["x", "y"] as const) {
                const [min, max] = from[key].map((v) => toLinear(u, key, v));
                const pixels = key === "x" ? over.clientWidth : over.clientHeight;
                const delta = ((key === "x" ? start.x - e.clientX : e.clientY - start.y) / pixels) * (max - min);
                u.setScale(key, { min: fromLinear(u, key, min + delta), max: fromLinear(u, key, max + delta) });
              }
            };
            const up = () => {
              window.removeEventListener("mousemove", move);
              window.removeEventListener("mouseup", up);
            };
            window.addEventListener("mousemove", move);
            window.addEventListener("mouseup", up);
          },
          { capture: true },
        );
      },
      setCursor: (u) => {
        const { left, top } = u.cursor;
        if (left == null || top == null || left < 0 || top < 0) {
          onReadout(undefined);
          return;
        }
        onReadout(`x = ${formatTick(u.posToVal(left, "x"))}、y = ${formatTick(u.posToVal(top, "y"))}`);
      },
    },
  };
}
