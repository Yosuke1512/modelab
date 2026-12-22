% フィボナッチ数列を計算して、表に出してグラフに描くスクリプト
N = 15;
f = zeros(1, N);
f(1) = 1;
f(2) = 1;
for k = 3:N
    f(k) = f(k-1) + f(k-2);
end
for k = 1:5
    fprintf('f(%2d) = %d\n', k, f(k));
end
fprintf('...\nf(%d) = %d\n', N, f(N));
plot(1:N, f, 'o-');
title('Fibonacci');
xlabel('k');
ylabel('f(k)');
