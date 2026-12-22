% 段階 5 のサンプル: subplot、片対数、stem、stairs、凡例、グリッド、アニメーション
t = linspace(0, 2*pi, 200);
figure(1); clf
subplot(2, 2, 1); plot(t, sin(t), t, cos(t), '--'); legend('sin', 'cos'); grid on; title('三角関数');
subplot(2, 2, 2); w = logspace(-2, 2, 200); semilogx(w, 20*log10(abs(1 ./ (1i*w + 1))));
grid on; title('一次遅れのゲイン'); xlabel('ω [rad/s]'); ylabel('[dB]');
subplot(2, 2, 3); n = 0:15; stem(n, 0.8.^n); title('離散時間の応答');
subplot(2, 2, 4); stairs(n, cumsum(0.8.^n)); title('累積（階段）'); axis([0 15 0 5]);

% アニメーション（drawnow で、実行の途中でも描き直す）
figure(2);
for k = 1:30
    plot(t, sin(t - k/5), 'b');
    axis([0 2*pi -1.2 1.2]);
    title(sprintf('k = %d', k));
    drawnow;
    pause(0.03);
end
