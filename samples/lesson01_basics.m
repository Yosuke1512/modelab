%% 1. 言語の基本: 行列の計算とグラフ
% %% で始まる行から次の %% までが 1 つのセクション。カーソルを置いて Ctrl+Enter で、そのセクションだけを実行できる。
% F5（エディタの「実行」）で全体を実行する。作った変数は左の下のワークスペースに出る。

%% 行列を作る
A = [1 2; 3 4]          % 「;」で行を区切る
x = 0:0.5:2             % 0 から 2 まで 0.5 おき
I = eye(2)              % 単位行列

%% 行列の計算
B = A * A               % 行列の積
C = A .* A              % 要素ごとの積（「.」を付ける）
d = det(A)              % 行列式
e = eig(A)              % 固有値
y = A \ [1; 2]          % 連立方程式 A*y = [1; 2] を解く

%% 関数とグラフ
t = linspace(0, 2*pi, 200);
figure(1)
plot(t, sin(t), 'b', t, cos(t), 'r--')
grid on
xlabel('t [rad]')
ylabel('値')
title('sin と cos')
legend('sin(t)', 'cos(t)')

%% くり返しと条件
total = 0;
for k = 1:10
    total = total + k;
end
fprintf('1 から 10 までの和は %d\n', total)
if total > 50
    disp('50 より大きい')
end

%% わからないときは
% help 関数の名前 で説明が出る（例: help plot）。lookfor 言葉 で関数を探せる
help linspace
