// saveas・exportgraphics で頼まれた図を画像にして、Rust に返す（ファイルに書くのは Rust の側）。
// 図のタブが開いていれば、そこで選んだ有効数字・特性値の点を使い、図が変わっていなければ見えている範囲で描く。

import { listen } from "@tauri-apps/api/event";
import { figureExported, type Figure, type FigureExportRequest } from "../backend";
import { svgToPng } from "../diagram/io/png";
import { settings } from "../settings";
import { figureToSvg, type AxesRange } from "./svgExport";
import { DEFAULT_DIGITS } from "./ticks";

// 大きさは、画面の大きさによらずいつも同じにする
const WIDTH = 800;
const HEIGHT = 600;
// CSS の 1 インチの画素数
const CSS_DPI = 96;

export type FigureViewState = { revision: number; showMarks: boolean; chosen?: ChosenDigits; ranges: () => (AxesRange | undefined)[] };
/** 図のツールバーで選んだ有効数字。digitsSet は、選んだときの figdigits の回数 */
export type ChosenDigits = { digits: number; digitsSet: number };

const views = new Map<number, FigureViewState>();

/** 開いている図のタブの様子を覚える。返り値で忘れる */
export function registerFigureView(id: number, view: FigureViewState): () => void {
  views.set(id, view);
  return () => {
    if (views.get(id) === view) views.delete(id);
  };
}

/** 目盛りの数値の有効数字。ツールバーと figdigits のうち後の方、どちらもなければ設定ファイルの値 */
export const figureDigits = (figure: Figure, chosen: ChosenDigits | undefined, fromSettings: number | null | undefined): number =>
  (chosen && chosen.digitsSet === figure.digitsSet ? chosen.digits : undefined) ?? figure.digits ?? fromSettings ?? DEFAULT_DIGITS;

export async function renderFigure({ figure, revision, format, resolution }: FigureExportRequest): Promise<Uint8Array> {
  const view = views.get(figure.id);
  const ranges = view?.revision === revision ? view.ranges() : [];
  const image = figureToSvg(figure, ranges, WIDTH, HEIGHT, view?.showMarks ?? false, figureDigits(figure, view?.chosen, settings().plot.digits));
  if (format === "svg") return new TextEncoder().encode(image.svg);
  return new Uint8Array(await (await svgToPng(image, resolution / CSS_DPI)).arrayBuffer());
}

/** 頼みを受け始める。返り値でやめる */
export function listenFigureExports(): () => void {
  const listening = listen<FigureExportRequest>("figure-export", ({ payload }) => {
    void renderFigure(payload).then(
      (bytes) => figureExported(payload.request, bytes, null),
      (error: unknown) => figureExported(payload.request, null, error instanceof Error ? error.message : String(error)),
    );
  });
  return () => void listening.then((off) => off());
}
