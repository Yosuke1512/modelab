# フェーズ 1: 言語とデスクトップ

目標: **教科書の数値計算のスクリプト（for ループで計算してグラフに描くなど）がそのまま動く。**（仕様書 15 章）

> 2026-12-23 に 5 つの段階をすべて終えた。

言語が土台なので、言語を先に作り、その上に画面・ファイルの入出力・グラフを載せる。

## 進め方

| # | 段階 | 内容 | 仕様書 |
|---|---|---|---|
| 1 | 言語の核 | 制御構文（if / for / while / switch / try）、関数（関数ファイル・ローカル関数・無名関数・関数ハンドル）、スクリプトの実行、名前の探し方（現在のフォルダ・検索パス）、中断、エラーの場所と呼び出しの経路、組み込み関数の拡充（fprintf・sprintf・文字列・行列の操作など） | 5 章 |
| 2 | 複素数と線形代数 | 複素数の行列、faer による固有値分解などの線形代数、多項式、fzero・fminsearch・integral | 5.2、5.10 |
| 3 | 画面 | コンソール（出力を逐次表示、Ctrl+C、補完）、スクリプトエディタ（CodeMirror）、現在のフォルダ、文書のタブ、行列エディタ | 4、6、7、8 章 |
| 4 | ファイルの入出力 | save / load（MAT v5）、readmatrix / writematrix | 8.3 |
| 5 | グラフ | subplot、片対数・両対数、stem、stairs、legend、grid、axis、PNG / SVG の書き出し、drawnow・pause での描き直し | 10 章 |

## 決めたこと

- 組み込み関数は、フェーズ 1 では `modelab-lang` の中の `builtins/` に置く（仕様書 3.3 の `modelab-builtins` には分けない）。関数ハンドルを受ける組み込み関数（arrayfun、fzero など）がインタプリタを呼び返すので、同じクレートにあるほうが作りやすい。クレートを分けるのは、組み込み関数が増えてビルドが遅くなったときに考える
- 値は `Arc` で持ち、変数を読むたびに行列を複製しない。添字での代入は、ほかから参照されていなければその場で書き換える
- エラーを `try` で受けたときの値（`catch err`）は、`err.message` と `err.identifier` だけを読める（構造体は持たないが、MATLAB のコードでよく使うため）

## 進み具合

- [x] 1. 言語の核（2026-12-23）
- [x] 2. 複素数と線形代数（2026-12-23）
- [x] 3. 画面（2026-12-23）
- [x] 4. ファイルの入出力（2026-12-23）
- [x] 5. グラフ（2026-12-23）

## 段階 1 の結果

- 制御構文: if / elseif / else、for（範囲は行列を作らずに数える。行列は列ごと）、while、break、continue、switch（数値と文字列、`case {…}`）、try / catch（`err.message`、`err.identifier`）、return
- 関数: 関数ファイル（end は省略可）、関数ファイルとスクリプトのローカル関数、複数の戻り値、`~` の引数と出力、nargin・nargout、再帰（500 段まで。スタックは足りなければ広げる）
- 無名関数（作ったときの変数の値を写す）、関数ハンドル（`@sin`、ローカル関数へのハンドル）、feval、arrayfun、func2str、str2func
- スクリプト: 名前で呼ぶと、呼んだワークスペースで実行する。`run('file.m')`
- 名前の探し方: 変数 → ローカル関数 → 現在のフォルダ → 検索パス（addpath）→ 組み込み関数。読んだファイルは覚えておき、入力のたびに更新日時を確かめる。`clear functions` で忘れる
- エラー: ファイル・行・関数と、呼び出しの経路。`error('id:x', '書式', …)`、warning、rethrow、lasterr
- 中断: 文ごと・ループの 1 回ごと・pause の間に、止める合図を確かめる。中断は try では受けない
- 組み込み関数を種類ごとのファイルに分けた（`builtins/`）。sprintf・fprintf（C の printf と同じ書式、要素を使い切るまで繰り返す）、num2str、mat2str、文字列の関数、sort・find・unique・cumsum・magic などの行列の関数、cd・pwd・ls・addpath・run、tic・toc・pause
- 性能（リリースビルド）: `for k = 1:1e6, s = s + k; end` が 0.15 秒（目標 1 秒以内）。`v(k) = sin(k) * 2` を 1e5 回で 0.07 秒（添字への代入は、ほかから参照されていなければその場で書き換える）
- アプリ: 起動したときの現在のフォルダはホームフォルダ。コンソールに停止ボタンと Ctrl+C での中断、エラーの場所と呼び出しの経路の表示
- アプリでの確認（WSLg）: `examples/phase1/` のスクリプトと関数（fib、stats、fact、grade、use_check）、制御構文、無名関数、try / catch、中断、ファイルを保存し直したときの読み直しが動いた。同じ内容を `tests/examples.rs` でも確かめている

