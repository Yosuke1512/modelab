# フェーズ 0: 技術検証

仕様書 15 章のフェーズ 0 で確かめること、作ったもの、結果をまとめる。

## 確かめること

| # | 内容 | 状態 |
|---|---|---|
| 1 | Rust のインタプリタ（式と行列）につないだコンソールで `A = [1 2; 3 4]; A*A` を実行し、変数ブラウザに出す | 確認済み（WSLg） |
| 2 | `plot` の命令で図のウィンドウを開き、uPlot で描く | 確認済み（WSLg）。hold on での重ね描き、別の図への円の描画も |
| 3 | loop-canvas のブロック線図のエディタを Tauri の画面に載せる | 確認済み（WSLg）。移動・結線、伝達関数のパネル、応答パネル |

## 作ったもの

### 言語（`crates/modelab-lang`）

- 字句解析: 行列の中の空白を要素の区切りにする（`[1 -2]` と `[1 - 2]` の区別）、`'` の転置と文字列の区別、コマンド形式（`format long`）、コメント（`%`、`%{ … %}`）、行の継続（`...`）
- 構文解析: MATLAB の優先順位（`-2^2` は -4、`2^3^2` は 64、`1:3+1` は 1:4）、添字と `end`、`[a, ~] = f(x)`
- 評価: 実数の行列、論理値、文字。暗黙の拡張、行列の積、`\`・`/`（LU 分解）、整数乗、添字の読み出し・代入（広げる）・削除
- 表示: format short / long、loose / compact、共通の倍率（`1.0e+03 *`）、空の行列の表示
- 組み込み関数: 行列を作る関数、初等関数、集計（sum、max など）、inv、det、disp、clc、clear、who、format、plot、figure、hold、title、xlabel、ylabel、close
- フェーズ 0 では持たないもの: 複素数、制御構文、関数の定義、関数ハンドル（使うと「フェーズ 1 で対応」と出す）

### アプリ（`app/`）

- インタプリタのスレッド（`src-tauri/src/engine.rs`）: ワークスペースを持つのはこのスレッドだけ。コマンドはキューで順に処理する。計算でパニックが起きても、アプリは落とさずエラーとして返す
- 図: plot で変わった図を、図ごとのウィンドウ（`figure-<番号>`）に開く・送る。ウィンドウを手で閉じたら、インタプリタからも図を消す
- 画面: 中央の上にブロック線図、下にコンソール、右に変数ブラウザ。図のウィンドウは同じページを `#figure=<番号>` で開く

## 結果（2026-12-23 時点）

### 確かめられたこと

- WSLg の窓（WebKitGTK 2.52）で、上の 3 つが動く
- 言語のテスト 35 件（MATLAB と同じ表示になるかを含む）が通る
- 画面のテスト 209 件（loop-canvas から写したテストと、図の設定のテスト）が、modelab の構成（Vite 8、TypeScript 7、Vitest 5）で通る
- `pnpm build` で本番用にビルドできる
- Tauri 側の Rust は、Windows 向け（`x86_64-pc-windows-msvc`）として型チェックと clippy が通る（`llvm-rc` を PATH に足して `cargo check -p modelab-app --target x86_64-pc-windows-msvc`）
- uPlot: x が増える順でない線（円など）は、時系列向けの描き方（mode 1）では描けない。点を並んだ順につなぐ描き方（mode 2）に切り替えれば描ける（uPlot の `paths.linear` が mode 2 に対応している）

### まだ確かめていないこと

- Windows（WebView2）での動作。Windows 向けのビルドは、クロスビルドか CI で確かめる

### 気づいたこと

- WSL で `LANG=C.UTF-8` のとき、WebKitGTK の `navigator.language` は `"C"` になる。uPlot は読み込んだ時点で `Intl.NumberFormat(navigator.language)` を作るので例外になり、画面の読み込みがすべて止まった。uPlot より先に読み込む `src/localeGuard.ts` で、不正な言語タグを差し替えて直した。Windows（WebView2）では起きないが、Linux で言語の設定がない環境に備えて残す
- WSLg では GPU を使えず、`libEGL warning` や `MESA: error: ZINK` が出る。描画はソフトウェアで行われ、動作には影響しない
- 本番用の JavaScript が 1 つで約 2 MB になる（MathJax の字形を含むため）。デスクトップアプリなので読み込みはローカルだが、フェーズ 3 でブロック線図の画面を分けて読み込むことを検討する
- loop-canvas のエディタは、保存・読込に File System Access API を使う。WebKitGTK にはないので、ダウンロードと `<input type="file">` に切り替わる。フェーズ 3 で Tauri のダイアログとファイルの読み書きに置き換える
