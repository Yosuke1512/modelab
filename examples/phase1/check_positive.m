function check_positive(x)
% CHECK_POSITIVE  x が正でなければエラーにする
if any(x <= 0)
    error('check:negative', '正の値が必要です（最小値は %g）', min(x));
end
end
