%% 3. ステップ応答: 1 次遅れ系と 2 次遅れ系

%% 1 次遅れ系 K / (T s + 1)
K = 2; T = 0.5;
G1 = tf(K, [T 1]);
figure(1)
step(G1)
% 時刻 T で最終値の約 63%、4T で約 98% になる
y = step(G1, [T 4*T]);
fprintf('t = T: %.3f（最終値の %.1f%%）\n', y(1), y(1)/K*100)
fprintf('t = 4T: %.3f（最終値の %.1f%%）\n', y(2), y(2)/K*100)

%% 2 次遅れ系 wn^2 / (s^2 + 2 ζ wn s + wn^2)。減衰比 ζ を変えて比べる
wn = 2;
figure(2)
hold on
for zeta = [0.2 0.5 0.7 1.0]
    G2 = tf(wn^2, [1 2*zeta*wn wn^2]);
    step(G2, 8)
end
hold off
legend('ζ = 0.2', 'ζ = 0.5', 'ζ = 0.7', 'ζ = 1.0')
title('減衰比 ζ を変えたステップ応答')

%% 特性値
zeta = 0.5;
G = tf(wn^2, [1 2*zeta*wn wn^2]);
S = stepinfo(G)
% 行き過ぎ量の理論値 exp(-ζπ/√(1-ζ²)) × 100 %
Mp = exp(-zeta*pi/sqrt(1 - zeta^2)) * 100
figure(3)
step(G)
% 図の窓の「特性値」で、最大値・立ち上がり時間・整定時間・定常値の点を出せる
damp(G)
