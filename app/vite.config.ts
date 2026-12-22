import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // Tauri のログを消さない
  clearScreen: false,
  // Tauri は開発サーバーを 1420 番で待つ（src-tauri/tauri.conf.json の devUrl）
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  // ブロック線図の展開に使う SymPy の Worker は、Pyodide を CDN から動的 import するので ES モジュールにする
  worker: { format: "es" },
});
