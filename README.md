# modelab

MATLAB 寄りの文法の数値計算言語と、制御系の解析の関数、ブロック線図のエディタを 1 つにまとめた Windows デスクトップアプリ。

> フェーズ 4（仕上げと配布）まで終えたところ。仕様は [docs/spec.md](docs/spec.md)、各フェーズの記録は [docs/phase0.md](docs/phase0.md)〜[docs/phase4.md](docs/phase4.md)。

表示の言語は日本語と英語（画面の右上で切り替える）。画面の文字、言語のエラー・警告、`help` の説明が切り替わる。

使い方は [チュートリアル](docs/tutorial.md)。授業のサンプル（[samples/](samples/README.txt)）は、アプリの「授業のサンプルを開く」で開ける。

## インストール（Windows 10・11）

1. [Releases](https://github.com/Yosuke1512/modelab/releases) から `modelab_<版>_x64-setup.exe` をダウンロードして実行する。
   管理者権限は要らない（ユーザーごとに `%LOCALAPPDATA%\modelab` に入る）。インストーラーは、Windows の言語が日本語なら日本語で出る
2. 署名をしていないので、初めて実行すると SmartScreen の「Windows によって PC が保護されました」が出る。「詳細情報」→「実行」で進める
3. スタートメニューの modelab から起動する。`.mld`（ブロック線図）のファイルは、ダブルクリックで modelab で開く（起動しているときは、そのウィンドウで開く）
4. 消すときは、Windows の「設定」→「アプリ」→「インストールされているアプリ」の modelab から

画面は Microsoft Edge WebView2 で描く。Windows 11 と、更新している Windows 10 には入っている（なければ、インストーラーがダウンロードして入れる）。

## ライセンス

MIT と Apache-2.0 のデュアルライセンス（[LICENSE-MIT](LICENSE-MIT)、[LICENSE-APACHE](LICENSE-APACHE)）。どちらか好きな方の条件で使える。

アプリに入っているライブラリのライセンスの一覧は [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt)（インストールしたフォルダにも入る）。
依存を変えたら作り直す（作り直し忘れは画面のテストで分かる）:

```sh
cargo install --locked cargo-about --features cli   # 初回だけ
node scripts/third-party-licenses.mjs
```

## 構成

| 場所 | 内容 |
|---|---|
| `crates/modelab-lang/` | 言語（字句解析・構文解析・評価・値の型・組み込み関数）。画面に依存しない Rust のライブラリ。`help` の説明は `src/help/ja.txt`・`en.txt` |
| `app/src-tauri/` | Tauri のアプリ本体。インタプリタのスレッドと、画面からのコマンドをつなぐ |
| `app/src/` | 画面（React + TypeScript）。コンソール、スクリプトエディタ、現在のフォルダ、変数ブラウザと行列エディタ、図のウィンドウ |
| `app/src/diagram/` | ブロック線図のエディタ（loop-canvas から写したもの） |
| `samples/` | 授業のサンプル（スクリプトと図）。インストーラーに入れる |
| `examples/` | 開発の確かめ用のサンプル（フェーズごと） |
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

## Windows 版を作る

中身は Linux 版と同じソース。作り方は 2 つある。

**WSL でクロスビルドする（実行ファイルだけ。手元ですばやく確かめる）。** Windows の側には何も入れない。
`cargo-xwin` が、Microsoft の MSVC の C ランタイムと Windows SDK を、Microsoft のライセンスに同意した形で `~/.cache/cargo-xwin` にダウンロードする（初回だけ）。

```sh
cargo install --locked cargo-xwin
# コンパイラーとリンカー（clang-18 と、Rust に付いてくる rust-lld を、その名前で呼べるようにする）
ln -s /usr/lib/llvm-18/bin/clang ~/.local/bin/clang-cl
ln -s /usr/lib/llvm-18/bin/llvm-rc ~/.local/bin/llvm-rc
ln -s /usr/lib/llvm-18/bin/llvm-lib ~/.local/bin/llvm-lib
ln -s /usr/lib/llvm-18/bin/llvm-ar ~/.local/bin/llvm-ar
ln -s "$(find ~/.rustup/toolchains -path '*x86_64-unknown-linux-gnu/bin/rust-lld' | head -1)" ~/.local/bin/lld-link

scripts/build-windows.sh               # C:\Users\<名前>\dev\modelab\modelab.exe ができる
scripts/build-windows.sh --installer   # NSIS のインストーラー（modelab_<版>_x64-setup.exe）も作る
```

インストーラーを作るには `makensis` が要る（`sudo apt install nsis`）。

C ランタイムは実行ファイルに入れ込む（`.cargo/config.toml`。Visual C++ の再頒布パッケージが入っていない PC でも起動する）。
署名はしていないので、初めて実行すると SmartScreen の警告が出る（「詳細情報」→「実行」）。

**GitHub Actions で作る（配るインストーラーと、Windows でのテスト）。** `.github/workflows/windows.yml`。
`v` で始まるタグを push したときと、Actions の画面から手で動かしたときに、Windows のマシンでテストとビルドをして、
実行ファイルと NSIS のインストーラーを Artifacts に置く。タグのときは、インストーラーを付けたリリースの下書きも作る
（GitHub の画面で中身を確かめてから公開する）。

インストーラーの設定は `app/src-tauri/tauri.windows.conf.json`（NSIS・ユーザー単位・英語と日本語）と、
`tauri.conf.json` の `bundle`（`.mld` の関連付けなど）。

## テスト

```sh
cargo test               # 言語（crates/）
cd app && pnpm test      # 画面（Vitest）
cd app && pnpm typecheck
```

`cargo test` と `cargo build` は、既定では `crates/` だけをビルドする（`app/src-tauri` はシステムのライブラリが要るため、`pnpm tauri dev` でビルドする）。
