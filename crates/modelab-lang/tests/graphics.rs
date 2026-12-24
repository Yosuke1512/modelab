// 図の組み込み関数のテスト（フェーズ 1 の段階 5）。

use std::sync::{Arc, Mutex};

use modelab_lang::{FigureUpdate, Interp, Scale, SeriesKind};

fn run(interp: &mut Interp, src: &str) {
    let outcome = interp.eval(src);
    assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
}

#[test]
fn plot_variants_set_scales_and_kinds() {
    let mut interp = Interp::new();
    run(&mut interp, "w = logspace(-1, 2, 50); semilogx(w, 20*log10(abs(1./(1i*w + 1))))");
    let axes = interp.figure(1).unwrap().current_axes();
    assert_eq!((axes.xscale, axes.yscale), (Scale::Log, Scale::Linear));
    run(&mut interp, "loglog(1:10, (1:10).^2)");
    let axes = interp.figure(1).unwrap().current_axes();
    assert_eq!((axes.xscale, axes.yscale), (Scale::Log, Scale::Log));
    // hold off の plot は、軸の書式を元に戻す
    run(&mut interp, "plot(1:3)");
    assert_eq!(interp.figure(1).unwrap().current_axes().xscale, Scale::Linear);
    run(&mut interp, "stem(0:4, [1 0.5 0.25 0.125 0.0625]); hold on; stairs(0:4, 0:4)");
    let kinds: Vec<SeriesKind> = interp.figure(1).unwrap().current_axes().series.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [SeriesKind::Stem, SeriesKind::Stairs]);
    assert!(interp.eval("plot([1 2], [1 2 3])").error.unwrap().message.contains("plot: x と y の長さが合いません"));
}

#[test]
fn subplots_and_decorations() {
    let mut interp = Interp::new();
    run(&mut interp, "t = 0:0.1:1; subplot(2, 1, 1); plot(t, sin(t)); title('上'); grid on; subplot(212); plot(t, cos(t)); ylabel('cos')");
    let figure = interp.figure(1).unwrap();
    assert_eq!((figure.rows, figure.cols, figure.axes.len()), (2, 1, 2));
    assert_eq!((figure.axes[0].title.as_str(), figure.axes[0].grid), ("上", true));
    assert_eq!((figure.axes[1].ylabel.as_str(), figure.axes[1].grid), ("cos", false));
    run(&mut interp, "subplot(2, 1, 1); hold on; plot(t, t); legend('sin', 'line'); axis([0 1 -1 2]); xlim([0 0.5])");
    let axes = &interp.figure(1).unwrap().axes[0];
    assert!(axes.legend);
    assert_eq!(axes.series.iter().map(|s| s.label.clone().unwrap()).collect::<Vec<_>>(), ["sin", "line"]);
    assert_eq!((axes.xlim, axes.ylim), (Some([0.0, 0.5]), Some([-1.0, 2.0])));
    run(&mut interp, "axis tight; legend off");
    let axes = &interp.figure(1).unwrap().axes[0];
    assert_eq!(axes.xlim, Some([0.0, 1.0]));
    assert!(!axes.legend);
    run(&mut interp, "clf");
    assert_eq!(interp.figure(1).unwrap().axes.len(), 1);
    assert!(interp.figure(1).unwrap().axes[0].series.is_empty());
    assert!(interp.eval("subplot(2, 2, 5)").error.unwrap().message.contains("ありません"));
}

#[test]
fn drawnow_sends_figures_during_execution() {
    let received: Arc<Mutex<Vec<FigureUpdate>>> = Arc::default();
    let mut interp = Interp::new();
    let sink = received.clone();
    interp.set_figure_sink(Some(Box::new(move |updates| sink.lock().unwrap().extend(updates))));
    let outcome = interp.eval("for k = 1:3, plot(1:k); drawnow; end; plot(1:10)");
    let updates = received.lock().unwrap();
    // drawnow のたびに 1 回、最後の plot は実行の終わりに返る
    assert_eq!(updates.len(), 3);
    let FigureUpdate::Updated(last) = &updates[2] else { panic!() };
    assert_eq!(last.current_axes().series[0].y, [1.0, 2.0, 3.0]);
    assert_eq!(outcome.figures.len(), 1);
}

#[test]
fn axis_equal() {
    let mut interp = Interp::new();
    let outcome = interp.eval("plot(cos(0:0.1:7), sin(0:0.1:7)); axis equal");
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert!(interp.figure(1).unwrap().current_axes().equal);
    interp.eval("axis normal");
    assert!(!interp.figure(1).unwrap().current_axes().equal);
}
