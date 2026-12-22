function [m, s] = stats(v)
% STATS  平均と標準偏差を返す。出力を 1 つだけ受けたときは、標準偏差は計算しない
m = mean(v);
if nargout > 1
    s = std(v);
end
end
