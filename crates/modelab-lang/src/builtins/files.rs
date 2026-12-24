// フォルダとファイルの組み込み関数（現在のフォルダ、検索パス、スクリプトの実行）。

use std::path::{Component, Path, PathBuf};

use super::{Builtin, arity, none, one, text, texts};
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::value::{Array, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("cd", cd),
    ("pwd", pwd),
    ("ls", ls),
    ("dir", ls),
    ("addpath", addpath),
    ("rmpath", rmpath),
    ("path", path),
    ("run", run),
    ("open", open),
    ("edit", edit),
];

/// 現在のフォルダから見たパス（~ はホームフォルダ）
pub(crate) fn resolve_path(interp: &Interp, path: &str) -> PathBuf {
    let path = match path.strip_prefix("~") {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => match home_dir() {
            Some(home) => home.join(rest.trim_start_matches(['/', '\\'])),
            None => PathBuf::from(path),
        },
        _ => PathBuf::from(path),
    };
    if path.is_absolute() { path } else { interp.cwd.join(path) }
}

// ホームのフォルダ（Linux は HOME、Windows は USERPROFILE）
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).filter(|home| !home.as_os_str().is_empty())
}

// 「..」と「.」を、文字の上で取り除いたパス。リンク（シンボリックリンク）はたどらない（Linux のシェルの cd と同じく、
// リンクのフォルダに入って cd .. すると、リンクの親に戻る）。いちばん上のフォルダより上には行かない
pub(super) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

// cd は Linux のシェルと同じ: cd フォルダ、cd ..、cd（ホームへ）、cd ~、cd -（前にいたフォルダへ戻り、移った先を表示する）。
// 値を受けるときは MATLAB と同じ: p = cd は今のフォルダ（フォルダは変えない）、old = cd(フォルダ) は移る前のフォルダ
fn cd(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("cd", &args, 0, 1)?;
    let old = interp.cwd.display().to_string();
    let Some(arg) = args.first() else {
        if nargout > 0 {
            return one(Array::text(&old));
        }
        let Some(home) = home_dir() else { bail!("ホームのフォルダが分かりません（HOME も USERPROFILE もありません）。", "Cannot find the home folder (neither HOME nor USERPROFILE is set).") };
        interp.set_cwd(home)?;
        return none();
    };
    let target = text(arg, pick("cd のフォルダ", "the folder in cd"))?;
    if target == "-" {
        let Some(previous) = interp.previous_cwd.clone() else { bail!("cd -: 前にいたフォルダがありません。", "cd -: there is no previous folder.") };
        interp.set_cwd(previous)?;
        if nargout == 0 {
            let cwd = interp.cwd.display().to_string();
            interp.print(format!("{cwd}\n"));
        }
    } else {
        let dir = normalize(&resolve_path(interp, &target));
        interp.set_cwd(dir)?;
    }
    if nargout > 0 {
        return one(Array::text(&old));
    }
    none()
}

fn pwd(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("pwd", &args, 0, 0)?;
    // MATLAB と同じく、戻り値を受けなくても ans に入れて表示する
    one(Array::text(&interp.cwd.display().to_string()))
}

fn ls(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("ls", &args, 0, 1)?;
    let dir = match args.first() {
        Some(arg) => resolve_path(interp, &text(arg, pick("ls のフォルダ", "the folder in ls"))?),
        None => interp.cwd.clone(),
    };
    let entries = std::fs::read_dir(&dir).or_else(|e| bail!("フォルダ「{}」を読めません: {e}", "Cannot read the folder '{}': {e}", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().is_ok_and(|t| t.is_dir()) { format!("{name}/") } else { name }
        })
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    if !names.is_empty() {
        interp.print(format!("{}\n\n", names.join("  ")));
    }
    none()
}

fn addpath(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("addpath", &args, 1, usize::MAX)?;
    for dir in texts("addpath", &args)? {
        if dir == "-end" || dir == "-begin" {
            continue;
        }
        let dir = normalize(&resolve_path(interp, &dir));
        if !dir.is_dir() {
            interp.warn(tr!("フォルダ「{}」がありません。", "The folder '{}' does not exist.", dir.display()));
            continue;
        }
        interp.search_path.retain(|p| p != &dir);
        interp.search_path.insert(0, dir);
    }
    none()
}

fn rmpath(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("rmpath", &args, 1, usize::MAX)?;
    for dir in texts("rmpath", &args)? {
        let dir = normalize(&resolve_path(interp, &dir));
        interp.search_path.retain(|p| p != &dir);
    }
    none()
}

fn path(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("path", &args, 0, 0)?;
    let dirs: Vec<String> = interp.search_path.iter().map(|p| p.display().to_string()).collect();
    if nargout > 0 {
        let separator = if cfg!(windows) { ";" } else { ":" };
        return one(Array::text(&dirs.join(separator)));
    }
    let mut s = tr!("検索パス（現在のフォルダの次に探す）:\n\n", "Search path (searched after the current folder):\n\n");
    for dir in &dirs {
        s.push_str(&format!("  {dir}\n"));
    }
    s.push('\n');
    interp.print(s);
    none()
}

fn run(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("run", &args, 1, 1)?;
    let file = text(&args[0], pick("run のファイル", "the file in run"))?;
    let path = resolve_path(interp, &file);
    interp.run_file(&path)?;
    none()
}

// 文書のタブで開けるファイルの種類（スクリプト・関数と、ブロック線図）
fn openable(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["m", "mld", "json"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

// open file: スクリプト（.m）はエディタ、図（.mld、loop-canvas の .json）は図のエディタで開く。拡張子を省くと .m、.mld の順に探す
fn open(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("open", &args, 1, 1)?;
    let name = text(&args[0], pick("open のファイル", "the file in open"))?;
    let mut path = resolve_path(interp, &name);
    if !path.exists()
        && path.extension().is_none()
        && let Some(found) = ["m", "mld"].iter().map(|e| path.with_extension(e)).find(|p| p.exists())
    {
        path = found;
    }
    if !path.is_file() {
        bail!("ファイル「{}」がありません。", "The file '{}' does not exist.", path.display());
    }
    if !openable(&path) {
        bail!("open で開けるのは、スクリプト（.m）と図（.mld）です（{}）。", "open can open scripts (.m) and diagrams (.mld) ({}).", path.display());
    }
    interp.open_requests.push(normalize(&path));
    none()
}

// edit file: スクリプトをエディタで開く（拡張子を省くと .m）。なければ空のファイルを作る
fn edit(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("edit", &args, 1, 1)?;
    let name = text(&args[0], pick("edit のファイル", "the file in edit"))?;
    let mut path = resolve_path(interp, &name);
    if path.extension().is_none() {
        path = path.with_extension("m");
    }
    if !openable(&path) {
        bail!("edit で開けるのは、スクリプト（.m）と図（.mld）です（{}）。", "edit can open scripts (.m) and diagrams (.mld) ({}).", path.display());
    }
    if !path.exists()
        && let Err(e) = std::fs::write(&path, "")
    {
        bail!("ファイル「{}」を作れません（{e}）。", "Cannot create the file '{}' ({e}).", path.display());
    }
    interp.open_requests.push(normalize(&path));
    none()
}
