// 評価器。ワークスペース（変数）と関数の呼び出しの枠、図を持ち、文を実行する。
//
// 名前は、変数 → 今のコードのローカル関数 → 現在のフォルダの .m ファイル → 検索パスの .m ファイル
// → 組み込み関数 の順に探す（仕様書 5.6）。ファイルは読んだものを覚えておき、入力のたびに更新日時を確かめる。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime};

use serde::Serialize;

use crate::ast::{AnonFn, BinOp, Block, Expr, Function, LValue, PostOp, Program, Statement, Stmt};
use crate::builtins::{self, Builtin};
use crate::display::{self, Format};
use crate::error::{Error, Location, Result, Span, bail};
use crate::figure::{Figure, FigureEvent, FigureExport, Figures};
use crate::index::{self, Sub};
use crate::ops::{self, RangeSpec};
use crate::parser::parse;
use crate::value::{Array, Exception, FuncHandle, Source, Value};
use crate::tr;

// 関数の呼び出しの深さの上限（再帰が止まらないとき。MATLAB の既定と同じ）
const MAX_DEPTH: usize = 500;
// 関数を呼ぶとき、スタックの残りがこれより少なければ、STACK_GROWTH だけ広げる
const STACK_RED_ZONE: usize = 256 * 1024;
const STACK_GROWTH: usize = 4 * 1024 * 1024;

/// コンソールに出すもの
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "camelCase")]
pub enum Output {
    Text(String),
    Warning(String),
    // clc（出力を少しずつ送るとき、それまでに送った出力を消す合図）
    Clear,
}

/// 実行中の出力を少しずつ受け取る先（コンソールに逐次表示するため）
pub type OutputSink = Box<dyn FnMut(Vec<Output>) + Send>;

/// 実行の途中で描き直す図（drawnow と pause で送る）
#[derive(Debug, Clone, PartialEq)]
pub enum FigureUpdate {
    Updated(Figure),
    Closed(u32),
}

/// 実行中の図の変化を受け取る先
pub type FigureSink = Box<dyn FnMut(Vec<FigureUpdate>) + Send>;

/// 図を画像（PNG・SVG）にする先。できるまで待ち、中身か、できなかった理由を返す
pub type FigureExporter = Box<dyn FnMut(FigureExport) -> std::result::Result<Vec<u8>, String> + Send>;

// 実行中の出力を送る間隔
const FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);

/// 1 回の入力を実行した結果
#[derive(Debug, Clone, PartialEq)]
pub struct EvalOutcome {
    pub output: Vec<Output>,
    // エラーで止まったとき、その内容（エラーの前の文は実行してある）
    pub error: Option<Error>,
    // clc を実行した
    pub clear_console: bool,
    // 変わった図（図ごとに最後の出来事だけ）
    pub figures: Vec<FigureEvent>,
    // open・edit で開くよう頼まれたファイル（画面が文書のタブで開く）
    pub open: Vec<PathBuf>,
    // mv で移したファイルとフォルダ（元、先）。画面が、開いている文書の保存先を合わせる
    pub moved: Vec<(PathBuf, PathBuf)>,
    // exit・quit で、アプリの終了を頼まれた（画面が、保存していない文書を確かめてから閉じる）
    pub exit: bool,
}

/// 変数ブラウザの 1 行
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VarInfo {
    pub name: String,
    pub class: String,
    pub size: String,
    pub value: String,
}

enum Flow {
    Normal,
    Break,
    Continue,
    Return,
}

// 関数の呼び出しの枠。基本のワークスペースは frames[0]
struct Frame {
    vars: BTreeMap<String, Value>,
    // 実行しているコードの出どころ（エラーの場所と、ローカル関数を探すのに使う）
    source: Arc<Source>,
    function: Option<String>,
    nargin: usize,
    nargout: usize,
}

// 名前を呼んだときの行き先
enum Target {
    User(Arc<Function>, Arc<Source>),
    Script(Arc<Source>),
    Builtin(Builtin),
}

#[derive(Default)]
struct FileCache {
    // 入力のたびに増やす。同じ入力の間は、ファイルの更新日時を確かめ直さない
    generation: u64,
    entries: HashMap<PathBuf, CachedFile>,
}

struct CachedFile {
    checked: u64,
    modified: Option<SystemTime>,
    // None はファイルがない
    source: Option<Arc<Source>>,
}

pub struct Interp {
    frames: Vec<Frame>,
    pub(crate) format: Format,
    pub(crate) figures: Figures,
    pub(crate) rng: Rng,
    out: Vec<Output>,
    pub(crate) clear_console: bool,
    pub(crate) figure_events: Vec<FigureEvent>,
    pub(crate) open_requests: Vec<PathBuf>,
    moved: Vec<(PathBuf, PathBuf)>,
    // 添字の中の end の値（入れ子の添字ごと）
    end_stack: Vec<usize>,
    pub(crate) cwd: PathBuf,
    // 前にいたフォルダ（cd - で戻る。Linux のシェルの OLDPWD）
    pub(crate) previous_cwd: Option<PathBuf>,
    pub(crate) search_path: Vec<PathBuf>,
    files: FileCache,
    cancel: Arc<AtomicBool>,
    pub(crate) tic: Option<Instant>,
    pub(crate) last_error: Option<Error>,
    // 関数とスクリプトの呼び出しの深さ（エラーに呼び出しの経路を付けるのに使う）
    depth: usize,
    // 出力を少しずつ送る先と、最後に送った時刻
    sink: Option<OutputSink>,
    last_flush: Instant,
    // fopen で開いたファイル
    pub(crate) open_files: builtins::io::OpenFiles,
    figure_sink: Option<FigureSink>,
    figure_exporter: Option<FigureExporter>,
}

impl Default for Interp {
    fn default() -> Self {
        Self::new()
    }
}

fn make_source(file: Option<PathBuf>, text: String, program: Program) -> Source {
    Source {
        file,
        text,
        statements: program.statements,
        functions: program.functions,
        function_file: program.function_file,
    }
}

fn local_function(source: &Arc<Source>, name: &str) -> Option<Target> {
    source.functions.iter().find(|f| f.name == name).map(|f| Target::User(f.clone(), source.clone()))
}

impl Interp {
    pub fn new() -> Self {
        let base = Frame {
            vars: BTreeMap::new(),
            source: Arc::new(make_source(None, String::new(), Program::default())),
            function: None,
            nargin: 0,
            nargout: 0,
        };
        Self {
            frames: vec![base],
            format: Format::default(),
            figures: Figures::default(),
            rng: Rng::default(),
            out: Vec::new(),
            clear_console: false,
            figure_events: Vec::new(),
            open_requests: Vec::new(),
            moved: Vec::new(),
            end_stack: Vec::new(),
            cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            previous_cwd: None,
            search_path: Vec::new(),
            files: FileCache::default(),
            cancel: Arc::new(AtomicBool::new(false)),
            tic: None,
            last_error: None,
            depth: 0,
            sink: None,
            last_flush: Instant::now(),
            open_files: Default::default(),
            figure_sink: None,
            figure_exporter: None,
        }
    }

