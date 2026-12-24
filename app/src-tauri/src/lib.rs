// modelab のアプリ本体。画面からの依頼（コマンド）をインタプリタのスレッドに渡し、
// plot などで変わった図を、図のウィンドウに開く・送る。

mod engine;
mod files;
mod recovery;
mod settings;

use std::path::Path;
use std::sync::{Arc, Mutex};

use engine::{Engine, EvalReply, FigureChange, FigureStore, FigureView, NumericView, VariableSlice};
use modelab_lang::diagram::{Derivation, Place, SignalRef};
use modelab_lang::lang::{self, Lang};
use modelab_lang::{Output, Tf, VarInfo, analysis, tr};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const FIGURE_PREFIX: &str = "figure-";

fn figure_label(id: u32) -> String {
    format!("{FIGURE_PREFIX}{id}")
}

/// 実行中に送る出力のかたまり。seq は 0 から順に増える
#[derive(Clone, Serialize)]
struct OutputChunk {
    seq: usize,
    items: Vec<Output>,
}

#[tauri::command]
async fn eval(code: String, output: Channel<OutputChunk>, engine: State<'_, Engine>, app: AppHandle) -> Result<EvalReply, String> {
    let store = engine.figure_store();
    let figure_app = app.clone();
    let evaluated = engine
        .eval(
            code,
            move |seq, items| {
                let _ = output.send(OutputChunk { seq, items });
            },
            // drawnow や pause で、実行の途中でも図を描き直す
            move |changes| {
                for change in changes {
                    let _ = apply_figure_change(&figure_app, &store, change);
                }
            },
        )
        .await?;
    let store = engine.figure_store();
    for change in evaluated.figures {
        apply_figure_change(&app, &store, change)?;
    }
    Ok(evaluated.reply)
}

#[tauri::command]
fn interrupt(engine: State<'_, Engine>) {
    engine.interrupt();
}

/// 図（JSON）の入力から出力への伝達関数を、メイソンの公式で記号の形にする（途中経過と、強調表示する要素つき）
#[tauri::command]
fn derive_diagram(diagram: String, input: String, target: SignalRef) -> Result<Derivation, String> {
    let parsed = modelab_lang::diagram::parse(&diagram).map_err(|e| e.message.clone())?;
    Ok(modelab_lang::diagram::derive(&parsed, &input, &target))
}

/// 図の伝達関数の数値の形（ブロックの式をワークスペースで評価する）。file は図のファイル（まだ保存していなければなし）、
/// dir は中身の図を探すフォルダ（file がなければ使う）
#[tauri::command]
async fn diagram_numeric(diagram: String, input: String, target: SignalRef, file: Option<String>, dir: String, engine: State<'_, Engine>) -> Result<NumericView, String> {
    let place = match file {
        Some(file) => Place::of_file(std::path::Path::new(&file)),
        None => Place::in_dir(std::path::Path::new(&dir)),
    };
    engine.diagram_numeric(diagram, input, target, place).await
}

/// 応答パネルに渡す伝達関数（数値の形の係数）
#[derive(Debug, Deserialize)]
struct TfInput {
    num: Vec<f64>,
    den: Vec<f64>,
    ts: Option<f64>,
}

impl TfInput {
    fn tf(&self) -> Result<Tf, String> {
        Tf::new(self.num.clone(), self.den.clone(), self.ts).map_err(|e| e.message.clone())
    }
}

#[tauri::command]
fn tf_bode(tf: TfInput, wmin: f64, wmax: f64) -> Result<analysis::BodeData, String> {
    analysis::bode(&tf.tf()?, wmin, wmax).map_err(|e| e.message.clone())
}

#[tauri::command]
fn tf_nyquist(tf: TfInput, wmin: f64, wmax: f64) -> Result<analysis::NyquistData, String> {
    analysis::nyquist(&tf.tf()?, wmin, wmax).map_err(|e| e.message.clone())
}

#[tauri::command]
fn tf_time(tf: TfInput, kind: analysis::ResponseKind, t_end: f64) -> Result<analysis::TimeData, String> {
    analysis::time_response(&tf.tf()?, kind, t_end).map_err(|e| e.message.clone())
}

