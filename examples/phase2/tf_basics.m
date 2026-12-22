% 伝達関数を作る・組み合わせる・調べる（フェーズ 2 の段階 1・2）

% 係数から作る
G = tf(1, [1 2 1])

% tf('s') を使って、式の形でも作れる
s = tf('s');
H = (s + 3) / (s^2 + 3*s + 2)

% 結合（ロードマップの例: 2G に単位負帰還をかける）
T = feedback(2*G, 1)
L = series(G, H);
P = parallel(G, 1);

% 解析
p = pole(T)
[z, k] = zero(H)
dc = dcgain(T)
stable = isstable(T)
damp(T)

% 約分は minreal で
M = minreal(tf([1 1], [1 3 2]))

% 部分分数展開と、状態空間（可制御正準形）との変換
[r, pr, kr] = residue([2 0 1], [1 2 1])
[A, B, C, D] = tf2ss(H)
[num, den] = ss2tf(A, B, C, D)

% 離散時間の伝達関数
z = tf('z', 0.1);
Gd = 0.5 / (z - 0.5)
pole(Gd)

% 伝達関数も MAT ファイルに保存・読み込みできる
save systems.mat G H T Gd
clear G H T Gd
load systems.mat
whos