    /// 実行中の図の変化を受け取る先を決める。実行の終わりに残った変化は EvalOutcome で返す
    pub fn set_figure_sink(&mut self, sink: Option<FigureSink>) {
        self.figure_sink = sink;
    }

    /// 図を画像にする先を決める（saveas・exportgraphics が使う）
    pub fn set_figure_exporter(&mut self, exporter: Option<FigureExporter>) {
        self.figure_exporter = exporter;
    }

    /// 図を画像にする。先に、たまった図の変化を画面に送っておく
    pub(crate) fn export_figure(&mut self, export: FigureExport) -> Result<Vec<u8>> {
        self.flush_figures();
        let Some(exporter) = &mut self.figure_exporter else {
            bail!("図を画像にできるのは、アプリの画面から実行したときだけです。", "Figures can be saved as images only when running in the app.");
        };
        let result = exporter(export);
        self.check_interrupt()?;
        result.map_err(Error::new)
    }

    /// drawnow: たまった出力と図の変化を、待たずに送る
    pub(crate) fn flush_figures(&mut self) {
        self.flush();
        if self.figure_sink.is_none() || self.figure_events.is_empty() {
            return;
        }
        let mut last: BTreeMap<u32, FigureEvent> = BTreeMap::new();
        for event in std::mem::take(&mut self.figure_events) {
            last.insert(event.id(), event);
        }
        let updates: Vec<FigureUpdate> = last
            .into_values()
            .filter_map(|event| match event {
                FigureEvent::Updated { id } => self.figures.get(id).cloned().map(FigureUpdate::Updated),
                FigureEvent::Closed { id } => Some(FigureUpdate::Closed(id)),
            })
            .collect();
        if let Some(sink) = &mut self.figure_sink {
            sink(updates);
        }
    }

    /// 実行中の出力を少しずつ受け取る先を決める。実行の終わりに残った出力は EvalOutcome で返す
    pub fn set_output_sink(&mut self, sink: Option<OutputSink>) {
        self.sink = sink;
    }

    // 前に送ってから時間がたっていれば、たまった出力を送る
    pub(crate) fn maybe_flush(&mut self) {
        if self.sink.is_some() && self.last_flush.elapsed() >= FLUSH_INTERVAL {
            self.flush();
        }
    }

    pub(crate) fn flush(&mut self) {
        if let Some(sink) = &mut self.sink
            && !self.out.is_empty()
        {
            sink(std::mem::take(&mut self.out));
        }
        self.last_flush = Instant::now();
    }

