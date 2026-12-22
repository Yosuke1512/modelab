// グラフの幅。応答パネルの幅に合わせる（スマホの画面では狭くなる）。
import { createContext } from "react";

export const DEFAULT_PLOT_WIDTH = 600;
// これより狭くすると目盛りが重なるので、狭い画面でもこの幅は確保する
export const MIN_PLOT_WIDTH = 280;

export const PlotWidthContext = createContext(DEFAULT_PLOT_WIDTH);