#[tauri::command]
fn tf_simulate(tf: TfInput, t: Vec<f64>, u: Vec<f64>) -> Result<Vec<f64>, String> {
    analysis::simulate(&tf.tf()?, &t, &u).map_err(|e| e.message.clone())
}

#[tauri::command]
async fn variables(engine: State<'_, Engine>) -> Result<Vec<VarInfo>, String> {
    engine.variables().await
}

#[tauri::command]
async fn complete(prefix: String, engine: State<'_, Engine>) -> Result<Vec<String>, String> {
    engine.complete(prefix).await
}

/// パスの補完（コンソールの Tab。cd Doc → cd Documents/）
#[tauri::command]
async fn complete_path(token: String, dirs_only: bool, engine: State<'_, Engine>) -> Result<Vec<String>, String> {
    engine.complete_path(token, dirs_only).await
}

#[tauri::command]
async fn variable_slice(
    name: String,
    row: usize,
    col: usize,
    rows: usize,
    cols: usize,
    engine: State<'_, Engine>,
) -> Result<Option<VariableSlice>, String> {
    engine.slice(name, row, col, rows, cols).await
}

#[tauri::command]
async fn get_cwd(engine: State<'_, Engine>) -> Result<String, String> {
    engine.cwd().await
}

#[tauri::command]
async fn set_cwd(path: String, engine: State<'_, Engine>) -> Result<String, String> {
    engine.set_cwd(path).await
}

#[tauri::command]
fn get_figure(id: u32, engine: State<'_, Engine>) -> Option<FigureView> {
    engine.figure(id)
}

/// 表示の言語（画面の設定。エラー・警告・help の言語になる）
#[tauri::command]
fn set_language(language: String) {
    lang::set_language(if language == "en" { Lang::En } else { Lang::Ja });
}

#[tauri::command]
fn get_language() -> &'static str {
    match lang::language() {
        Lang::Ja => "ja",
        Lang::En => "en",
    }
}

/// 起動したときにコマンドラインで渡されたファイル（エクスプローラーで .mld をダブルクリックしたときなど）。画面が読み終わってから 1 回だけ渡す
struct StartupFiles(Mutex<Vec<String>>);

/// コマンドラインの引数のうち、開けるファイル（.mld と .m）の絶対パス。相対パスは cwd から
fn file_args(args: &[String], cwd: &Path) -> Vec<String> {
    args.iter()
        .filter(|arg| !arg.starts_with('-'))
        .map(|arg| cwd.join(arg))
        .filter(|path| {
            let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
            path.is_file() && matches!(ext.as_deref(), Some("mld" | "m"))
        })
        .map(|path| path.display().to_string())
        .collect()
}

#[tauri::command]
fn take_startup_files(files: State<'_, StartupFiles>) -> Vec<String> {
    std::mem::take(&mut *files.0.lock().unwrap_or_else(|e| e.into_inner()))
}

/// 授業のサンプル（インストールしたフォルダの samples）を、ドキュメントの modelab/samples に写して、その場所を返す。
/// もうあるファイルは上書きしない（書き換えたサンプルを消さない。元に戻したいときは、そのファイルを消してからもう一度開く）
#[tauri::command]
fn open_samples(app: AppHandle) -> Result<String, String> {
    let source = app.path().resource_dir().map_err(|e| e.to_string())?.join("samples");
    let documents = app.path().document_dir().or_else(|_| app.path().home_dir().map(|home| home.join("Documents"))).map_err(|e| e.to_string())?;
    let dest = documents.join("modelab").join("samples");
    copy_missing(&source, &dest).map_err(|e| tr!("サンプルを写せません（{}）: {e}", "Cannot copy the samples ({}): {e}", dest.display()))?;
    Ok(dest.display().to_string())
}

