# フェーズ 2: 制御系

目標: **`G = tf(1, [1 2 1]); step(feedback(2*G, 1)); bode(G)` が動き、参照値と同じ値になる。**（仕様書 15 章）

> 2026-12-23 に 5 つの段階をすべて終えた。仕様書 9.2 の関数はすべてそろった。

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
- [x] 3. 周波数応答（2026-12-23）
- [x] 4. 時間応答（2026-12-23）
- [x] 5. 離散化（2026-12-23）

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

## 段階 3 の結果

- 計算は `crates/modelab-lang/src/freq.rs`、組み込み関数は `builtins/freq.rs`
- `freqresp`（`H = freqresp(G, w)`、`[H, w] = freqresp(G)`）、`evalfr`（複素数の点での値）
- `bode`: 戻り値を受けなければ 2×1 の図（ゲイン [dB] と位相 [deg]、横軸は対数）を描き、受ければ `[mag, phase, w]`（mag は比、phase は度）を返す。複数の系と線の書式（`bode(G1, 'r', G2, 'b--')`）、最後に周波数のベクトル。hold on で 2×1 の図があれば線を足す
- `nyquist`: ω < 0 の部分（共役）と ω > 0 の部分を切れ目（NaN）を挟んで 1 本の線にし、−1 に赤い + を付ける。表示範囲は loop-canvas と同じく、−1 と原点を含め、大きさが中央値の 3 倍を超える部分（積分器で無限遠へ伸びる部分）を切る。`[re, im, w] = nyquist(G)`
- `margin`: `[Gm, Pm, Wcg, Wcp]`（Gm は比、Pm は度）。交差が複数あれば、|log Gm| と |Pm| が最も小さいもの。なければ Inf と NaN。戻り値を受けなければ、タイトルに `Gm = 15.6 dB（1.41 rad/s）、Pm = 53.4°（0.446 rad/s）` と書いたボード線図に、0 dB と −180° の目安の線と、交差の周波数の縦の線を描く
- `allmargin`: `GainMargin`・`GMFrequency`・`PhaseMargin`・`PMFrequency`・`DelayMargin`・`DMFrequency`・`Stable` を持つ構造体。むだ時間余裕は秒（離散時間はサンプル数）、`Stable` は単位負帰還をかけた系の安定
- `bandwidth(G, dbdrop)`: ゲインが直流ゲインから dbdrop（既定 −3 dB）下がる最初の周波数。直流ゲインが 0 か無限大なら NaN、下がらなければ Inf
- 周波数の範囲（指定がないとき）: 極と零点の角周波数（離散時間は log(z)/Ts に写す）の 1 decade 外側まで。離散時間は π/Ts まで。1 decade あたり、ボード線図は 80 点、ナイキスト線図は 400 点
- 位相: 隣の点との差が ±180° 以内になるようにつなぐ。始まりの周回は、低い周波数での形 G ≈ c·s^k（離散時間は c·(z − 1)^k）から 90k°（c < 0 なら +180°）とし、最初の周波数より 3 decade 低い所からたどって決める
- 交差の周波数は、格子の上で探さずに多項式の根として求める（範囲の外の交差も見落とさない）。連続時間は |N(jω)|² − k²|D(jω)|² と Im N(jω)·conj D(jω) の ω の多項式、離散時間は x = cos ωTs のチェビシェフ多項式（虚部は sin θ を括り出して第 2 種）。根はニュートン法で磨き、極の上の点は除く
- 参照値: ボード線図は SciPy の `bode`。安定余裕と帯域幅は scipy.signal にないので、NumPy で 40 万点の格子と `brentq` を使って別に求めた値（交差が 3 つある系、離散時間で π/Ts でも交差する系を含む）と、1e-9 以内で合う
- テスト: `tests/control.rs`（`frequency_response`・`stability_margins`・`bandwidths`・`frequency_plots`）
- サンプル: `examples/phase2/frequency.m`
- アプリでの確認（WSLg）: frequency.m の 4 つの図（重ねたボード線図、margin、ナイキスト線図、離散時間）、hold on での重ね描き、図の拡大・移動が動いた
- 残り（図の画面の改善）: ボード線図の上下の図で横軸の拡大を連動させる、位相の目盛りを 45° 刻みにする、ナイキスト線図の縦横の比を 1:1 にする

## 段階 4 の結果

