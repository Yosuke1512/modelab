// インタプリタのスレッド。ワークスペースを持つのはこのスレッドだけで、
// コンソールなどからの依頼をキューで受けて、順に処理する。

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;

use modelab_lang::{Error, Figure, FigureEvent, Interp, Output, VarInfo};
use serde::Serialize;
use tokio::sync::oneshot;

/// コンソールに返す、1 回の実行の結果
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalReply {
    pub output: Vec<Output>,
    pub error: Option<Error>,
    pub clear_console: bool,
    pub variables: Vec<VarInfo>,
}

/// 画面に送る図。revision は更新のたびに増える（古いデータで上書きしないように）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureView {
    #[serde(flatten)]
    pub figure: Figure,
    pub revision: u64,
}

pub enum FigureChange {
    Updated(Figure),
    Closed(u32),
}

pub struct Evaluated {
    pub reply: EvalReply,
    pub figures: Vec<FigureChange>,
}

enum Job {
    Eval { code: String, reply: oneshot::Sender<Evaluated> },
    Variables { reply: oneshot::Sender<Vec<VarInfo>> },
    CloseFigure { id: u32 },
}

pub struct Engine {
    jobs: mpsc::Sender<Job>,
    // 実行中の処理を止める合図（キューを通さずに立てる）
    interrupt: Arc<AtomicBool>,
    // 図のウィンドウが開いたときに読む、最新の図
    figures: Mutex<HashMap<u32, FigureView>>,
    revision: AtomicU64,
}

const STOPPED: &str = "インタプリタのスレッドが止まっています。アプリを起動し直してください。";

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
                    match job {
                        Job::Eval { code, reply } => {
                            let _ = reply.send(evaluate(&mut interp, &code));
                        }
                        Job::Variables { reply } => {
                            let _ = reply.send(interp.variables());
                        }
                        Job::CloseFigure { id } => interp.close_figure(id),
                    }
                }
            })
            .expect("インタプリタのスレッドを起動できません");
        Self { jobs, interrupt, figures: Mutex::new(HashMap::new()), revision: AtomicU64::new(0) }
    }

    pub async fn eval(&self, code: String) -> Result<Evaluated, String> {
        let (reply, result) = oneshot::channel();
        self.jobs.send(Job::Eval { code, reply }).map_err(|_| STOPPED.to_string())?;
        result.await.map_err(|_| STOPPED.to_string())
    }

    pub async fn variables(&self) -> Result<Vec<VarInfo>, String> {
        let (reply, result) = oneshot::channel();
        self.jobs.send(Job::Variables { reply }).map_err(|_| STOPPED.to_string())?;
        result.await.map_err(|_| STOPPED.to_string())
    }

    /// 実行中の処理を止める（Ctrl+C）
    pub fn interrupt(&self) {
        self.interrupt.store(true, Ordering::Relaxed);
    }

    /// 図のウィンドウを閉じたので、インタプリタからも図を消す
    pub fn close_figure(&self, id: u32) {
        self.lock_figures().remove(&id);
        let _ = self.jobs.send(Job::CloseFigure { id });
    }

    pub fn store_figure(&self, figure: Figure) -> FigureView {
        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let view = FigureView { figure, revision };
        self.lock_figures().insert(view.figure.id, view.clone());
        view
    }

    pub fn remove_figure(&self, id: u32) {
        self.lock_figures().remove(&id);
    }

    pub fn figure(&self, id: u32) -> Option<FigureView> {
        self.lock_figures().get(&id).cloned()
    }

    fn lock_figures(&self) -> std::sync::MutexGuard<'_, HashMap<u32, FigureView>> {
        self.figures.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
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
            let error = Error::new(format!("内部エラーが起きました（{detail}）。ワークスペースは保たれています。"));
            let reply = EvalReply { output: Vec::new(), error: Some(error), clear_console: false, variables: interp.variables() };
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
        error: outcome.error,
        clear_console: outcome.clear_console,
        variables: interp.variables(),
    };
    Evaluated { reply, figures }
}
