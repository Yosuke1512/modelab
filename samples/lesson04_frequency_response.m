%% 4. 周波数応答と安定余裕
% 開ループ伝達関数 L(s) = K G(s)、G(s) = 1 / (s (s + 1) (s + 2)) の単位負帰還を考える
G = tf(1, [1 3 2 0]);

%% ボード線図
figure(1)
bode(G)
% ゲインと位相の図は、横軸の拡大・移動が連動する

%% ゲイン余裕と位相余裕
figure(2)
margin(G)
[Gm, Pm, Wcg, Wcp] = margin(G);
fprintf('ゲイン余裕 %.2f dB（%.3f rad/s）、位相余裕 %.1f°（%.3f rad/s）\n', 20*log10(Gm), Wcg, Pm, Wcp)

%% ナイキスト線図
figure(3)
nyquist(G)
% 開ループが安定なら、-1 の点（赤い +）を回らないとき閉ループは安定

%% ゲイン K を大きくすると、余裕が減り、K = 6 で安定限界になる
for K = [1 2 4 8]
    [Gm, Pm] = margin(K*G);
    if isstable(feedback(K*G, 1))
        state = '安定';
    else
        state = '不安定';
    end
    fprintf('K = %d: ゲイン余裕 %6.2f dB、位相余裕 %6.1f°、閉ループは%s\n', K, 20*log10(Gm), Pm, state)
end