// source のファイルのうち、dest にないものを写す
fn copy_missing(source: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        if entry.file_type()?.is_file() && !target.exists() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// 画像のファイルを書く（図の PNG・SVG の保存）
#[tauri::command]
fn write_binary_file(path: String, bytes: Vec<u8>) -> Result<(), String> {
    std::fs::write(&path, bytes).map_err(|e| tr!("ファイルに書けません「{path}」: {e}", "Cannot write the file '{path}': {e}"))
}

fn apply_figure_change(app: &AppHandle, store: &Arc<FigureStore>, change: FigureChange) -> Result<(), String> {
    match change {
        FigureChange::Updated(figure) => {
            let id = figure.id;
            let view = store.store(figure);
            let label = figure_label(id);
            if app.get_webview_window(&label).is_some() {
                app.emit("figure-updated", &view).map_err(|e| e.to_string())?;
            } else {
                // 開いたウィンドウは、get_figure で今の図を読む
                let url = WebviewUrl::App(format!("index.html#figure={id}").into());
                WebviewWindowBuilder::new(app, &label, url)
                    .title(format!("Figure {id}"))
                    .inner_size(640.0, 480.0)
                    .build()
                    .map_err(|e| tr!("図のウィンドウを開けません: {e}", "Cannot open the figure window: {e}"))?;
            }
        }
        FigureChange::Closed(id) => {
            store.remove(id);
            if let Some(window) = app.get_webview_window(&figure_label(id)) {
                window.destroy().map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let startup = file_args(&args, &std::env::current_dir().unwrap_or_default());
    let builder = tauri::Builder::default();
    // 2 つ目の起動は、開くファイルを起動しているアプリに渡して、そのウィンドウを前に出す（ほかのプラグインより先に入れる）
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
        let files = file_args(argv.get(1..).unwrap_or_default(), Path::new(&cwd));
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        let _ = app.emit_to("main", "open-files", files);
    }));
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(Engine::spawn())
        .manage(StartupFiles(Mutex::new(startup)))
        .on_window_event(|window, event| {
            // 図のウィンドウを手で閉じたら、インタプリタからも図を消す（次の plot は新しい図に描く）
            if let WindowEvent::Destroyed = event
                && let Some(id) = window.label().strip_prefix(FIGURE_PREFIX).and_then(|s| s.parse().ok())
            {
                window.state::<Engine>().close_figure(id);
            }
            // メインウィンドウを閉じた（普通に終わった）ら、復旧用のファイルは要らない（保存していない変更は、閉じる前に確かめている）
            if let WindowEvent::Destroyed = event
                && window.label() == "main"
            {
                recovery::clear_on_exit(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            eval,
            interrupt,
            variables,
            complete,
            complete_path,
            variable_slice,
            get_cwd,
            set_cwd,
            get_figure,
            set_language,
            get_language,
            take_startup_files,
            open_samples,
            recovery::recovery_write,
            recovery::recovery_remove,
            recovery::recovery_list,
            recovery::recovery_clear,
            settings::load_settings,
            write_binary_file,
            derive_diagram,
            diagram_numeric,
            tf_bode,
            tf_nyquist,
            tf_time,
            tf_simulate,
            files::list_dir,
            files::read_text_file,
            files::write_text_file,
            files::file_modified,
            files::create_file,
            files::create_dir,
            files::rename_path,
            files::trash_path,
            files::check_syntax,
        ])
        .run(tauri::generate_context!())
        .expect("modelab を起動できません (cannot start modelab)");
}

#[cfg(test)]
mod tests {
    use super::{copy_missing, file_args};

    #[test]
    fn copy_missing_keeps_edited_files() {
        let base = std::env::temp_dir().join(format!("modelab-samples-{}", std::process::id()));
        let (source, dest) = (base.join("source"), base.join("dest"));
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("a.m"), "new").unwrap();
        std::fs::write(source.join("b.mld"), "b").unwrap();
        copy_missing(&source, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join("b.mld")).unwrap(), "b");
        // 書き換えたファイルは、もう一度写しても残る
        std::fs::write(dest.join("a.m"), "edited").unwrap();
        copy_missing(&source, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join("a.m")).unwrap(), "edited");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn file_args_pick_diagrams_and_scripts() {
        let dir = std::env::temp_dir().join(format!("modelab-args-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["a.mld", "b.m", "c.txt", "sub/D.MLD"] {
            std::fs::write(dir.join(name), "").unwrap();
        }
        let absolute = dir.join("b.m").display().to_string();
        let args: Vec<String> = ["a.mld", &absolute, "c.txt", "missing.mld", "--flag", "sub/D.MLD"].iter().map(|s| s.to_string()).collect();
        let files = file_args(&args, &dir);
        let expected: Vec<String> = [dir.join("a.mld"), dir.join("b.m"), dir.join("sub/D.MLD")].iter().map(|p| p.display().to_string()).collect();
        assert_eq!(files, expected);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
