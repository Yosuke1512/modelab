% 周波数応答: ボード線図・ナイキスト線図・安定余裕・帯域幅（フェーズ 2 の段階 3）

G = tf(1, [1 3 2 0])        % 1/(s(s+1)(s+2))

% ボード線図。複数の系を重ねられる（線の書式も付けられる）
figure(1)
bode(G, tf(2, [1 2 1]), 'r--')

% 戻り値を受け取ると、描かずに値を返す（mag は比、phase は度）
[mag, phase, w] = bode(G, [0.1 1 10])

% 安定余裕。margin は余裕をタイトルに書いたボード線図を描く
figure(2)
margin(G)
[Gm, Pm, Wcg, Wcp] = margin(G)
GmdB = 20*log10(Gm)
S = allmargin(G)

% ナイキスト線図（赤い + が -1）
figure(3)
nyquist(G)

% 閉ループの帯域幅（ゲインが直流ゲインから 3 dB 下がる周波数）
T = feedback(G, 1);
wb = bandwidth(T)

% 離散時間の系は π/Ts まで描く
figure(4)
bode(tf([0.05 0.045], conv([1 -1], [1 -0.6]), 0.1))
