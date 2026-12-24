% 中身を別の図で設計したブロック（サブシステム）を含む図（フェーズ 3 の段階 5）
% servo.mld の M ブロックの中身は motor.mld（電圧 → 角速度 → 角度のモーターのモデル）

Kp = 4; Km = 2; Tm = 0.5;

% 記号の形は M のまま。数値の形は、motor.mld の伝達関数 Km/(s(Tm s + 1)) を代入したもの
diagtf('servo.mld', 'R', 'theta', 'symbolic')
T = diagtf('servo.mld', 'R', 'theta')

% 中身の図だけの伝達関数
M = diagtf('motor.mld', 'V', 'theta')

figure(1)
step(T)
stepinfo(T)
