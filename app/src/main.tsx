// 不正な言語タグ（LANG=C の「C」）を、uPlot を読み込む前に差し替える。ほかの import より先に置く
import "./localeGuard";
import "@xyflow/react/dist/style.css";
import "uplot/dist/uPlot.min.css";
import "./diagram/styles.css";
import "./styles.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { setLanguage } from "./backend";
import { lang } from "./i18n";
import { startSettings } from "./settings";

// 表示の言語を、Rust の側（エラー・警告・help）に、ほかの依頼より先に伝える
void setLanguage(lang());
// 設定ファイルを読んでから描く（既定の色が一瞬出ないように）
await startSettings();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