    /// 補完の候補（prefix で始まる変数・関数・ファイルの名前）
    pub fn completions(&self, prefix: &str) -> Vec<String> {
        let mut names: BTreeSet<String> = self.frames[0].vars.keys().filter(|n| n.starts_with(prefix)).cloned().collect();
        names.extend(builtins::names().into_iter().filter(|n| n.starts_with(prefix)).map(String::from));
        for dir in std::iter::once(&self.cwd).chain(&self.search_path) {
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(".m")
                    && stem.starts_with(prefix)
                {
                    names.insert(stem.to_string());
                }
            }
        }
        names.into_iter().collect()
    }

    /// パスの補完の候補（Linux のシェルと同じく、token の最後の / の後ろで始まるファイル・フォルダの名前。token の前の部分を付けて返す）。
    /// フォルダには「/」を付ける。「.」で始まる名前は、token の名前も「.」で始まるときだけ。dirs_only ならフォルダだけ
    pub fn path_completions(&self, token: &str, dirs_only: bool) -> Vec<String> {
        // ~ だけなら ~/ にする
        if token == "~" {
            return vec!["~/".into()];
        }
        let (dir_part, base) = match token.rfind(['/', '\\']) {
            Some(i) => (&token[..=i], &token[i + 1..]),
            None => ("", token),
        };
        let dir = if dir_part.is_empty() { self.cwd.clone() } else { builtins::resolve_path(self, dir_part) };
        let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
        // フォルダの後ろに付ける区切りは、打った区切りに合わせる（C:\Users\yo → C:\Users\yosuk\）
        let separator = if dir_part.ends_with('\\') { '\\' } else { '/' };
        // Windows のファイル名は大文字と小文字を区別しない
        let matches = |name: &str| if cfg!(windows) { name.to_lowercase().starts_with(&base.to_lowercase()) } else { name.starts_with(base) };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !matches(&name) || (name.starts_with('.') && !base.starts_with('.')) {
                    return None;
                }
                let is_dir = entry.path().is_dir();
                if dirs_only && !is_dir {
                    return None;
                }
                Some(if is_dir { format!("{dir_part}{name}{separator}") } else { format!("{dir_part}{name}") })
            })
            .collect();
        names.sort();
        names
    }

    /// 実行を止める合図。ほかのスレッドから true にすると、実行中の処理を中断する
    pub fn interrupt_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// ファイルかフォルダを移した。現在のフォルダがその中なら、移った先に合わせる（Linux のシェルと同じ）
    pub(crate) fn path_moved(&mut self, from: PathBuf, to: PathBuf) {
        self.files.generation += 1;
        for dir in [Some(&mut self.cwd), self.previous_cwd.as_mut()].into_iter().flatten() {
            if let Ok(rest) = dir.strip_prefix(&from) {
                *dir = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
            }
        }
        self.moved.push((from, to));
    }

    pub fn set_cwd(&mut self, dir: impl Into<PathBuf>) -> Result<()> {
        let dir = dir.into();
        if !dir.is_dir() {
            bail!("フォルダ「{}」がありません。", "The folder '{}' does not exist.", dir.display());
        }
        if dir != self.cwd {
            self.previous_cwd = Some(std::mem::replace(&mut self.cwd, dir));
        }
        Ok(())
    }

    pub fn eval(&mut self, src: &str) -> EvalOutcome {
        self.cancel.store(false, Ordering::Relaxed);
        self.files.generation += 1;
        self.frames.truncate(1);
        self.depth = 0;
        self.end_stack.clear();
        self.last_flush = Instant::now();
        let result = self.run_input(src);
        if let Err(error) = &result
            && !error.interrupted
        {
            self.last_error = Some(error.clone());
        }
        let mut figures: BTreeMap<u32, FigureEvent> = BTreeMap::new();
        for event in std::mem::take(&mut self.figure_events) {
            figures.insert(event.id(), event);
        }
        let exit = matches!(&result, Err(error) if error.exit);
        EvalOutcome {
            output: std::mem::take(&mut self.out),
            error: result.err().filter(|error| !error.exit),
            clear_console: std::mem::take(&mut self.clear_console),
            figures: figures.into_values().collect(),
            open: std::mem::take(&mut self.open_requests),
            moved: std::mem::take(&mut self.moved),
            exit,
        }
    }

    fn run_input(&mut self, src: &str) -> Result<()> {
        let program = {
            let vars = &self.frames[0].vars;
            parse(src, &|name| vars.contains_key(name))
        };
        let program = program.map_err(|e| self.locate_parse_error(e, None, src))?;
        let source = Arc::new(make_source(None, src.to_string(), program));
        self.frames[0].source = source.clone();
        self.exec_block(&source.statements)?;
        Ok(())
    }

    /// 基本のワークスペースの変数を見て、式を 1 つ評価する（ワークスペースは変えない）。extra は、その式の中だけで足す変数
    /// （ブロック線図のブロックの式で、s を伝達関数の変数にするのに使う。同じ名前の変数より優先する）
    pub(crate) fn eval_in_base(&mut self, src: &str, extra: &[(&str, Value)]) -> Result<Value> {
        let mut vars = self.frames[0].vars.clone();
        for (name, value) in extra {
            vars.insert(name.to_string(), value.clone());
        }
        let program = parse(src, &|name| vars.contains_key(name)).map_err(|e| self.locate_parse_error(e, None, src))?;
        let expr = match program.statements.as_slice() {
            [Statement { stmt: Stmt::Expr(expr), .. }] if program.functions.is_empty() => expr.clone(),
            _ => bail!("式は 1 つの式にしてください（代入や複数の文は書けません）。", "Write a single expression (no assignments or multiple statements)."),
        };
        let source = Arc::new(make_source(None, src.to_string(), program));
        let frame = Frame { vars, source, function: None, nargin: 0, nargout: 1 };
        self.enter(frame)?;
        let result = self.eval_expr(&expr);
        self.leave();
        result
    }

    /// 式（の文字）に出てくる名前のうち、関数ではないもの（基本のワークスペースの変数か、まだ決まっていない名前）を、出てくる順に。
    /// 読めない式なら空（ブロック線図の応答パネルで、式の変数の入力欄を出すのに使う）
    pub(crate) fn expression_names(&mut self, src: &str) -> Vec<String> {
        let program = {
            let vars = &self.frames[0].vars;
            parse(src, &|name| vars.contains_key(name))
        };
        let Ok(program) = program else { return Vec::new() };
        let mut names: Vec<String> = Vec::new();
        for statement in &program.statements {
            if let Stmt::Expr(expr) = &statement.stmt {
                visit_names(expr, &mut |name| {
                    if !names.iter().any(|n| n == name) {
                        names.push(name.to_string());
                    }
                });
            }
        }
        names.retain(|name| self.frames[0].vars.contains_key(name) || !matches!(self.resolve(name), Ok(Some(_))));
        names
    }

    /// 基本のワークスペースの変数
    pub fn variables(&self) -> Vec<VarInfo> {
        self.frames[0]
            .vars
            .iter()
            .map(|(name, v)| VarInfo {
                name: name.clone(),
                class: v.class_name().into(),
                size: v.size_text(),
                value: display::preview(v),
            })
            .collect()
    }

    pub fn variable(&self, name: &str) -> Option<&Value> {
        self.frames[0].vars.get(name)
    }

    /// 基本のワークスペースに変数を入れる（ブロック線図の To Workspace）
    pub(crate) fn set_base_variable(&mut self, name: &str, value: Value) {
        self.frames[0].vars.insert(name.to_string(), value);
    }

    pub fn figure(&self, id: u32) -> Option<&Figure> {
        self.figures.get(id)
    }

    /// 画面で図を閉じたとき
    pub fn close_figure(&mut self, id: u32) {
        self.figures.close(id);
    }

    // ==== 変数（今の枠） ====

    fn frame(&self) -> &Frame {
        self.frames.last().expect("基本の枠はいつもある")
    }

    fn frame_mut(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("基本の枠はいつもある")
    }

    pub(crate) fn var(&self, name: &str) -> Option<&Value> {
        self.frame().vars.get(name)
    }

    fn has_var(&self, name: &str) -> bool {
        self.frame().vars.contains_key(name)
    }

    pub(crate) fn set_var(&mut self, name: &str, value: Value) {
        self.frame_mut().vars.insert(name.to_string(), value);
    }

    pub(crate) fn clear_vars(&mut self, names: &[String]) {
        let vars = &mut self.frame_mut().vars;
        if names.is_empty() {
            vars.clear();
        }
        for name in names {
            vars.remove(name);
        }
    }

    /// clear functions: 読んだファイルを忘れる（次に呼ぶときに読み直す）
    pub(crate) fn forget_files(&mut self) {
        self.files.entries.clear();
    }

    pub(crate) fn var_list(&self) -> Vec<(String, Value)> {
        self.frame().vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// 今の関数の nargin・nargout（基本のワークスペースでは None）
    pub(crate) fn arg_counts(&self) -> Option<(usize, usize)> {
        let frame = self.frame();
        frame.function.as_ref().map(|_| (frame.nargin, frame.nargout))
    }

    // ==== 出力 ====

    pub(crate) fn print(&mut self, text: impl Into<String>) {
        let text = text.into();
        match self.out.last_mut() {
            Some(Output::Text(last)) => last.push_str(&text),
            _ => self.out.push(Output::Text(text)),
        }
        self.maybe_flush();
    }

    pub(crate) fn warn(&mut self, message: impl Into<String>) {
        self.out.push(Output::Warning(tr!("警告: {}\n", "Warning: {}\n", message.into())));
        self.maybe_flush();
    }

    pub(crate) fn clear_output(&mut self) {
        self.out.clear();
        // すでに送った出力も消すよう、合図を送る
        if self.sink.is_some() {
            self.out.push(Output::Clear);
            self.flush();
        }
    }

    fn show(&mut self, name: &str, value: &Value) {
        let text = display::named(name, value, self.format);
        self.print(text);
    }

    pub(crate) fn check_interrupt(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) { Err(Error::interrupted()) } else { Ok(()) }
    }

    // ==== エラーの場所 ====

    fn locate(&self, mut error: Error, span: Span) -> Error {
        let frame = self.frame();
        let file = frame.source.file.as_ref().map(|p| p.display().to_string());
        let location = Location::new(file, frame.function.clone(), &frame.source.text, span.start);
        match error.depth {
            None => {
                error.span.get_or_insert(span);
                error.location = Some(location);
                error.depth = Some(self.depth);
            }
            // 呼び出した関数の中で起きたエラー。呼び出した場所を経路に足す
            Some(depth) if self.depth < depth => {
                error.stack.push(location);
                error.depth = Some(self.depth);
            }
            Some(_) => {}
        }
        error
    }

    fn locate_parse_error(&self, mut error: Error, file: Option<&Path>, text: &str) -> Error {
        let at = error.span.map_or(0, |s| s.start);
        error.location = Some(Location::new(file.map(|p| p.display().to_string()), None, text, at));
        // ファイルの構文の誤りは、呼び出した場所も経路に足す
        error.depth = Some(if file.is_some() { self.depth + 1 } else { self.depth });
        error
    }

    // ==== 文 ====

    fn exec_block(&mut self, block: &[Statement]) -> Result<Flow> {
        for st in block {
            // 時間のかかる処理の前に出した出力も、待たずに画面に出す
            self.maybe_flush();
            if let Err(e) = self.check_interrupt() {
                return Err(self.locate(e, st.span));
            }
            match self.exec(st) {
                Ok(Flow::Normal) => {}
                Ok(flow) => return Ok(flow),
                Err(e) => return Err(self.locate(e, st.span)),
            }
        }
        Ok(Flow::Normal)
    }

    fn set_result(&mut self, values: Vec<Value>, display: bool) {
        if let Some(v) = values.into_iter().next() {
            if display {
                self.show("ans", &v);
            }
            self.set_var("ans", v);
        }
    }

    fn assign(&mut self, name: &str, value: Value, display: bool) {
        if display {
            self.show(name, &value);
        }
        self.set_var(name, value);
    }

    fn exec(&mut self, st: &Statement) -> Result<Flow> {
        match &st.stmt {
            Stmt::Expr(Expr::Ident(name)) if self.has_var(name) => {
                if st.display {
                    let value = self.frame().vars[name].clone();
                    self.show(name, &value);
                }
            }
            Stmt::Expr(expr) => {
                let values = self.eval_nargout(expr, 0)?;
                self.set_result(values, st.display);
            }
            Stmt::Command(name, args) => {
                let args = args.iter().map(|a| Value::from(Array::text(a))).collect();
                let values = self.call(name, args, 0)?;
                self.set_result(values, st.display);
            }
            Stmt::Assign(LValue::Var(name), rhs) => {
                let value = self.eval_expr(rhs)?;
                self.assign(name, value, st.display);
            }
            Stmt::Assign(LValue::Index(name, args), rhs) => self.assign_index(name, args, rhs, st.display)?,
            Stmt::MultiAssign(names, rhs) => {
                let values = self.eval_nargout(rhs, names.len())?;
                if values.len() < names.len() {
                    bail!("出力の数が多すぎます（{} 個を受けようとしましたが、{} 個しか返りません）。", "Too many outputs ({} requested, but only {} returned).", names.len(), values.len());
                }
                for (name, value) in names.iter().zip(values) {
                    if let Some(name) = name {
                        self.assign(name, value, st.display);
                    }
                }
            }
            Stmt::If { branches, otherwise } => {
                for (cond, body) in branches {
                    if self.condition(cond)? {
                        return self.exec_block(body);
                    }
                }
                if let Some(body) = otherwise {
                    return self.exec_block(body);
                }
            }
            Stmt::For { var, iter, body } => return self.exec_for(var, iter, body),
            Stmt::While { cond, body } => {
                while self.condition(cond)? {
                    self.check_interrupt()?;
                    match self.exec_block(body)? {
                        Flow::Break => break,
                        Flow::Return => return Ok(Flow::Return),
                        Flow::Normal | Flow::Continue => {}
                    }
                }
            }
            Stmt::Switch { subject, cases, otherwise } => {
                let subject = self.eval_expr(subject)?;
                for (values, body) in cases {
                    for value in values {
                        let value = self.eval_expr(value)?;
                        if switch_matches(&subject, &value) {
                            return self.exec_block(body);
                        }
                    }
                }
                if let Some(body) = otherwise {
                    return self.exec_block(body);
                }
            }
            Stmt::Try { body, var, catch } => match self.exec_block(body) {
                Ok(flow) => return Ok(flow),
                Err(e) if e.interrupted => return Err(e),
                Err(e) => {
                    if let Some(var) = var {
                        let exception = Exception { identifier: e.identifier.clone(), message: e.message.clone() };
                        self.set_var(var, Value::Exception(Arc::new(exception)));
                    }
                    self.last_error = Some(e);
                    return self.exec_block(catch);
                }
            },
            Stmt::Break => return Ok(Flow::Break),
            Stmt::Continue => return Ok(Flow::Continue),
            Stmt::Return => return Ok(Flow::Return),
        }
        Ok(Flow::Normal)
    }

    fn exec_for(&mut self, var: &str, iter: &Expr, body: &Block) -> Result<Flow> {
        // 範囲（1:n）は、行列を作らずに 1 つずつ数える
        if let Expr::Range(start, step, stop) = iter {
            let start = self.range_operand(start)?;
            let step = match step {
                Some(step) => self.range_operand(step)?,
                None => Some(1.0),
            };
            let stop = self.range_operand(stop)?;
            let (Some(start), Some(step), Some(stop)) = (start, step, stop) else { return Ok(Flow::Normal) };
            let range = RangeSpec::new(start, step, stop);
            for k in 0..range.len {
                self.check_interrupt()?;
                self.set_var(var, Array::scalar(range.value(k)).into());
                match self.exec_block(body)? {
                    Flow::Break => break,
                    Flow::Return => return Ok(Flow::Return),
                    Flow::Normal | Flow::Continue => {}
                }
            }
            return Ok(Flow::Normal);
        }
        // 行列なら列ごとに 1 回
        let value = self.eval_expr(iter)?;
        let Value::Array(a) = &value else {
            self.set_var(var, value.clone());
            return Ok(match self.exec_block(body)? {
                Flow::Return => Flow::Return,
                _ => Flow::Normal,
            });
        };
        for c in 0..a.cols {
            self.check_interrupt()?;
            self.set_var(var, index::column(a, c).into());
            match self.exec_block(body)? {
                Flow::Break => break,
                Flow::Return => return Ok(Flow::Return),
                Flow::Normal | Flow::Continue => {}
            }
        }
        Ok(Flow::Normal)
    }

    // if と while の条件。空なら偽、すべての要素が 0 でなければ真
    fn condition(&mut self, expr: &Expr) -> Result<bool> {
        let value = self.eval_expr(expr)?;
        let a = value.array()?;
        if a.is_empty() {
            return Ok(false);
        }
        for i in 0..a.numel() {
            if !ops::truth_c(a.c(i))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn assign_index(&mut self, name: &str, args: &[Expr], rhs: &Expr, display: bool) -> Result<()> {
        let rhs = self.eval_expr(rhs)?.into_array()?;
        let size = match self.var(name) {
            Some(Value::Array(a)) => (a.rows, a.cols),
            Some(other) => bail!("{} には添字で代入できません。", "Cannot assign to a {} with an index.", other.class_name()),
            None => (0, 0),
        };
        let subs = self.subscripts(args, size)?;
        let vars = &mut self.frame_mut().vars;
        if let Some(Value::Array(current)) = vars.get_mut(name) {
            // ほかから参照されていなければ、その場で書き換える
            index::assign(Arc::make_mut(current), true, &subs, rhs)?;
        } else {
            let mut fresh = Array::new(rhs.class, 0, 0, Vec::new());
            index::assign(&mut fresh, false, &subs, rhs)?;
            vars.insert(name.to_string(), fresh.into());
        }
        if display {
            let value = self.frame().vars[name].clone();
            self.show(name, &value);
        }
        Ok(())
    }

    // ==== 式 ====

    // 関数の呼び出しなら、出力を nargout 個求める（0 なら、返す値があれば 1 個）
    fn eval_nargout(&mut self, expr: &Expr, nargout: usize) -> Result<Vec<Value>> {
        match expr {
            Expr::Ident(name) if !self.has_var(name) => self.call(name, Vec::new(), nargout),
            Expr::Apply(base, args) => match &**base {
                Expr::Ident(name) => match self.var(name).cloned() {
                    None => {
                        let args = self.eval_args(args)?;
                        self.call(name, args, nargout)
                    }
                    Some(Value::Func(f)) => {
                        let args = self.eval_args(args)?;
                        self.call_handle(&f, args, nargout)
                    }
                    Some(_) => Ok(vec![self.eval_expr(expr)?]),
                },
                _ => Ok(vec![self.eval_expr(expr)?]),
            },
            _ => Ok(vec![self.eval_expr(expr)?]),
        }
    }

    // 値に添字を付ける（フィールドの値など、名前のない値）
    fn index_value(&mut self, value: Value, args: &[Expr]) -> Result<Value> {
        match value {
            Value::Array(a) => {
                let subs = self.subscripts(args, (a.rows, a.cols))?;
                Ok(index::read(&a, &subs)?.into())
            }
            Value::Func(f) => {
                let args = self.eval_args(args)?;
                match self.call_handle(&f, args, 1)?.into_iter().next() {
                    Some(v) => Ok(v),
                    None => bail!("関数ハンドル {} は値を返しません。", "The function handle {} returns no value.", f.text()),
                }
            }
            Value::Exception(_) => bail!("エラーの情報には添字を付けられません。", "An error object cannot be indexed."),
            value @ (Value::Tf(_) | Value::Record(_)) => {
                let subs = self.subscripts(args, (1, 1))?;
                index::read(&Array::scalar(0.0), &subs)?;
                Ok(value)
            }
        }
    }

    fn eval_args(&mut self, args: &[Expr]) -> Result<Vec<Value>> {
        args.iter()
            .map(|arg| match arg {
                Expr::Colon => Ok(Array::text(":").into()),
                _ => self.eval_expr(arg),
            })
            .collect()
    }

    pub(crate) fn eval_expr(&mut self, expr: &Expr) -> Result<Value> {
        Ok(match expr {
            Expr::Num(v) => Array::scalar(*v).into(),
            Expr::Imag(v) => Array::complex_scalar(crate::value::C64::new(0.0, *v)).into(),
            Expr::Str(s) => Array::text(s).into(),
            Expr::Ident(name) => match self.var(name) {
                Some(v) => v.clone(),
                None => return self.call_single(name, Vec::new()),
            },
            Expr::Colon => bail!("「:」だけの添字は、添字の中でだけ使えます。", "A bare ':' can only be used inside an index."),
            Expr::End => match self.end_stack.last() {
                Some(&n) => Array::scalar(n as f64).into(),
                None => bail!("「end」は変数の添字の中でだけ使えます。", "'end' can only be used inside the index of a variable."),
            },
            Expr::Tilde => bail!("「~」は、受けない出力の印として、代入の左辺でだけ使えます。", "'~' can only be used on the left side of an assignment, to ignore an output."),
            Expr::Unary(op, a) => match (op, self.eval_expr(a)?) {
                (crate::ast::UnOp::Neg, Value::Tf(tf)) => tf.neg().into(),
                (crate::ast::UnOp::Plus, value @ Value::Tf(_)) => value,
                (op, a) => ops::unary(*op, a.array()?)?.into(),
            },
            Expr::Binary(op @ (BinOp::AndAnd | BinOp::OrOr), a, b) => {
                let lhs = ops::scalar_truth(self.eval_expr(a)?.array()?, *op)?;
                // 左辺だけで決まれば、右辺は評価しない
                let result = match (op, lhs) {
                    (BinOp::AndAnd, false) => false,
                    (BinOp::OrOr, true) => true,
                    _ => ops::scalar_truth(self.eval_expr(b)?.array()?, *op)?,
                };
                Array::logical(result).into()
            }
            Expr::Binary(op, a, b) => {
                let a = self.eval_expr(a)?;
                let b = self.eval_expr(b)?;
                if matches!(a, Value::Tf(_)) || matches!(b, Value::Tf(_)) {
                    return crate::control::binary(*op, &a, &b);
                }
                let mut warnings = Vec::new();
                let result = ops::binary(*op, a.array()?, b.array()?, &mut warnings)?;
                for w in warnings {
                    self.warn(w);
                }
                result.into()
            }
            Expr::Postfix(PostOp::Transpose, a) => self.eval_expr(a)?.array()?.transpose().into(),
            Expr::Postfix(PostOp::CTranspose, a) => self.eval_expr(a)?.array()?.ctranspose().into(),
            Expr::Range(start, step, stop) => {
                let start = self.range_operand(start)?;
                let step = match step {
                    Some(step) => self.range_operand(step)?,
                    None => Some(1.0),
                };
                let stop = self.range_operand(stop)?;
                match (start, step, stop) {
                    (Some(a), Some(s), Some(b)) => ops::range(a, s, b).into(),
                    _ => Array::num(1, 0, Vec::new()).into(),
                }
            }
            Expr::Matrix(rows) => self.matrix(rows)?.into(),
            Expr::Apply(base, args) => {
                let name = match &**base {
                    Expr::Ident(name) => name,
                    // フィールドの値に添字を付ける（S.GainMargin(1)、G.num(end)）
                    Expr::Field(..) => {
                        let value = self.eval_expr(base)?;
                        return self.index_value(value, args);
                    }
                    _ => bail!("添字は変数の名前の後ろにだけ付けられます。", "Indices can only follow a variable name."),
                };
                match self.var(name).cloned() {
                    Some(Value::Array(a)) => {
                        let subs = self.subscripts(args, (a.rows, a.cols))?;
                        index::read(&a, &subs)?.into()
                    }
                    Some(Value::Func(f)) => {
                        let args = self.eval_args(args)?;
                        let values = self.call_handle(&f, args, 1)?;
                        match values.into_iter().next() {
                            Some(v) => v,
                            None => bail!("関数ハンドル {} は値を返しません。", "The function handle {} returns no value.", f.text()),
                        }
                    }
                    Some(Value::Exception(_)) => bail!("エラーの情報には添字を付けられません。", "An error object cannot be indexed."),
                    // 1 入力 1 出力の伝達関数と 1×1 の構造体は、G(1) や G(1, 1) で自分自身
                    Some(value @ (Value::Tf(_) | Value::Record(_))) => {
                        let subs = self.subscripts(args, (1, 1))?;
                        index::read(&Array::scalar(0.0), &subs)?;
                        value
                    }
                    None => {
                        let args = self.eval_args(args)?;
                        return self.call_single(name, args);
                    }
                }
            }
            Expr::Field(base, field) => {
                let value = self.eval_expr(base)?;
                match (&value, field.as_str()) {
                    (Value::Exception(e), "message") => Array::text(&e.message).into(),
                    (Value::Exception(e), "identifier") => Array::text(&e.identifier).into(),
                    (Value::Exception(_), other) => {
                        bail!("エラーの情報には「{other}」はありません（message と identifier を読めます）。", "An error object has no '{other}' (you can read message and identifier).")
                    }
                    (Value::Record(r), name) => match r.get(name) {
                        Some(v) => v.clone(),
                        None => {
                            let names: Vec<&str> = r.fields.iter().map(|(k, _)| k.as_str()).collect();
                            bail!("構造体にフィールド「{name}」はありません（{}）。", "The struct has no field '{name}' ({}).", names.join(crate::lang::pick("、", ", ")))
                        }
                    },
                    (Value::Tf(tf), "num" | "Numerator") => Array::row(tf.num.clone()).into(),
                    (Value::Tf(tf), "den" | "Denominator") => Array::row(tf.den.clone()).into(),
                    (Value::Tf(tf), "Ts") => Array::scalar(tf.ts.unwrap_or(0.0)).into(),
                    (Value::Tf(_), other) => {
                        bail!("伝達関数には「{other}」はありません（num、den、Ts を読めます）。", "A transfer function has no '{other}' (you can read num, den and Ts).")
                    }
                    _ => bail!("{} にはフィールドがありません（.{field}）。", "A {} has no fields (.{field}).", value.class_name()),
                }
            }
            Expr::AnonFn(def) => {
                let captured = self.capture(def);
                let source = self.frame().source.clone();
                Value::Func(Arc::new(FuncHandle::Anonymous { def: def.clone(), captured, source }))
            }
            Expr::FuncRef(name) => {
                let source = Some(self.frame().source.clone());
                Value::Func(Arc::new(FuncHandle::Named { name: name.clone(), source }))
            }
        })
    }

    // 無名関数の本体で使う変数のうち、今あるものの値を写しておく
    fn capture(&self, def: &AnonFn) -> BTreeMap<String, Value> {
        let mut names = BTreeSet::new();
        free_names(&def.body, &mut names);
        names
            .into_iter()
            .filter(|name| !def.params.contains(name))
            .filter_map(|name| self.var(&name).map(|v| (name, v.clone())))
            .collect()
    }

    // 範囲の両端と刻み。空なら None（結果は空の範囲）。行列なら先頭の要素を使う（MATLAB と同じ）
    fn range_operand(&mut self, expr: &Expr) -> Result<Option<f64>> {
        Ok(self.eval_expr(expr)?.array()?.data.first().copied())
    }

    fn subscripts(&mut self, args: &[Expr], (rows, cols): (usize, usize)) -> Result<Vec<Sub>> {
        let n = args.len();
        let mut subs = Vec::with_capacity(n);
        for (k, arg) in args.iter().enumerate() {
            if let Expr::Colon = arg {
                subs.push(Sub::All);
                continue;
            }
            let end = match (n, k) {
                (1, _) => rows * cols,
                (_, 0) => rows,
                (_, 1) => cols,
                _ => 1,
            };
            self.end_stack.push(end);
            let value = self.eval_expr(arg);
            self.end_stack.pop();
            subs.push(index::to_sub(value?.array()?)?);
        }
        Ok(subs)
    }

    fn matrix(&mut self, rows: &[Vec<Expr>]) -> Result<Array> {
        let mut stacked = Vec::with_capacity(rows.len());
        for row in rows {
            let mut items = Vec::with_capacity(row.len());
            for element in row {
                let value = self.eval_expr(element)?;
                if !matches!(value, Value::Array(_)) {
                    bail!("{} は行列に並べられません。", "A {} cannot be put in a matrix.", value.class_name());
                }
                items.push(value.into_array()?);
            }
            stacked.push(concat_h(items)?);
        }
        concat_v(stacked)
    }

    // ==== 呼び出し ====

    fn resolve(&mut self, name: &str) -> Result<Option<Target>> {
        let source = self.frame().source.clone();
        if let Some(target) = local_function(&source, name) {
            return Ok(Some(target));
        }
        let dirs: Vec<PathBuf> = std::iter::once(self.cwd.clone()).chain(self.search_path.iter().cloned()).collect();
        for dir in dirs {
            if let Some(source) = self.load_file(&dir.join(format!("{name}.m")))? {
                return Ok(Some(if source.function_file {
                    Target::User(source.functions[0].clone(), source)
                } else {
                    Target::Script(source)
                }));
            }
        }
        Ok(builtins::lookup(name).map(Target::Builtin))
    }

    /// 名前で呼んだときに使う、自分で書いた関数・スクリプトのファイルの中身（help の説明に使う）。組み込み関数やファイルがなければ None
    pub(crate) fn user_file_text(&mut self, name: &str) -> Option<String> {
        match self.resolve(name) {
            Ok(Some(Target::User(_, source) | Target::Script(source))) => Some(source.text.clone()),
            _ => None,
        }
    }

    /// 名前の種類（exist の結果）: 1 変数、2 ファイル、5 組み込み関数、7 フォルダ、0 なし
    pub(crate) fn exists(&mut self, name: &str) -> Result<u8> {
        if self.has_var(name) {
            return Ok(1);
        }
        if !name.contains(['/', '\\', '.']) {
            match self.resolve(name)? {
                Some(Target::User(..) | Target::Script(_)) => return Ok(2),
                Some(Target::Builtin(_)) => return Ok(5),
                None => {}
            }
        }
        // ファイルやフォルダの名前（現在のフォルダから見る）
        let path = self.cwd.join(name);
        Ok(if path.is_file() {
            2
        } else if path.is_dir() {
            7
        } else {
            0
        })
    }

    fn load_file(&mut self, path: &Path) -> Result<Option<Arc<Source>>> {
        let generation = self.files.generation;
        if let Some(entry) = self.files.entries.get(path)
            && entry.checked == generation
        {
            return Ok(entry.source.clone());
        }
        let meta = std::fs::metadata(path).ok().filter(|m| m.is_file());
        let modified = meta.as_ref().and_then(|m| m.modified().ok());
        if let Some(entry) = self.files.entries.get_mut(path)
            && entry.modified == modified
            && entry.source.is_some() == meta.is_some()
        {
            entry.checked = generation;
            return Ok(entry.source.clone());
        }
        let source = match meta {
            Some(_) => Some(Arc::new(self.read_source(path)?)),
            None => None,
        };
        let entry = CachedFile { checked: generation, modified, source: source.clone() };
        self.files.entries.insert(path.to_path_buf(), entry);
        Ok(source)
    }

    fn read_source(&self, path: &Path) -> Result<Source> {
        let bytes = std::fs::read(path).map_err(|e| Error::new(tr!("ファイル「{}」を読めません: {e}", "Cannot read the file '{}': {e}", path.display())))?;
        let (text, _) = crate::text::decode_text(&bytes);
        let program = parse(&text, &|_| false).map_err(|e| self.locate_parse_error(e, Some(path), &text))?;
        Ok(make_source(Some(path.to_path_buf()), text, program))
    }

    pub(crate) fn call(&mut self, name: &str, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
        match self.resolve(name)? {
            Some(Target::User(function, source)) => self.call_user(&function, source, args, nargout),
            Some(Target::Script(source)) => {
                if !args.is_empty() || nargout > 0 {
                    bail!("「{name}」はスクリプトなので、引数や戻り値は使えません。", "'{name}' is a script, so it takes no arguments and returns no values.");
                }
                self.run_script(source)?;
                Ok(Vec::new())
            }
            Some(Target::Builtin(builtin)) => {
                // 複素数に対応していない組み込み関数に、複素数を渡さない（虚部を黙って捨てないように）
                if !builtins::accepts_complex(name) && args.iter().any(|v| matches!(v, Value::Array(a) if a.is_complex())) {
                    bail!("「{name}」は複素数に対応していません。real や imag で実部と虚部に分けてから渡してください。", "'{name}' does not support complex numbers. Split them into real and imaginary parts with real and imag.");
                }
                builtin(self, args, nargout)
            }
            None => bail!("変数または関数「{name}」が定義されていません。", "Undefined variable or function '{name}'."),
        }
    }

    fn call_single(&mut self, name: &str, args: Vec<Value>) -> Result<Value> {
        match self.call(name, args, 1)?.into_iter().next() {
            Some(v) => Ok(v),
            None => bail!("関数「{name}」は値を返しません。", "The function '{name}' returns no value."),
        }
    }

    pub(crate) fn call_handle(&mut self, f: &FuncHandle, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
        match f {
            FuncHandle::Named { name, source } => {
                if let Some(source) = source
                    && let Some(Target::User(function, source)) = local_function(source, name)
                {
                    return self.call_user(&function, source, args, nargout);
                }
                self.call(name, args, nargout)
            }
            FuncHandle::Anonymous { def, captured, source } => {
                if args.len() > def.params.len() {
                    bail!("無名関数 {} の引数が多すぎます（{} 個まで）。", "Too many arguments for the anonymous function {} (at most {}).", def.text, def.params.len());
                }
                let mut vars = captured.clone();
                for (param, value) in def.params.iter().zip(args) {
                    if param != "~" {
                        vars.insert(param.clone(), value);
                    }
                }
                let frame = Frame { vars, source: source.clone(), function: Some(def.text.clone()), nargin: 0, nargout };
                self.enter(frame)?;
                let result = stacker::maybe_grow(STACK_RED_ZONE, STACK_GROWTH, || self.eval_nargout(&def.body, nargout));
                self.leave();
                result
            }
        }
    }

    fn enter(&mut self, frame: Frame) -> Result<()> {
        if self.frames.len() > MAX_DEPTH {
            bail!("関数の呼び出しが深すぎます（{MAX_DEPTH} 段まで）。再帰が止まっていないかもしれません。", "Function calls are nested too deeply (at most {MAX_DEPTH} levels). The recursion may not stop.");
        }
        self.frames.push(frame);
        self.depth += 1;
        Ok(())
    }

    fn leave(&mut self) -> Frame {
        self.depth -= 1;
        self.frames.pop().expect("enter した枠がある")
    }

    fn call_user(&mut self, f: &Function, source: Arc<Source>, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
        if args.len() > f.params.len() {
            bail!("「{}」の引数が多すぎます（{} 個まで）。", "Too many arguments for '{}' (at most {}).", f.name, f.params.len());
        }
        if nargout > f.outputs.len() {
            bail!("「{}」の出力が多すぎます（{} 個まで）。", "Too many outputs for '{}' (at most {}).", f.name, f.outputs.len());
        }
        let nargin = args.len();
        let mut vars = BTreeMap::new();
        for (param, value) in f.params.iter().zip(args) {
            if param != "~" {
                vars.insert(param.clone(), value);
            }
        }
        self.enter(Frame { vars, source, function: Some(f.name.clone()), nargin, nargout })?;
        let result = stacker::maybe_grow(STACK_RED_ZONE, STACK_GROWTH, || self.exec_block(&f.body));
        let frame = self.leave();
        result?;
        let mut outputs = Vec::new();
        for (k, name) in f.outputs.iter().take(nargout.max(1)).enumerate() {
            match frame.vars.get(name) {
                Some(v) => outputs.push(v.clone()),
                None if k < nargout => bail!("「{}」の出力「{name}」に値が設定されていません。", "The output '{name}' of '{}' was not set.", f.name),
                None => break,
            }
        }
        Ok(outputs)
    }

    fn run_script(&mut self, source: Arc<Source>) -> Result<()> {
        let saved = std::mem::replace(&mut self.frame_mut().source, source.clone());
        self.depth += 1;
        let result = stacker::maybe_grow(STACK_RED_ZONE, STACK_GROWTH, || self.exec_block(&source.statements));
        self.depth -= 1;
        self.frame_mut().source = saved;
        result.map(|_| ())
    }

    /// run('file.m')。スクリプトならそのまま実行し、関数ファイルなら引数なしで呼ぶ
    pub(crate) fn run_file(&mut self, path: &Path) -> Result<()> {
        let path = if path.is_absolute() { path.to_path_buf() } else { self.cwd.join(path) };
        let path = if path.extension().is_none() { path.with_extension("m") } else { path };
        let Some(source) = self.load_file(&path)? else {
            bail!("ファイル「{}」がありません。", "The file '{}' does not exist.", path.display());
        };
        if source.function_file {
            let function = source.functions[0].clone();
            self.call_user(&function, source, Vec::new(), 0)?;
            return Ok(());
        }
        self.run_script(source)
    }
}

/// 構文の誤り（エディタで保存するときに確かめる）。誤りがなければ None
pub fn check_syntax(src: &str) -> Option<Error> {
    parse(src, &|_| false).err().map(|mut error| {
        let at = error.span.map_or(0, |s| s.start);
        error.location = Some(Location::new(None, None, src, at));
        error
    })
}

// 式に出てくる名前を、出てくる順に f に渡す（同じ名前は何度でも）
fn visit_names(expr: &Expr, f: &mut impl FnMut(&str)) {
    match expr {
        Expr::Ident(name) => f(name),
        Expr::Unary(_, a) | Expr::Postfix(_, a) | Expr::Field(a, _) => visit_names(a, f),
        Expr::Binary(_, a, b) => {
            visit_names(a, f);
            visit_names(b, f);
        }
        Expr::Range(a, step, b) => {
            visit_names(a, f);
            if let Some(step) = step {
                visit_names(step, f);
            }
            visit_names(b, f);
        }
        Expr::Matrix(rows) => rows.iter().flatten().for_each(|e| visit_names(e, f)),
        Expr::Apply(base, args) => {
            visit_names(base, f);
            args.iter().for_each(|e| visit_names(e, f));
        }
        Expr::AnonFn(def) => visit_names(&def.body, f),
        Expr::Num(_) | Expr::Imag(_) | Expr::Str(_) | Expr::Colon | Expr::End | Expr::Tilde | Expr::FuncRef(_) => {}
    }
}

// 無名関数の本体に出てくる名前
fn free_names(expr: &Expr, out: &mut BTreeSet<String>) {
    visit_names(expr, &mut |name| {
        out.insert(name.to_string());
    });
}

// switch の case に合うか。文字は文字列として、数値はスカラーとして比べる
fn switch_matches(subject: &Value, value: &Value) -> bool {
    let (Value::Array(s), Value::Array(v)) = (subject, value) else { return false };
    use crate::value::Class::Char;
    match (s.class == Char, v.class == Char) {
        (true, true) => s.to_text() == v.to_text(),
        (false, false) => s.is_scalar() && v.is_scalar() && s.data[0] == v.data[0],
        _ => false,
    }
}

// 連結の結果の型。文字が混ざれば文字、すべて論理値なら論理値、ほかは数値
fn concat_class(items: &[Array]) -> crate::value::Class {
    use crate::value::Class;
    if items.iter().any(|a| a.class == Class::Char) {
        Class::Char
    } else if !items.is_empty() && items.iter().all(|a| a.class == Class::Logical) {
        Class::Logical
    } else {
        Class::Double
    }
}

pub(crate) fn concat_h(items: Vec<Array>) -> Result<Array> {
    let class = concat_class(&items);
    let items: Vec<Array> = items.into_iter().filter(|a| !a.is_empty()).collect();
    let Some(first) = items.first() else { return Ok(Array::empty()) };
    let rows = first.rows;
    if let Some(bad) = items.iter().find(|a| a.rows != rows) {
        bail!("横に並べる行列の行の数が合いません（{} と {}）。", "The numbers of rows do not match for horizontal concatenation ({} and {}).", first.size_text(), bad.size_text());
    }
    let cols = items.iter().map(|a| a.cols).sum();
    let complex = items.iter().any(Array::is_complex);
    let imag = complex.then(|| items.iter().flat_map(|a| a.imag.clone().unwrap_or_else(|| vec![0.0; a.numel()])).collect());
    let data = items.into_iter().flat_map(|a| a.data).collect();
    Ok(Array { class, rows, cols, data, imag })
}

pub(crate) fn concat_v(items: Vec<Array>) -> Result<Array> {
    let class = concat_class(&items);
    let items: Vec<Array> = items.into_iter().filter(|a| !a.is_empty()).collect();
    let Some(first) = items.first() else { return Ok(Array::empty()) };
    if items.len() == 1 {
        return Ok(items.into_iter().next().expect("1 つある").with_class(class));
    }
    let cols = first.cols;
    if let Some(bad) = items.iter().find(|a| a.cols != cols) {
        bail!("縦に並べる行列の列の数が合いません（{} と {}）。", "The numbers of columns do not match for vertical concatenation ({} and {}).", first.size_text(), bad.size_text());
    }
    let rows: usize = items.iter().map(|a| a.rows).sum();
    let complex = items.iter().any(Array::is_complex);
    let mut data = Vec::with_capacity(rows * cols);
    let mut imag = complex.then(|| Vec::with_capacity(rows * cols));
    for c in 0..cols {
        for a in &items {
            let range = c * a.rows..(c + 1) * a.rows;
            data.extend_from_slice(&a.data[range.clone()]);
            if let Some(im) = &mut imag {
                match &a.imag {
                    Some(source) => im.extend_from_slice(&source[range]),
                    None => im.extend(std::iter::repeat_n(0.0, a.rows)),
                }
            }
        }
    }
    Ok(Array { class, rows, cols, data, imag })
}

/// 乱数（splitmix64 と Box–Muller）。結果は MATLAB とは一致しない
#[derive(Debug)]
pub struct Rng {
    state: u64,
    spare: Option<f64>,
}

impl Default for Rng {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed ^ 0x853C_49E6_748F_EA9B, spare: None }
    }

    /// (0, 1) の一様乱数
    pub fn uniform(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    /// 標準正規分布の乱数
    pub fn normal(&mut self) -> f64 {
        if let Some(x) = self.spare.take() {
            return x;
        }
        let (u, v) = (self.uniform(), self.uniform());
        let r = (-2.0 * u.ln()).sqrt();
        let theta = 2.0 * std::f64::consts::PI * v;
        self.spare = Some(r * theta.sin());
        r * theta.cos()
    }
}
