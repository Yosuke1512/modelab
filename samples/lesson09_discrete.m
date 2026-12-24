%% 9. 離散時間の系（ディジタル制御）
% コンピューターで制御するときは、サンプル時間 Ts ごとに値を読み、計算し、出力する

%% 連続時間の系を離散時間にする
G = tf(1, [1 1]);
Ts = 0.5;
Gd = c2d(G, Ts)              % ゼロ次ホールド（既定）
Gt = c2d(G, Ts, 'tustin')    % 双一次変換（タスティン）
pole(Gd)                     % 離散時間の極 exp(-Ts) = 0.607

%% ステップ応答を比べる
figure(1)
step(G, 'b', Gd, 'r', 6)
legend('連続時間', 'ゼロ次ホールド')
% 離散時間の応答は、サンプルの時刻の値を階段状に描く

%% サンプル時間を長くすると、制御が悪くなる
% L(s) = 2 / (s (s + 1)) の単位負帰還を、ゼロ次ホールドで離散化して比べる
L = tf(2, [1 1 0]);
S = stepinfo(feedback(L, 1));
fprintf('連続時間: 行き過ぎ量 %.1f%%\n', S.Overshoot)
for Ts = [0.1 0.5 1 2]
    Td = feedback(c2d(L, Ts), 1);
    if isstable(Td)
        S = stepinfo(Td);
        fprintf('Ts = %.1f s: 行き過ぎ量 %.1f%%\n', Ts, S.Overshoot)
    else
        fprintf('Ts = %.1f s: 閉ループは不安定（極の絶対値の最大 %.3f）\n', Ts, max(abs(pole(Td))))
    end
end
% 離散時間の系は、すべての極の絶対値が 1 未満なら安定
figure(2)
step(feedback(L, 1), 'b', feedback(c2d(L, 0.5), 1), 'r', 15)
legend('連続時間', 'Ts = 0.5 s')

%% 離散時間の伝達関数を直接作る
z = tf('z', 0.1);
H = (z - 0.5) / (z^2 - 1.2*z + 0.5)
