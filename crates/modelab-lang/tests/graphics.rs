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

#[test]
fn tick_digits_and_formats() {
    let mut interp = Interp::new();
    run(&mut interp, "plot(1:3); figdigits(3); xtickformat('%.2f'); ytickformat('percentage')");
    let figure = interp.figure(1).unwrap();
    assert_eq!((figure.digits, figure.digits_set), (Some(3), 1));
    let axes = figure.current_axes();
    assert_eq!((axes.xtick_format.as_deref(), axes.ytick_format.as_deref()), (Some("%.2f"), Some("%g%%")));
    run(&mut interp, "f = xtickformat; if ~strcmp(f, '%.2f'), error('f'); end; figdigits 4; xtickformat auto");
    assert_eq!((interp.figure(1).unwrap().digits, interp.figure(1).unwrap().digits_set), (Some(4), 2));
    assert_eq!(interp.figure(1).unwrap().current_axes().xtick_format, None);
    // plot で描き直すと、軸の書式は戻り、図の桁数は残る
    run(&mut interp, "plot(1:3)");
    assert_eq!((interp.figure(1).unwrap().digits, &interp.figure(1).unwrap().current_axes().ytick_format), (Some(4), &None));
    run(&mut interp, "figdigits auto");
    assert_eq!(interp.figure(1).unwrap().digits, None);
    for good in ["%d", "%+08.3f", "%,.0f", "%g kg", "100%% %e", "degrees"] {
        run(&mut interp, &format!("xtickformat('{good}')"));
    }
    for bad in ["abc", "%s", "%f %f", "%.", "%", "%.200f", "%999999999f", "%%"] {
        assert!(interp.eval(&format!("xtickformat('{bad}')")).error.unwrap().message.contains("使えません"), "{bad}");
    }
    for bad in ["figdigits(0)", "figdigits(9)", "figdigits(2.5)", "figdigits([1 2])", "figdigits many", "figdigits('')"] {
        assert!(interp.eval(bad).error.unwrap().message.contains("1 から 8"), "{bad}");
    }
}

#[test]
fn saving_figures() {
    let dir = std::env::temp_dir().join(format!("modelab-saveas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut interp = Interp::new();
    interp.set_cwd(&dir).unwrap();
    assert!(interp.eval("plot(1:3); saveas(gcf, 'a.png')").error.unwrap().message.contains("アプリの画面"));
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let (exports, updates) = (log.clone(), log.clone());
    interp.set_figure_sink(Some(Box::new(move |figures| updates.lock().unwrap().push(format!("update {}", figures.len())))));
    interp.set_figure_exporter(Some(Box::new(move |e| {
        exports.lock().unwrap().push(format!("{} {:?} {} {}", e.figure.id, e.format, e.resolution, e.figure.axes[0].series.len()));
        if e.figure.id == 9 { Err("描けません".into()) } else { Ok(format!("{:?}", e.format).into_bytes()) }
    })));
    // 描いた後の図を、画面に送ってから画像にする。次の文では、もうファイルがある
    run(&mut interp, "figure(2); plot(1:3); saveas(gcf, 'a.png'); f = fopen('a.png'); if f < 0, error('none'); end; fclose(f); saveas(2, 'b', 'svg'); saveas(1, 'c.SVG')");
    run(&mut interp, "exportgraphics(gcf, 'a.png', 'Resolution', 300)");
    assert_eq!(*log.lock().unwrap(), ["update 1", "2 Png 150 1", "2 Svg 150 1", "1 Svg 150 1", "2 Png 300 1"]);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    assert_eq!((read("a.png"), read("b.svg"), read("c.SVG")), ("Png".into(), "Svg".into(), "Svg".into()));
    for (code, message) in [
        ("saveas(gcf, 'a')", ".png か .svg"),
        ("saveas(gcf, 'a.fig')", "「fig」の形式"),
        ("saveas(gcf, 'a.pdf')", "「pdf」の形式"),
        ("saveas(7, 'a.png')", "図 7 がありません"),
        ("saveas('a.png', 'b.png')", "1 つ目の引数は図"),
        ("saveas(gcf, 'none/a.png')", "書けません"),
        ("figure(9); saveas(9, 'e.png')", "描けません"),
        ("exportgraphics(gcf, 'a.png', 'Resolution')", "値がありません"),
        ("exportgraphics(gcf, 'a.png', 'Resolution', 0)", "10 から 1200"),
    ] {
        let error = interp.eval(code).error.unwrap_or_else(|| panic!("{code}"));
        assert!(error.message.contains(message), "{code}: {}", error.message);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