- 計算は `crates/modelab-lang/src/time.rs`、組み込み関数は `builtins/time.rs`。行列の指数関数は `linalg::expm` に移した（`expm` の組み込み関数と共通）
- `step`・`impulse`・`ramp`（独自）: 戻り値を受けなければ図を描き、受ければ `[y, t]` を返す。最後の数値はスカラーなら終わりの時刻、ベクトルなら時刻の列。複数の系と線の書式。離散時間の系は階段で描く。ランプ応答には入力 r(t) = t を点線で重ねる
- 連続時間: G(s)/s^k のインパルス応答 C e^{At} B を、可制御正準形と遷移行列 e^{Ah}（区間の長さごとに 1 回だけ求める）で厳密に進める。インパルス応答の直達項 D·δ(t) は含めない（MATLAB と同じ。仕様書 9.3 の「別に返す」はやめた）
- 離散時間: 状態空間の差分方程式をそのまま進める。インパルスは面積 1 のパルス（u[0] = 1/Ts。MATLAB と同じ）
- `lsim(G, u, t)`: 連続時間はサンプルの間の入力を直線でつなぎ（一次ホールド）、e^{Mh}（M は入力とその傾きを状態に加えた行列）で区間ごとに厳密に解く。離散時間は u をサンプルの列として使う（t は Ts おき）。図には入力を点線で重ねる
- 時間の範囲（指定がないとき）: 安定なら最も遅い極の時定数の 6 倍、不安定なら 5/(最も大きい実部)、虚軸の上の極は 5 周期、原点の極だけなら 10 秒。切りのよい数（1、1.5、2、3、4、5、6、8 × 10^k）に切り上げる。点の数は最も速い極の周期あたり 40 点（1000〜20000 点）
- `stepinfo`: MATLAB と同じフィールド（`RiseTime`・`TransientTime`・`SettlingTime`・`SettlingMin`・`SettlingMax`・`Overshoot`・`Undershoot`・`Peak`・`PeakTime`）の構造体。オプション `SettlingTimeThreshold`・`RiseTimeLimits`。`stepinfo(y, t)`・`stepinfo(y, t, yfinal)` でデータからも求める。不安定な系はすべて NaN。最も遅い極の時定数の 25 倍の長さを 20000〜200000 点で計算し、見つけた時刻のまわり（格子の間隔の ±1 倍）を 200 等分して計算し直して磨く（解析解と 1e-11 ほどで合う）
- `pzmap`: 極は ×、零点は ○ で、系ごとに同じ色。離散時間の系があれば単位円を点線で。縦と横の幅をそろえた表示範囲。`[p, z] = pzmap(G)`
- 1 つの軸に描く図（時間応答・ナイキスト線図・極と零点）は、今の軸に描く（`subplot` の中でもよい）。ボード線図の図の上に描くときだけ、図全体を描き直す
- 画面: 印の形（`o` `+` `*` `.` `x` `s` `d` `^` `v` `>` `<` `p` `h`）を描き分ける（`app/src/figure/markers.ts`。画面と SVG で同じ形。`.` だけ塗りつぶし、ほかは輪郭だけ）。色に `#RRGGBB` も使える（系ごとに色をそろえるため。言語からは 1 文字の名前だけ）
- 参照値: `step`・`impulse`・`lsim`（一次ホールド）・離散時間の `dstep` は SciPy。`stepinfo` は residue で求めた解析解と brentq
- テスト: `tests/control.rs`（`time_response`・`step_characteristics`・`time_plots`）、`plotConfig.test.ts`（印の形と色）
- サンプル: `examples/phase2/time.m`（ロードマップの目標 `G = tf(1, [1 2 1]); step(feedback(2*G, 1)); bode(G)` を含む）
- アプリでの確認（WSLg）: time.m の 6 つの図、stepinfo の構造体、印の形と SVG の保存が動いた
- WSLg の Wayland では、窓が 1〜2 分で勝手に閉じることがあった（終了コード 0、ログにエラーなし）。`GDK_BACKEND=x11` で X11（XWayland）にすると閉じなかったので、README に書いた

## 段階 5 の結果

- 計算は `crates/modelab-lang/src/discretize.rs`、組み込み関数は `builtins/control.rs`。結果の分母は先頭を 1 にする（MATLAB と同じ）
- `c2d(G, Ts, method)`: `'zoh'`（既定）、`'foh'`、`'tustin'`、`'prewarp'`（`c2d(G, Ts, 'prewarp', wc)`）、`'matched'`
  - zoh・foh: 可制御正準形にして、e^{[[A, B], [0, 0]]Ts}（foh は入力の傾きも加えた行列）から Φ と Γ を求め、ss2tf で伝達関数に戻す（SciPy の `cont2discrete` と同じ形）
  - tustin・prewarp: s = k(z − 1)/(z + 1)（k = 2/Ts、prewarp なら ω/tan(ωTs/2)）を多項式のまま代入する。prewarp の角周波数は 0 < ω < π/Ts
  - matched: z = e^{sTs}。無限遠の零点（相対次数ぶん）は、1 つを残して z = −1 に置く。直流ゲインをそろえる（原点に極か零点があれば、ほかの実数の点で）
- `d2c(Gd, method)`: `'zoh'`（既定）、`'tustin'`、`'prewarp'`、`'matched'`
  - zoh: 極を s = log(z)/Ts に写して分母を決め、c2d(zoh) が分子について線形なことを使って、分子を連立方程式で求める。行列の対数を使わないので、z = 1 の極（積分器）も扱える。z = 0 や負の実軸の上の極は写せないのでエラー
  - tustin・prewarp: z = (k + s)/(k − s) を代入する
  - matched: 極と零点を s = log(z)/Ts に写す。z = −1 の零点は無限遠の零点として捨てる
- 言語: フィールドの後ろに添字を付けられるようにした（`G.num(end)`、`S.GainMargin(1)`）。フィールドへの代入は、添字つきでもエラー
- 参照値: zoh・foh・tustin は SciPy の `cont2discrete`（1e-14 以内）。prewarp はその角周波数で周波数応答が一致すること、matched は極・零点・直流ゲイン、d2c は c2d との往復で確かめる
- テスト: `tests/control.rs`（`discretization`）
- サンプル: `examples/phase2/discrete.m`
- アプリでの確認（WSLg、X11）: discrete.m の離散化の表示と 2 つの図、フィールドの添字が動いた
