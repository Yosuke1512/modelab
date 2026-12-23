# modelab

MATLAB 寄りの文法の数値計算言語と、制御系の解析の関数、ブロック線図のエディタを 1 つにまとめた Windows デスクトップアプリ。

> 開発中（フェーズ 2: 制御系を終えたところ）。仕様は [docs/spec.md](docs/spec.md)、各フェーズの記録は [docs/phase0.md](docs/phase0.md)・[docs/phase1.md](docs/phase1.md)・[docs/phase2.md](docs/phase2.md)。

## 構成

| 場所 | 内容 |
|---|---|
| `crates/modelab-lang/` | 言語（字句解析・構文解析・評価・値の型・組み込み関数）。画面に依存しない Rust のライブラリ |
| `app/src-tauri/` | Tauri のアプリ本体。インタプリタのスレッドと、画面からのコマンドをつなぐ |
| `app/src/` | 画面（React + TypeScript）。コンソール、スクリプトエディタ、現在のフォルダ、変数ブラウザと行列エディタ、図のウィンドウ |
| `app/src/diagram/` | ブロック線図のエディタ（loop-canvas から写したもの） |
| `examples/` | サンプルのスクリプトとデータ（`examples/phase1/`） |
| `validation/` | 参照値を作るスクリプト（MAT ファイルを SciPy で作る・読む） |
| `docs/` | 仕様書と設計メモ |

## 開発環境（WSL2 の Ubuntu 24.04）

開発中は WSL で Linux 版としてビルドし、WSLg で Windows のデスクトップに窓を出す。

最初に一度、Tauri が使うシステムのライブラリを入れる。

```sh
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

アプリを起動する。

```sh
cd app
pnpm install
pnpm tauri dev
```

窓が真っ白なままのときは、WebKitGTK の描画の方式を変えて起動する。

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri dev
```

WSLg で窓が勝手に閉じるときは、Wayland ではなく X11（XWayland）で起動する（GTK は `WAYLAND_DISPLAY` があると Wayland を使う）。

```sh
GDK_BACKEND=x11 pnpm tauri dev
```

## テスト

```sh
cargo test               # 言語（crates/）
cd app && pnpm test      # 画面（Vitest）
cd app && pnpm typecheck
```

`cargo test` と `cargo build` は、既定では `crates/` だけをビルドする（`app/src-tauri` はシステムのライブラリが要るため、`pnpm tauri dev` でビルドする）。