### 段階 1 で入れなかったもの

- strsplit（セル配列を返すので入れない）、input（キーの入力を待つ。画面と合わせて考える）、キーの入力を待つ pause

## 段階 2 の結果

- 複素数: 値に虚部を持たせた（虚部がすべて 0 なら実数に戻す）。`2i`・`1.5j` の数値、`'`（共役転置）と `.'`（転置）の区別、四則演算・累乗・行列の積と `\`、比較（`==` は実部と虚部、`<` などは実部だけ。MATLAB と同じ）、添字での読み出し・代入、連結
- 表示: `3.0000 + 4.0000i` の形（行列は列ごとに桁をそろえ、大きさのそろわない値は共通の倍率でくくる）。変数ブラウザでは `1+2i`
- 初等関数: `sqrt(-1)`、`log(-1)`、`(-8)^(1/3)` などは複素数を返す。`asin(2)`・`acos(2)` は MATLAB と同じ側の値。real、imag、conj、angle、complex、abs（絶対値）
- 複素数に対応していない組み込み関数に複素数を渡すとエラーにする（虚部を黙って捨てないように。対応する関数は `builtins/mod.rs` の `ACCEPTS_COMPLEX`）
- 線形代数（faer 0.24）: eig（`[V, D] = eig(A)`。対称行列の固有値は小さい順）、svd、rank、norm（1・2・Inf・'fro'）、null、pinv、lu、qr（全サイズと 'econ'）、chol、expm（6 次のパデ近似とスケーリング・2 乗）、det・inv の複素数、正方でない行列の `\`（最小二乗解）。大きな行列の積も faer で計算する
- 多項式: roots（コンパニオン行列の固有値）、poly（根から、正方行列なら特性多項式）、polyval、conv、deconv、polyfit、polyder（積と商も）、polyint
- 数値計算: fzero（ブレント法。初期値から区間を広げて探す）、fminsearch（MATLAB と同じネルダー–ミード法と終了条件）、integral（15 点のガウス–クロンロッド則の適応型。無限区間、複素数の値、'RelTol'・'AbsTol'）
- 性能（リリースビルド）: 1e6 回のループが 0.20 秒、1000×1000 の行列の積が 0.08 秒（目標 0.2 秒以内）
- サンプル: `examples/phase1/numerics.m`（`tests/examples.rs` でも確かめる）
- アプリでの確認（WSLg）: numerics.m、複素数の表示と演算、eig・roots・rank・qr、fzero・integral・fminsearch、複素数を渡せない関数と integral のエラーの案内が動いた

### 段階 2 で入れなかったもの

- residue（部分分数展開。重根の扱いと合わせて、フェーズ 2 の制御系の関数と一緒に作る）
- fzero・fminsearch のオプション（optimset は構造体を返すので使えない）
- sprintf・fprintf に複素数を渡すこと（real・imag で分けて渡す）
- 対称でない行列の eig の固有値の並びは、MATLAB（LAPACK）と同じとは限らない

## 段階 3 の結果

- 画面の並び: 左に現在のフォルダ、中央の上に文書のタブ、中央の下にコンソール、右に変数ブラウザ（仕様書 4.1）。ペインの境はドラッグで動かせ、大きさはアプリを閉じても残る
- コンソール: 実行中の出力を 50 ミリ秒ごとに少しずつ出す（Channel で順番の番号つきで送り、結果より後に届いたかたまりも正しい順に並べる）。Tab で変数・関数・ファイルの名前を補う（候補が複数なら共通の部分まで補って並べる）。エラーの「場所」「呼び出し元」のファイル名を押すと、エディタでその行を開く。エディタからの実行は順番に実行する
- スクリプトエディタ（CodeMirror 6）: Octave の定義で色分け、括弧の対応、自動の字下げ（if などの後は 1 段深く、end などは 1 段浅く）、%% の区切り線、Ctrl+/ でコメントの切り替え、Ctrl+I で字下げの調整、Ctrl+S で保存（構文の誤りに印を付ける）、F5 で保存して実行（現在のフォルダのファイルは名前で、ほかは run で）、F9 で選んだ範囲（なければカーソルの行）を実行、Ctrl+Enter でセクションを実行。外で書き換えられたら、表示したときとウィンドウに戻ったときに読み込み直すか聞く。Shift_JIS のファイルは判定して読み、保存するときに UTF-8 にするか聞く
- 現在のフォルダ: 一覧（フォルダが先）、ダブルクリックでフォルダへ移動・スクリプトを開く、↑ で上のフォルダへ、右クリックで新しいスクリプト・新しいフォルダ・名前の変更・ごみ箱に入れる。コマンドを実行したときとウィンドウに戻ったときに読み直す
- 変数ブラウザ: ダブルクリックで行列エディタ、右クリックで名前の変更・複製・グラフに描く・削除（コンソールでコマンドとして実行し、何をしたかを残す）
- 行列エディタ: 見えている部分だけを読んで描く（大きな行列でも軽い）。セルをダブルクリックか Enter で直す（数式や複素数も書ける）、打ち始めると上書き、矢印で移動、Shift で範囲を選ぶ、Ctrl+C でタブ区切りの文字に、Ctrl+V で Excel などから貼り付け、最後の行と列の外に書くと広がる。文字列や関数ハンドルは文字で見せる
- 言語: 出力を少しずつ送る仕組み（`set_output_sink`。文ごと・pause の間にも送る）、補完の候補（`completions`）、構文の確かめ（`check_syntax`）、Shift_JIS のファイルの読み込み（`decode_text`。スクリプトの実行でも使う）
- アプリでの確認（WSLg）: 画面の並びと仕切り、現在のフォルダ、エディタ（色分け・保存・構文の誤りの印・字下げ・F5・F9・セクションの実行）、エラーの場所から行を開く、補完、出力の逐次表示、行列エディタ（直す・広げる・コピー）、変数の右クリックのメニュー、ファイルの操作、ほかのアプリでの変更の検知が動いた
- アプリのコマンド: ファイルの一覧・読み書き（一時ファイルに書いてから置き換える）・更新日時・作成・名前の変更・ごみ箱（trash クレート。説明に Unmaintained とあるが、代わりがないので使う）、補完、変数の一部、現在のフォルダ

### 気づいたこと

- 言語に stacker を入れたので、WSL から Windows 向けにコンパイルして確かめることはできなくなった（stacker の C のコードが Windows SDK の windows.h を使う）。Windows の実機か、SDK を用意する cargo-xwin で確かめる

## 段階 4 の結果

- MAT ファイル（`matfile.rs`）: 書くときは圧縮しない v5（MATLAB の `load` と SciPy の `loadmat` で読める）。読むときは v5 と、MATLAB の既定（v7）の zlib で圧縮した形式。数値（整数型・single も double にする）・論理値・文字・複素数の 2 次元の行列を読み、構造体・セル配列・疎行列・オブジェクトは知らせて飛ばす。ビッグエンディアンにも対応。v7.3（HDF5）は「save(…, '-v7') で保存し直して」と知らせる
- save: `save`（matlab.mat）、`save file`、`save file A B`、`save(file, 'A')`、`-append`、`-ascii`（`-double`）。関数ハンドルなどは知らせて飛ばす。一時ファイルに書いてから置き換える
- load: `load`、`load file`、`load file A B`。MAT でないファイルは数値の表を、ファイル名の変数に読む（`load data.txt` → `data`）。`S = load(…)`（構造体を返す形）は使えない
- 表: readmatrix（区切りはタブ・カンマ・セミコロン・空白から探す、見出しの行は飛ばす、読めない値は NaN、'Delimiter'・'NumHeaderLines'）、writematrix（f64 を損なわない最短の表記、複素数は 1+2i、'Delimiter'）、csvread・csvwrite・dlmread・dlmwrite（古い教科書の書き方）
- ファイル番号: fopen（'r'・'w'・'a'。開けなければ -1）、fclose、fprintf(fid, …)、fgetl、fgets、feof
- exist はファイル（2）とフォルダ（7）も調べる
- 確かめ方: SciPy で作った MAT ファイル（圧縮あり・なし、構造体・セル配列入り）を読むテスト（`tests/fixtures`、作り方は `validation/mat/make_fixtures.py`）と、modelab が書いた MAT ファイルを SciPy で読む確認（`validation/mat/check_written.py`）。文字を miUINT16 で書くと SciPy が日本語を読めなかったので、SciPy と同じ miUTF8 で書くようにした
- アプリ: 現在のフォルダで MAT をダブルクリックすると load、CSV・TXT は右クリックで「変数に読み込む（readmatrix）」、変数の右クリックで「MAT に保存…」。どれもコンソールでコマンドとして実行する
- サンプル: `examples/phase1/io_demo.m` と `measurements.csv`（`tests/examples.rs` でも確かめる）
- アプリでの確認（WSLg）: io_demo、MAT のダブルクリックでの読み込み、CSV の「変数に読み込む」、変数の「MAT に保存…」が動いた

### 段階 4 で入れなかったもの

- 伝達関数の MAT への保存（フェーズ 2 で、伝達関数の型と一緒に）
- MAT ファイルを圧縮して書く（v7 の形式で書く）こと。読むのは圧縮したものも読める
- 入出力は、仕様書 3.3 の `mlab-io` には分けず、`modelab-lang` に置いた（組み込み関数と同じ理由）

## 段階 5 の結果

- 図のデータ: 1 つの図を subplot で rows×cols に分け、位置ごとに軸（Axes）を持つ。軸ごとに題名・軸の名前・線・hold・対数の目盛り・グリッド・凡例・表示の範囲を持つ。線は折れ線・stem・stairs の 3 種類
- 組み込み関数: plot、semilogx、semilogy、loglog、stem、stairs（hold off なら軸の書式を決め直す）、subplot（subplot(2, 1, 1) と subplot(211)）、hold、title・xlabel・ylabel、legend（文字・show・off、'Location' などは無視）、grid、axis（[xmin xmax ymin ymax]・auto・tight。equal などはまだ使えないと知らせる）、xlim・ylim（範囲・'auto'・今の範囲を返す）、clf、close、gcf、drawnow
- 実行中の描き直し: drawnow と pause で、たまった図の変化を図のウィンドウに送る（`set_figure_sink`）。アニメーションに使える
- 図のウィンドウ: subplot の格子に軸を並べる。対数の軸（0 以下は描かない）、stem（自前の描き方）、stairs、グリッド、凡例、固定の範囲。ドラッグで拡大、ダブルクリックか「全体表示」で戻す、ホイールで拡大・縮小、中ボタンか Shift＋ドラッグで移動（対数の軸は対数の上で）、カーソルの位置の値を下に出す
- 保存: 「SVG で保存」は図のデータから SVG を描く（今見えている範囲・白地。目盛りの計算は loop-canvas のものを使う）。「PNG で保存」はその SVG を 2 倍の解像度で画像にする。保存先はダイアログで選ぶ（tauri-plugin-dialog）
- サンプル: `examples/phase1/plots.m`（`tests/examples.rs` でも確かめる）
- アプリでの確認（WSLg）: plots.m（subplot・片対数・stem・stairs・凡例・アニメーション）、拡大・縮小・移動・値の表示、SVG・PNG の保存が動いた
- Tauri の版: tauri 2.13 は Rust 1.92 より新しい Rust を求めるので、Rust 側は tauri 2.12.7・tauri-plugin-dialog 2.8.4 になる。npm 側（@tauri-apps/api 2.12、@tauri-apps/plugin-dialog 2.8）をこれに合わせた。Rust を更新したら、両方を新しい版にそろえる

### 段階 5 で入れなかったもの

- 印の形は丸だけ（'x'・'+'・'s' なども丸で描く）
- axis equal・axis square、文字の TeX（'\omega' など）、凡例の位置の指定
- 図の保存を言語から行う saveas・print・exportgraphics（描くのが画面側なので、フェーズ 2 以降で考える。saveas と exportgraphics は 2026-12-25 に足した）
