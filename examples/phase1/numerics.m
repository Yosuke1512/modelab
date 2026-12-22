% 段階 2 のサンプル: 複素数、固有値、多項式、数値計算
z = 3 + 4i;
fprintf('|z| = %g、偏角 = %.4f rad\n', abs(z), angle(z));

% 2 次系の固有値と特性多項式
A = [0 1; -2 -3];
lambda = sort(eig(A));
fprintf('A の固有値: %g, %g\n', lambda);
p = round(poly(A));
fprintf('特性多項式の係数: [%g %g %g]\n', p);

% 振動する系の極（複素数の根）
r = roots([1 2 5]);
fprintf('s^2 + 2s + 5 = 0 の根: %g ± %gi\n', real(r(1)), abs(imag(r(1))));

% 方程式の根と、無限区間の積分
x = fzero(@(t) t^3 - 2*t - 5, 2);
fprintf('t^3 - 2t - 5 = 0 の根: %.6f\n', x);
q = integral(@(t) exp(-t.^2), 0, Inf);
fprintf('exp(-t^2) の 0〜Inf の積分: %.6f（√π/2 = %.6f）\n', q, sqrt(pi)/2);
