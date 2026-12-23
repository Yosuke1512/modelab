% PID 制御のループ（pid.mld）の伝達関数を、ワークスペースの変数で求める（フェーズ 3 の段階 1）
% 図の C ブロックの式は Kp + Ki/s + Kd*s、P ブロックは式がないので、変数 P を使う

Kp = 2; Ki = 1; Kd = 0.5;
P = tf(1, [1 2 1]);

% 記号の形（メイソンの公式）
diagtf('pid.mld', 'R', 'Y', 'symbolic')

% 数値の形（ブロックの値を代入して minreal で約分）
T = diagtf('pid.mld', 'R', 'Y')

% 偏差 E への伝達関数（ラベル付きの信号線も出力に選べる）
S = diagtf('pid.mld', 'R', 'E')

figure(1)
step(T)
stepinfo(T)

% Kp を変えて比べる
Kp = 5;
T5 = diagtf('pid.mld', 'R', 'Y');
figure(2)
step(T, 'b', T5, 'r--', 10)
