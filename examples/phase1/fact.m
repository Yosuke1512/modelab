function r = fact(n)
% FACT  再帰で階乗を求める
if n <= 1
    r = 1;
else
    r = n * fact(n - 1);
end
end
