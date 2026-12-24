%% 8. PID 制御（pid_control.mld、disturbance.mld）
% C ブロックの式は Kp + Ki/s + Kd*s。P ブロックは式がないので、変数 P（制御対象）を使う
open pid_control.mld
P = tf(1, [1 3 3 1]);        % 制御対象 1 / (s + 1)^3

%% P 制御、PI 制御、PID 制御を比べる
Kp = 1; Ki = 0; Kd = 0;
T_p = diagtf('pid_control.mld', 'R', 'Y');
Kp = 1; Ki = 0.5; Kd = 0;
T_pi = diagtf('pid_control.mld', 'R', 'Y');
Kp = 2.5; Ki = 1; Kd = 1.5;
T_pid = diagtf('pid_control.mld', 'R', 'Y');
figure(1)
step(T_p, 'b', T_pi, 'g', T_pid, 'r', 20)
legend('P', 'PI', 'PID')
% P 制御は定常偏差が残る（1 - Kp/(1 + Kp) = 0.5）。積分（Ki）を入れると 0 になる
fprintf('定常値: P %.3f、PI %.3f、PID %.3f\n', dcgain(T_p), dcgain(T_pi), dcgain(T_pid))

%% 特性値
stepinfo(T_pid)
% 図の右の「ボード線図・応答を表示」を押すと、Kp、Ki、Kd をスライドバーで変えながら応答を見られる

%% 外乱 D の影響（disturbance.mld）
% 外乱は制御対象の入力に加わる。積分があると、ステップ状の外乱の影響が最後には 0 になる
Kp = 1; Ki = 0; Kd = 0;
Td_p = diagtf('disturbance.mld', 'D', 'Y');
Kp = 2.5; Ki = 1; Kd = 1.5;
Td_pid = diagtf('disturbance.mld', 'D', 'Y');
figure(2)
step(Td_p, 'b', Td_pid, 'r', 20)
legend('P', 'PID')
title('外乱 D から出力 Y への応答')
fprintf('外乱の定常の影響: P %.3f、PID %.3f\n', dcgain(Td_p), dcgain(Td_pid))
