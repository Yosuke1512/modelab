% 点数から評価を決めるスクリプト（switch と、スクリプトの末尾のローカル関数）
scores = [95 72 58 81 40];
for s = scores
    fprintf('%3d 点: %s\n', s, rank_of(s));
end

function r = rank_of(score)
    switch floor(score / 10)
        case {9, 10}
            r = 'A';
        case 8
            r = 'B';
        case {6, 7}
            r = 'C';
        otherwise
            r = 'D';
    end
end
