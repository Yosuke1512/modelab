%% 6. 定常偏差
% 単位負帰還で、偏差 E = R - Y の R からの伝達関数は 1 / (1 + L)

%% 0 型（積分なし）: ステップ入力に偏差が残る
L0 = tf(2, [1 3 2]);           % 2 / ((s + 1)(s + 2))
T0 = feedback(L0, 1);
% 位置偏差定数 Kp = L0(0) = 1 なので、偏差は 1 / (1 + Kp) = 0.5
Kp = dcgain(L0)
e_step = 1 - dcgain(T0)
figure(1)
step(T0)

%% 1 型（積分 1 つ）: ステップ入力の偏差は 0
L1 = tf(2, [1 3 2 0]);         % 2 / (s (s + 1)(s + 2))
T1 = feedback(L1, 1);
e_step1 = 1 - dcgain(T1)

%% 1 型にランプ入力: 一定の偏差が残る
figure(2)
ramp(T1, 20)                   % 点線は入力 r(t) = t
% 速度偏差定数 Kv = lim s L1(s) = 2/2 = 1 なので、偏差は 1 / Kv = 1
Kv = dcgain(tf(2, [1 3 2]))
e_ramp = 1 / Kv
[y, t] = ramp(T1, 40);
fprintf('t = %g s での偏差 r - y = %.4f\n', t(end), t(end) - y(end))
