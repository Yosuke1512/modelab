// インタプリタのスレッド。ワークスペースを持つのはこのスレッドだけで、
// コンソールなどからの依頼をキューで受けて、順に処理する。

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use modelab_lang::diagram::{self, BlockProblem, DiagramVariable, NumericError, Place, SignalRef};
use modelab_lang::lang::pick;
use modelab_lang::{Class, Error, Figure, FigureEvent, FigureExport, FigureExporter, FigureSink, FigureUpdate, Interp, Output, OutputSink, Value, VarInfo, fmt_g, tr, value_preview, value_text};
use serde::Serialize;
use tokio::sync::oneshot;

/// コンソールに返す、1 回の実行の結果
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalReply {
    // 実行中に送らなかった残りの出力
    pub output: Vec<Output>,
    // 実行中に送った出力のかたまりの数（画面は、すべて受け取ってから残りを足す）
    pub streamed: usize,
    pub error: Option<Error>,
    pub clear_console: bool,
    pub variables: Vec<VarInfo>,
    pub cwd: String,
    // open・edit で開くファイル
    pub open: Vec<String>,
    // mv で移したファイルとフォルダ（元、先）
    pub moved: Vec<(String, String)>,
    // exit・quit で、アプリの終了を頼まれた
    pub exit: bool,
}

/// 画面に送る図。revision は更新のたびに増える（古いデータで上書きしないように）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureView {
    #[serde(flatten)]
    pub figure: Figure,
    pub revision: u64,
}

/// 行列エディタに出す、変数の一部（row, col から rows×cols の範囲）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableSlice {
    pub name: String,
    pub class: String,
    pub rows: usize,
    pub cols: usize,
    pub complex: bool,
    // 表で直せるか（数値と論理値の行列）
    pub editable: bool,
    pub row: usize,
    pub col: usize,
    // 行ごとの、表示用の文字
    pub cells: Vec<Vec<String>>,
    // 表にしない値（文字列・関数ハンドルなど）の表示
    pub text: Option<String>,
}

pub enum FigureChange {
    Updated(Figure),
    Closed(u32),
}

impl From<FigureUpdate> for FigureChange {
    fn from(update: FigureUpdate) -> Self {
        match update {
            FigureUpdate::Updated(figure) => FigureChange::Updated(figure),
            FigureUpdate::Closed(id) => FigureChange::Closed(id),
        }
    }
}

/// 最新の図（画面を読み直したときに読む）。インタプリタのスレッドとコマンドの両方から使う
#[derive(Default)]
pub struct FigureStore {
    figures: Mutex<HashMap<u32, FigureView>>,
    revision: AtomicU64,
}

impl FigureStore {
    pub fn store(&self, figure: Figure) -> FigureView {
        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let view = FigureView { figure, revision };
        self.lock().insert(view.figure.id, view.clone());
        view
    }

    pub fn remove(&self, id: u32) {
        self.lock().remove(&id);
    }

    /// 今の revision（まだ画面に送っていなければ 0）
    pub fn revision(&self, id: u32) -> u64 {
        self.lock().get(&id).map_or(0, |view| view.revision)
    }

