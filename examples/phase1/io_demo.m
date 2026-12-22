% 段階 4 のサンプル: CSV を読み、計算して、CSV・MAT・テキストに書き出し、読み戻す
M = readmatrix('measurements.csv');          % 見出しの行は飛ばす
t = M(:, 1);
v = M(:, 2);
i = M(:, 3);
R = v(2:end) ./ i(2:end);                     % 抵抗 [Ω]（0 の行は除く）
fprintf('抵抗の平均: %.2f Ω\n', mean(R));

% 結果を書き出す
writematrix([t(2:end) R], 'resistance.csv');
save('measurements.mat', 't', 'v', 'i', 'R');
fid = fopen('report.txt', 'w');
fprintf(fid, '%4.1f s: %6.2f Ω\n', [t(2:end) R]');
fclose(fid);

% 読み戻して確かめる
clear R
load measurements.mat
check = readmatrix('resistance.csv');
fprintf('MAT から読み戻した R の数: %d、CSV と同じ: %d\n', numel(R), isequal(check(:, 2), R));
fid = fopen('report.txt');
fprintf('report.txt の 1 行目: %s\n', fgetl(fid));
fclose(fid);
