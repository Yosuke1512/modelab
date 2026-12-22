# フェーズ 2: 制御系

目標: **`G = tf(1, [1 2 1]); step(feedback(2*G, 1)); bode(G)` が動き、参照値と同じ値になる。**（仕様書 15 章）

## 進め方

| # | 段階 | 内容 | 仕様書 |
|---|---|---|---|
| 1 | 伝達関数の型 | `tf`（連続・離散、`tf('s')`）、表示、演算（+ − * / ^、feedback・series・parallel）、zpk、tfdata、読むだけの構造体、MAT への保存 | 9.1、8.3 |
| 2 | 解析 | pole、zero、dcgain、minreal、damp、isstable、residue、tf2ss、ss2tf | 9.2 |
| 3 | 周波数応答 | freqresp、bode、nyquist、margin、allmargin、bandwidth と、その図 | 9.2、9.3 |
| 4 | 時間応答 | step、impulse、ramp、lsim、stepinfo、pzmap と、その図 | 9.2、9.3 |
| 5 | 離散化 | c2d（zoh・foh・tustin・matched）、d2c | 9.2 |

## 決めたこと

- 伝達関数は 1 入力 1 出力で、係数は実数。係数は降べきに持ち、入力したままの形（約分しない、分母の先頭を 1 にしない）で持つ。MATLAB と同じ
- `stepinfo`・`allmargin` などの結果は、読むだけの構造体で返す（`S.RiseTime` のように読める。フィールドへの代入はできない）。仕様書 2.2 では構造体を持たないことにしていたが、結果を返すのに要るので、読むだけのものを足す。MAT ファイルの構造体も読むだけの構造体として読める
- 参照値は SciPy（`scipy.signal`）と NumPy で作る。python-control は入っていないので使わない（入れるには PyPI から取ってきて環境を変えるため）。scipy.signal にない余裕や特性値は、解析解か数値計算で作る
- 計算のしかたは loop-canvas で確かめたもの（`core/freq`）を Rust に移す: 周波数応答は直接代入、位相は隣の点との差が ±180° 以内になるようにつなぎ、始まりの周回は低い周波数での傾きから決める。時間応答は状態空間（可制御正準形）にして遷移行列で厳密に進める

## 進み具合

- [x] 1. 伝達関数の型（2026-12-23）
- [x] 2. 解析（2026-12-23）
- [ ] 3. 周波数応答
- [ ] 4. 時間応答
- [ ] 5. 離散化

## 段階 1・2 の結果

段階 1 と 2 は、どちらも伝達関数の型の上に乗る関数なので、まとめて作った。

- 値の型に、伝達関数（`tf`）と読むだけの構造体（`struct`）を足した（`value.rs`）。伝達関数は `crates/modelab-lang/src/control.rs`、多項式の計算は `polynomial.rs`（`roots`・`conv` などの組み込み関数と共通）
- 作る: `tf(num, den)`、`tf(num, den, Ts)`（`Ts = 0` は連続時間）、`tf('s')`、`tf('z', Ts)`、`tf(k)`、`zpk(z, p, k)`（根が共役の組でなければエラー）
- 取り出す: `G.num`・`G.den`・`G.Ts`（`Numerator`・`Denominator` でも）、`tfdata`、`isdt`・`isct`。`G(1)`・`G(1, 1)` は自分自身。フィールドへの代入はできない（tf で作り直す）
- 演算: `+ - * / \`、`.*` なども同じ、整数の `^`、単項の `-`。分母が同じなら分子どうしを足し、違えば通分する。約分はしない（MATLAB と同じ）。連続と離散、サンプル時間の違うもの、複素数、行列とはエラー
- 結合: `feedback(G, H)`（負帰還）・`feedback(G, H, +1)`、`series`、`parallel`。feedback は `G·dH / (dG·dH + nG·nH)` の形で、余分な因子を作らない
- 解析: `pole`、`[z, k] = zero`、`dcgain`（極が 0 なら Inf）、`isstable`（離散は単位円の内側）、`minreal`（許容誤差 √eps で極と零点を打ち消し、分母の先頭を 1 に）、`damp`（表と `[wn, zeta, p]`。離散の極は `log(z)/Ts` に写す）
- 部分分数展開 `residue`: 重根は相対 0.001 以内をまとめ、`(s−p)`, `(s−p)²`, … の順。SciPy の `residue` と同じ値
- 状態空間: `tf2ss`（可制御正準形。SciPy の `tf2ss` と同じ行列）、`ss2tf`（`det(sI − A + BC) − det(sI − A) + D·det(sI − A)` で求める）
- 表示: 分子と分母を 2 行に分け、`連続時間の伝達関数`・`サンプル時間: 0.1 秒 / 離散時間の伝達関数`・`静的なゲイン`。変数ブラウザの値の列は `2/(s^2+2s+3)` の 1 行、行列エディタでは disp と同じ形。`whos` の大きさは係数とサンプル時間の分
- 構造体の表示は `struct with fields:` の下に `名前: 値` を右そろえで並べる（MATLAB と同じ）
- MAT ファイル（仕様書 8.3）: 伝達関数は `num`・`den`・`Ts` を持つ構造体として書き、読み込むと伝達関数に戻す。1×1 の構造体は読むだけの構造体として読み書きする（入れ子も）。構造体の配列はこれまでどおり飛ばして警告。SciPy で両方向を確かめた（`validation/mat/`、資料を作り直した）
- テスト: `tests/control.rs`（6 件）、`tests/files.rs`（伝達関数・構造体の MAT）、`tests/examples.rs`（サンプル）
- サンプル: `examples/phase2/tf_basics.m`
- アプリでの確認（WSLg）: tf_basics.m、変数ブラウザの値の列と行列エディタの表示、式の形での演算、エラーの文面が動いた
