// 不正な言語タグ（LANG=C の「C」）を、uPlot を読み込む前に差し替える。ほかの import より先に置く
import "./localeGuard";
import "@xyflow/react/dist/style.css";
import "uplot/dist/uPlot.min.css";
import "./diagram/styles.css";
import "./styles.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { FigureApp, figureIdFromHash } from "./figure/FigureApp";

// 図のウィンドウは同じページを #figure=<番号> で開く
const figureId = figureIdFromHash(window.location.hash);

createRoot(document.getElementById("root")!).render(
  <StrictMode>{figureId === undefined ? <App /> : <FigureApp id={figureId} />}</StrictMode>,
);
