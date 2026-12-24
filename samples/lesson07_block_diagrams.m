%% 7. ブロック線図
% 図は、左の「現在のフォルダ」で .mld をダブルクリックするか、open で開く。
% 図の右の「伝達関数」に、入力から出力への伝達関数（メイソンの公式）が出る。
% 式のないブロックは、記号と同じ名前の変数（G、H など）を使う。値はコンソールかスクリプトで決める。

%% フィードバック（feedback.mld）
open feedback.mld
G = tf(10, [1 2 0]);         % 前向きの要素
H = tf(1, [0.1 1]);          % センサー（1 次遅れ）

% 記号の形: G / (1 + G H)
diagtf('feedback.mld', 'R', 'Y', 'symbolic')
% 数値の形: ブロックの値を代入して約分したもの
T = diagtf('feedback.mld', 'R', 'Y')
% 偏差 E への伝達関数（ラベル付きの信号線も出力に選べる）
S = diagtf('feedback.mld', 'R', 'E')
figure(1)
step(T)

%% 中身を別の図で設計したブロック（servo.mld の M の中身は motor.mld）
% M ブロックをダブルクリックすると、中身の図のタブが開く
Kp = 4; Km = 2; Tm = 0.5;    % C ブロックの式は Kp、motor.mld の G_m は Km/(Tm*s + 1)
M = diagtf('motor.mld', 'V', 'theta')
T_servo = diagtf('servo.mld', 'R', 'theta')
figure(2)
step(T_servo)
stepinfo(T_servo)
