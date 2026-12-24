%% 5. 極と安定性
% 連続時間の系は、すべての極の実部が負なら安定

%% 安定な系
G = tf(1, [1 2 5]);
pole(G)                  % -1 ± 2j
isstable(G)
figure(1)
step(G)

%% 不安定な系
Gu = tf(1, [1 -1 5]);
pole(Gu)                 % 0.5 ± 2.18j（実部が正）
isstable(Gu)
figure(2)
step(Gu, 8)              % 振動しながら大きくなる

%% ゲインを変えたときの閉ループの極
% L(s) = K / (s (s + 1) (s + 2)) の単位負帰還。K を大きくすると極が右へ動き、K = 6 で虚軸に届く
G = tf(1, [1 3 2 0]);
figure(3)
hold on
for K = [0.5 1 2 4 6 8 10]
    p = pole(feedback(K*G, 1));
    plot(real(p), imag(p), 'x')
end
hold off
grid on
axis equal
xlabel('実部')
ylabel('虚部')
title('K を変えたときの閉ループの極')

%% ラウスの安定判別と比べる
% 特性多項式 s^3 + 3 s^2 + 2 s + K。ラウスの表から、安定なのは 0 < K < 6
for K = [1 4 5.9 6.1 10]
    p = roots([1 3 2 K]);
    fprintf('K = %4.1f: 極の実部の最大 %7.4f\n', K, max(real(p)))
end
