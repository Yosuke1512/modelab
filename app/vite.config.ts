import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // Tauri のログを消さない
  clearScreen: false,
  // チュートリアル（docs/tutorial.md）は app/ の外にあるので、fs.allow で読めるようにする。
  // Tauri は開発サーバーを 1420 番で待つ（src-tauri/tauri.conf.json の devUrl）
  server: { port: 1420, strictPort: true, fs: { allow: [".."] }, watch: { ignored: ["**/src-tauri/**"] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  // テストは日本語の表示で確かめる
  test: { setupFiles: ["src/testSetup.ts"] },
});