    pub fn all(&self) -> Vec<FigureView> {
        self.lock().values().cloned().collect()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, FigureView>> {
        self.figures.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 画面に頼んでいる、図の画像。できたら figure_exported で届く
#[derive(Default)]
pub struct PendingExports {
    waiting: Mutex<HashMap<u64, mpsc::Sender<Result<Vec<u8>, String>>>>,
    next: AtomicU64,
}

// 画面から返事がないとき、あきらめるまでの時間
const EXPORT_TIMEOUT: Duration = Duration::from_secs(60);

impl PendingExports {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, mpsc::Sender<Result<Vec<u8>, String>>>> {
        self.waiting.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 画面からの返事を、待っている側に渡す（もう待っていなければ捨てる）
    pub fn finish(&self, request: u64, result: Result<Vec<u8>, String>) {
        if let Some(sender) = self.lock().remove(&request) {
            let _ = sender.send(result);
        }
    }

    /// send で画面に頼み、画像ができるまで待つ。Ctrl+C で待つのをやめる
    fn run(&self, interrupt: &AtomicBool, timeout: Duration, send: impl FnOnce(u64)) -> Result<Vec<u8>, String> {
        let request = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel();
        self.lock().insert(request, sender);
        send(request);
        let start = Instant::now();
        let result = loop {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(result) => break result,
                Err(_) if interrupt.load(Ordering::Relaxed) => break Err(String::new()),
                Err(_) if start.elapsed() > timeout => {
                    break Err(pick("図を画像にできませんでした（画面から返事がありません）。", "Could not create the image (no reply from the window).").to_string());
                }
                Err(_) => {}
            }
        };
        self.lock().remove(&request);
        result
    }
}

pub struct Evaluated {
    pub reply: EvalReply,
    pub figures: Vec<FigureChange>,
}

enum Job {
    Eval { code: String, sink: OutputSink, figure_sink: FigureSink, exporter: FigureExporter, streamed: Arc<AtomicU64>, reply: oneshot::Sender<Evaluated> },
    Variables { reply: oneshot::Sender<Vec<VarInfo>> },
    Complete { prefix: String, reply: oneshot::Sender<Vec<String>> },
    CompletePath { token: String, dirs_only: bool, reply: oneshot::Sender<Vec<String>> },
    Slice { name: String, row: usize, col: usize, rows: usize, cols: usize, reply: oneshot::Sender<Option<VariableSlice>> },
    SetCwd { path: String, reply: oneshot::Sender<Result<String, String>> },
    Cwd { reply: oneshot::Sender<String> },
    CloseFigure { id: u32 },
    Simulate { diagram: String, place: Place, reply: oneshot::Sender<Result<SimulationView, String>> },
    DiagramNumeric { diagram: String, input: String, target: SignalRef, place: Place, reply: oneshot::Sender<NumericView> },
}

/// 図のシミュレーションの結果: To Workspace で入れた変数の名前と、新しいワークスペース
#[derive(Debug, Clone, Serialize)]
pub struct SimulationView {
    pub written: Vec<String>,
    pub variables: Vec<VarInfo>,
}

/// 図の伝達関数の数値の形（伝達関数のパネルに出す）。求められなければ、ブロックごとの理由か、ほかの理由
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumericView {
    pub tf: Option<TfView>,
    pub problems: Vec<BlockProblem>,
    pub error: Option<String>,
    // 応答パネルで値を変えられる変数（式に出てくる実数のスカラーと、まだ決まっていない名前）
    pub variables: Vec<DiagramVariable>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TfView {
    pub num: Vec<f64>,
    pub den: Vec<f64>,
    pub ts: Option<f64>,
    pub tex: String,
}

pub struct Engine {
    jobs: mpsc::Sender<Job>,
    // 実行中の処理を止める合図（キューを通さずに立てる）
    interrupt: Arc<AtomicBool>,
    figures: Arc<FigureStore>,
    exports: Arc<PendingExports>,
}

fn stopped() -> String {
    pick("インタプリタのスレッドが止まっています。アプリを起動し直してください。", "The interpreter thread has stopped. Please restart the app.").to_string()
}

impl Engine {
    pub fn spawn() -> Self {
        let (jobs, queue) = mpsc::channel::<Job>();
        let mut interp = Interp::new();
        let interrupt = interp.interrupt_flag();
        // 起動したときの現在のフォルダはホームフォルダ
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            let _ = interp.set_cwd(home);
        }
        thread::Builder::new()
            .name("interpreter".into())
            .spawn(move || {
                for job in queue {
                    run_job(&mut interp, job);
                }
            })
            .expect("インタプリタのスレッドを起動できません (cannot start the interpreter thread)");
        Self { jobs, interrupt, figures: Arc::default(), exports: Arc::default() }
    }

    async fn request<T>(&self, job: impl FnOnce(oneshot::Sender<T>) -> Job) -> Result<T, String> {
        let (reply, result) = oneshot::channel();
        self.jobs.send(job(reply)).map_err(|_| stopped())?;
        result.await.map_err(|_| stopped())
    }

    /// on_output は、実行中にたまった出力を受け取る（かたまりの番号つき）。
    /// on_figures は、実行中に drawnow や pause で描き直す図を受け取る。
    /// on_export は、画像にする図を受け取って画面に頼む（返事は exports の finish に渡す）
    pub async fn eval(
        &self,
        code: String,
        mut on_output: impl FnMut(usize, Vec<Output>) + Send + 'static,
        mut on_figures: impl FnMut(Vec<FigureChange>) + Send + 'static,
        mut on_export: impl FnMut(u64, FigureExport) + Send + 'static,
    ) -> Result<Evaluated, String> {
        let streamed = Arc::new(AtomicU64::new(0));
        let counter = streamed.clone();
        let sink: OutputSink = Box::new(move |chunk| {
            let seq = counter.fetch_add(1, Ordering::SeqCst) as usize;
            on_output(seq, chunk);
        });
        let figure_sink: FigureSink = Box::new(move |updates| on_figures(updates.into_iter().map(FigureChange::from).collect()));
        let (exports, interrupt) = (self.exports.clone(), self.interrupt.clone());
        let exporter: FigureExporter = Box::new(move |export| exports.run(&interrupt, EXPORT_TIMEOUT, |request| on_export(request, export)));
        self.request(|reply| Job::Eval { code, sink, figure_sink, exporter, streamed, reply }).await
    }

    /// 図（JSON）の入力から出力への伝達関数を、ワークスペースの変数で数値の形にする
    /// place は図のファイルの場所（中身の図を探すフォルダ）
    pub async fn diagram_numeric(&self, diagram: String, input: String, target: SignalRef, place: Place) -> Result<NumericView, String> {
        self.request(|reply| Job::DiagramNumeric { diagram, input, target, place, reply }).await
    }

    /// 図（JSON）をシミュレーションして、To Workspace の変数をワークスペースに入れる
    pub async fn simulate(&self, diagram: String, place: Place) -> Result<SimulationView, String> {
        self.request(|reply| Job::Simulate { diagram, place, reply }).await?
    }

    pub fn exports(&self) -> &PendingExports {
        &self.exports
    }

    pub fn figure_store(&self) -> Arc<FigureStore> {
        self.figures.clone()
    }

    pub async fn variables(&self) -> Result<Vec<VarInfo>, String> {
        self.request(|reply| Job::Variables { reply }).await
    }

    pub async fn complete(&self, prefix: String) -> Result<Vec<String>, String> {
        self.request(|reply| Job::Complete { prefix, reply }).await
    }

    /// パスの補完の候補（現在のフォルダから。フォルダには / を付ける）
    pub async fn complete_path(&self, token: String, dirs_only: bool) -> Result<Vec<String>, String> {
        self.request(|reply| Job::CompletePath { token, dirs_only, reply }).await
    }

    pub async fn slice(&self, name: String, row: usize, col: usize, rows: usize, cols: usize) -> Result<Option<VariableSlice>, String> {
        self.request(|reply| Job::Slice { name, row, col, rows, cols, reply }).await
    }

    pub async fn set_cwd(&self, path: String) -> Result<String, String> {
        self.request(|reply| Job::SetCwd { path, reply }).await?
    }

    pub async fn cwd(&self) -> Result<String, String> {
        self.request(|reply| Job::Cwd { reply }).await
    }

    /// 実行中の処理を止める（Ctrl+C）
    pub fn interrupt(&self) {
        self.interrupt.store(true, Ordering::Relaxed);
    }

    /// 画面で図を閉じたので、インタプリタからも図を消す
    pub fn close_figure(&self, id: u32) {
        self.figures.remove(id);
        let _ = self.jobs.send(Job::CloseFigure { id });
    }
}

fn run_job(interp: &mut Interp, job: Job) {
    match job {
        Job::Eval { code, sink, figure_sink, exporter, streamed, reply } => {
            interp.set_output_sink(Some(sink));
            interp.set_figure_sink(Some(figure_sink));
            interp.set_figure_exporter(Some(exporter));
            let mut evaluated = evaluate(interp, &code);
            interp.set_output_sink(None);
            interp.set_figure_sink(None);
            interp.set_figure_exporter(None);
            evaluated.reply.streamed = streamed.load(Ordering::SeqCst) as usize;
            let _ = reply.send(evaluated);
        }
        Job::Variables { reply } => {
            let _ = reply.send(interp.variables());
        }
        Job::Simulate { diagram, place, reply } => {
            interp.interrupt_flag().store(false, Ordering::Relaxed);
            let result = diagram::parse(&diagram)
                .and_then(|parsed| diagram::simulate(interp, &parsed, &place))
                .map(|written| SimulationView { written, variables: interp.variables() })
                .map_err(|e| e.message.clone());
            let _ = reply.send(result);
        }
        Job::DiagramNumeric { diagram, input, target, place, reply } => {
            let _ = reply.send(diagram_numeric(interp, &diagram, &input, &target, &place));
        }
        Job::CompletePath { token, dirs_only, reply } => {
            let _ = reply.send(interp.path_completions(&token, dirs_only));
        }
        Job::Complete { prefix, reply } => {
            let _ = reply.send(interp.completions(&prefix));
        }
        Job::Slice { name, row, col, rows, cols, reply } => {
            let _ = reply.send(slice(interp, &name, row, col, rows, cols));
        }
        Job::SetCwd { path, reply } => {
            let result = interp.set_cwd(path).map(|_| interp.cwd().display().to_string()).map_err(|e| e.message.clone());
            let _ = reply.send(result);
        }
        Job::Cwd { reply } => {
            let _ = reply.send(interp.cwd().display().to_string());
        }
        Job::CloseFigure { id } => interp.close_figure(id),
    }
}

fn cell_text(class: Class, re: f64, im: f64, complex: bool) -> String {
    if class == Class::Logical {
        return if re != 0.0 { "1" } else { "0" }.into();
    }
    if !complex {
        return fmt_g(re, 5);
    }
    format!("{}{}{}i", fmt_g(re, 5), if im < 0.0 { '-' } else { '+' }, fmt_g(im.abs(), 5))
}

fn slice(interp: &Interp, name: &str, row: usize, col: usize, rows: usize, cols: usize) -> Option<VariableSlice> {
    let value = interp.variable(name)?;
    let (total_rows, total_cols) = value.size();
    let mut view = VariableSlice {
        name: name.to_string(),
        class: value.class_name().to_string(),
        rows: total_rows,
        cols: total_cols,
        complex: false,
        editable: false,
        row,
        col,
        cells: Vec::new(),
        text: None,
    };
    let a = match value {
        Value::Array(a) if a.class != Class::Char => a,
        Value::Array(a) => {
            view.text = Some(a.to_text());
            return Some(view);
        }
        other => {
            // 伝達関数や構造体は、disp と同じ形で見せる
            view.text = Some(match other {
                Value::Tf(_) | Value::Record(_) => value_text(other, modelab_lang::Format::default()),
                _ => value_preview(other),
            });
            return Some(view);
        }
    };
    view.complex = a.is_complex();
    view.editable = true;
    let row_end = (row + rows).min(a.rows);
    let col_end = (col + cols).min(a.cols);
    view.cells = (row..row_end)
        .map(|r| (col..col_end).map(|c| cell_text(a.class, a.get(r, c), a.im(c * a.rows + r), view.complex)).collect())
        .collect();
    Some(view)
}

fn evaluate(interp: &mut Interp, code: &str) -> Evaluated {
    // 計算部分でパニックが起きても、アプリは落とさずエラーとして返す（ワークスペースは残る）
    let outcome = match catch_unwind(AssertUnwindSafe(|| interp.eval(code))) {
        Ok(outcome) => outcome,
        Err(panic) => {
            let detail = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            let error = Error::new(tr!("内部エラーが起きました（{detail}）。ワークスペースは保たれています。", "An internal error occurred ({detail}). The workspace has been kept."));
            let reply = EvalReply {
                output: Vec::new(),
                streamed: 0,
                error: Some(error),
                clear_console: false,
                variables: interp.variables(),
                cwd: interp.cwd().display().to_string(),
                open: Vec::new(),
                moved: Vec::new(),
                exit: false,
            };
            return Evaluated { reply, figures: Vec::new() };
        }
    };
    let figures = outcome
        .figures
        .iter()
        .filter_map(|event| match *event {
            FigureEvent::Updated { id } => interp.figure(id).cloned().map(FigureChange::Updated),
            FigureEvent::Closed { id } => Some(FigureChange::Closed(id)),
        })
        .collect();
    let reply = EvalReply {
        output: outcome.output,
        streamed: 0,
        error: outcome.error,
        clear_console: outcome.clear_console,
        variables: interp.variables(),
        cwd: interp.cwd().display().to_string(),
        open: outcome.open.iter().map(|p| p.display().to_string()).collect(),
        moved: outcome.moved.iter().map(|(from, to)| (from.display().to_string(), to.display().to_string())).collect(),
        exit: outcome.exit,
    };
    Evaluated { reply, figures }
}

fn diagram_numeric(interp: &mut Interp, text: &str, input: &str, target: &SignalRef, place: &Place) -> NumericView {
    let parsed = match diagram::parse(text) {
        Ok(d) => d,
        Err(e) => return NumericView { tf: None, problems: Vec::new(), error: Some(e.message.clone()), variables: Vec::new() },
    };
    let variables = diagram::variables(interp, &parsed, place);
    let failed = |error: String, variables| NumericView { tf: None, problems: Vec::new(), error: Some(error), variables };
    let derivation = diagram::derive(&parsed, input, target);
    let Some(derived) = derivation.result else { return failed(derivation.error.unwrap_or_default(), variables) };
    match diagram::numeric_checked(interp, &parsed, &derived, place) {
        Ok(g) => NumericView { tf: Some(TfView { tex: g.tex(), num: g.num.clone(), den: g.den.clone(), ts: g.ts }), problems: Vec::new(), error: None, variables },
        Err(NumericError::Blocks(problems)) => NumericView { tf: None, problems, error: None, variables },
        Err(NumericError::Failed(error)) => failed(error, variables),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_wait_for_the_window() {
        let exports = Arc::new(PendingExports::default());
        let running = AtomicBool::new(false);
        let window = exports.clone();
        let done = exports.run(&running, EXPORT_TIMEOUT, |request| {
            thread::spawn(move || window.finish(request, Ok(vec![1, 2])));
        });
        assert_eq!(done, Ok(vec![1, 2]));
        // 返事がない・止められた
        assert!(exports.run(&running, Duration::ZERO, |_| {}).unwrap_err().contains("画面から返事がありません"));
        assert_eq!(exports.run(&AtomicBool::new(true), EXPORT_TIMEOUT, |_| {}), Err(String::new()));
        assert!(exports.lock().is_empty());
        // 待つのをやめた後の返事は捨てる
        exports.finish(1, Ok(Vec::new()));
    }
}
