# ブロック線図のエディタ（loop-canvas から写したもの）

[loop-canvas](https://github.com/Yosuke1512/loop-canvas) のコミット `7cebfe4` の `src/` から、図を編集するペイン（`ui/Editor.tsx`）とそれが使うファイル、テストを写したもの。フェーズ 0 で、Tauri の画面の上でエディタが動くかを確かめるために置いている。

- 写していないもの: `App.tsx`、`main.tsx`、作業フォルダの画面（`ui/panels/FileTree.tsx`、`ui/StartScreen.tsx`）、子の図のタブ（`ui/panels/EditorTabs.tsx`）、サブシステム（`core/subsystem.ts`）。`io/folder.ts` はエディタでは使わないが、`io/file.test.ts` が使うので写した
- 中身は写したときのまま変えていない。フェーズ 3 で、ブロックの式をワークスペースで評価する形に作り直す（仕様書 11 章）
- フェーズ 3 で変えたもの: 図のファイルの読み書きを Tauri に（`io/file.ts`）、保存の形式を version 2 に（`core/model/serialize.ts`。サンプル時間 `ts`、キーの順を固定）、ツールバーに連続時間・離散時間の切り替え（`ui/panels/Toolbar.tsx`）
