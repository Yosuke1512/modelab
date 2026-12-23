% 離散化: 連続時間と離散時間の変換（フェーズ 2 の段階 5）

G = tf(1, [1 0.4 4])        % 減衰の小さい 2 次系（共振は約 2 rad/s）
Ts = 0.5;

Gz = c2d(G, Ts)             % ゼロ次ホールド（既定）
Gf = c2d(G, Ts, 'foh')      % 一次ホールド
Gt = c2d(G, Ts, 'tustin')   % 双一次変換
Gp = c2d(G, Ts, 'prewarp', 2)   % 2 rad/s で周波数応答が一致するように
Gm = c2d(G, Ts, 'matched')  % 極と零点を z = e^(sTs) で写す

% ステップ応答を重ねる（zoh はサンプルの点で連続時間の応答と一致する）
figure(1)
step(G, 'k', Gz, 'b', Gt, 'r--', 10)

% ボード線図を重ねる（離散時間は π/Ts まで。prewarp は 2 rad/s で連続時間と一致する）
figure(2)
bode(G, 'k', Gt, 'r--', Gp, 'g')
err_tustin = abs(freqresp(Gt, 2) - freqresp(G, 2))
err_prewarp = abs(freqresp(Gp, 2) - freqresp(G, 2))

% 連続時間に戻す（d2c は c2d の逆）
H = d2c(Gz)
Ht = d2c(Gt, 'tustin')
