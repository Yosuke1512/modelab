// modelab のアプリ本体。画面からの依頼（コマンド）をインタプリタのスレッドに渡し、
// plot などで変わった図を、図のウィンドウに開く・送る。

mod engine;
mod files;

use engine::{Engine, EvalReply, FigureChange, FigureView, VariableSlice};
use modelab_lang::{Output, VarInfo};
use serde::Serialize;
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
    let evaluated = engine
        .eval(code, move |seq, items| {
            let _ = output.send(OutputChunk { seq, items });
        })
        .await?;
    for change in evaluated.figures {
        apply_figure_change(&app, &engine, change)?;
    }
    Ok(evaluated.reply)
}

#[tauri::command]
fn interrupt(engine: State<'_, Engine>) {
    engine.interrupt();
}

#[tauri::command]
async fn variables(engine: State<'_, Engine>) -> Result<Vec<VarInfo>, String> {
    engine.variables().await
}

#[tauri::command]
async fn complete(prefix: String, engine: State<'_, Engine>) -> Result<Vec<String>, String> {
    engine.complete(prefix).await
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

fn apply_figure_change(app: &AppHandle, engine: &Engine, change: FigureChange) -> Result<(), String> {
    match change {
        FigureChange::Updated(figure) => {
            let id = figure.id;
            let view = engine.store_figure(figure);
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
                    .map_err(|e| format!("図のウィンドウを開けません: {e}"))?;
            }
        }
        FigureChange::Closed(id) => {
            engine.remove_figure(id);
            if let Some(window) = app.get_webview_window(&figure_label(id)) {
                window.destroy().map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Engine::spawn())
        .on_window_event(|window, event| {
            // 図のウィンドウを手で閉じたら、インタプリタからも図を消す（次の plot は新しい図に描く）
            if let WindowEvent::Destroyed = event
                && let Some(id) = window.label().strip_prefix(FIGURE_PREFIX).and_then(|s| s.parse().ok())
            {
                window.state::<Engine>().close_figure(id);
            }
        })
        .invoke_handler(tauri::generate_handler![
            eval,
            interrupt,
            variables,
            complete,
            variable_slice,
            get_cwd,
            set_cwd,
            get_figure,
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
        .expect("modelab を起動できません");
}
