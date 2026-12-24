// ファイルとフォルダのコマンド（現在のフォルダの一覧、スクリプトエディタの読み書き）。
// 書き込みは一時ファイルに書いてから置き換え、途中で落ちても元のファイルを壊さない。

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use modelab_lang::fsmove;
use modelab_lang::lang::pick;
use modelab_lang::{Error, TextEncoding, check_syntax as check, decode_text, tr};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    // 更新日時（ミリ秒）
    pub modified: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFile {
    pub text: String,
    pub encoding: TextEncoding,
    pub modified: Option<u64>,
}

fn modified_ms(meta: &std::fs::Metadata) -> Option<u64> {
    meta.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

fn message(action: &str, path: &Path, error: std::io::Error) -> String {
    let path = path.display();
    tr!("{action}「{path}」: {error}", "{action} '{path}': {error}")
}

#[tauri::command]
pub fn list_dir(path: String) -> Result<Vec<DirEntry>, String> {
    let dir = PathBuf::from(&path);
    let entries = std::fs::read_dir(&dir).map_err(|e| message(pick("フォルダを読めません", "Cannot read the folder"), &dir, e))?;
    let mut list: Vec<DirEntry> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let meta = entry.metadata().ok()?;
            Some(DirEntry {
                path: entry.path().display().to_string(),
                is_dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
                modified: modified_ms(&meta),
                name,
            })
        })
        .collect();
    // フォルダを先に、名前の順（大文字と小文字は区別しない）
    list.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(list)
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<TextFile, String> {
    let path = PathBuf::from(path);
    let bytes = std::fs::read(&path).map_err(|e| message(pick("ファイルを読めません", "Cannot read the file"), &path, e))?;
    let (text, encoding) = decode_text(&bytes);
    let modified = std::fs::metadata(&path).ok().as_ref().and_then(modified_ms);
    Ok(TextFile { text, encoding, modified })
}

/// UTF-8 で書く。戻り値は書いた後の更新日時
#[tauri::command]
pub fn write_text_file(path: String, text: String) -> Result<Option<u64>, String> {
    let path = PathBuf::from(path);
    // シンボリックリンク（dotfiles の設定ファイルなど）は、リンクを置き換えずに、リンク先のファイルに書く
    let path = if path.is_symlink() { std::fs::canonicalize(&path).unwrap_or(path) } else { path };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.modelab-tmp"));
    std::fs::write(&temp, text.as_bytes()).map_err(|e| message(pick("ファイルに書けません", "Cannot write the file"), &path, e))?;
    std::fs::rename(&temp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        message(pick("ファイルに書けません", "Cannot write the file"), &path, e)
    })?;
    Ok(std::fs::metadata(&path).ok().as_ref().and_then(modified_ms))
}

/// 更新日時（ファイルがなければ None）。外で書き換えられたかを調べるのに使う
#[tauri::command]
pub fn file_modified(path: String) -> Option<u64> {
    std::fs::metadata(path).ok().as_ref().and_then(modified_ms)
}

#[tauri::command]
pub fn create_file(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map(|_| ())
        .map_err(|e| message(pick("ファイルを作れません", "Cannot create the file"), &path, e))
}

#[tauri::command]
pub fn create_dir(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    std::fs::create_dir(&path).map_err(|e| message(pick("フォルダを作れません", "Cannot create the folder"), &path, e))
}

#[tauri::command]
pub fn rename_path(from: String, to: String) -> Result<(), String> {
    let (from, to) = (PathBuf::from(from), PathBuf::from(to));
    // 大文字と小文字だけが違う名前への変更は、同じファイルなので許す
    let same_file = from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
    if to.exists() && !same_file {
        let to = to.display();
        return Err(tr!("「{to}」はすでにあります。", "'{to}' already exists."));
    }
    std::fs::rename(&from, &to).map_err(|e| message(pick("名前を変更できません", "Cannot rename"), &from, e))
}

/// ファイルかフォルダを、フォルダ dir の中に移す（現在のフォルダの一覧でのドラッグ）。移した先のパスを返す。
/// 同じ名前のファイルがあれば、overwrite でないときは移さずに None を返す（画面が、上書きするか確かめる）
#[tauri::command]
pub fn move_into(from: String, dir: String, overwrite: bool) -> Result<Option<String>, String> {
    let from = PathBuf::from(from);
    let Some(name) = from.file_name() else { return Err(tr!("「{}」は移せません。", "Cannot move '{}'.", from.display())) };
    let to = Path::new(&dir).join(name);
    let done = Ok(Some(to.display().to_string()));
    if fsmove::is_same(&from, &to) {
        return done;
    }
    if fsmove::is_inside(&from, &to) {
        return Err(tr!("「{}」を、その中のフォルダには移せません。", "Cannot move '{}' into itself.", from.display()));
    }
    if to.symlink_metadata().is_ok() {
        if from.is_dir() || to.is_dir() {
            return Err(tr!("「{}」はすでにあります。", "'{}' already exists.", to.display()));
        }
        if !overwrite {
            return Ok(None);
        }
    }
    fsmove::move_path(&from, &to).map_err(|e| message(pick("移せません", "Cannot move"), &from, e))?;
    done
}

#[tauri::command]
pub fn trash_path(path: String) -> Result<(), String> {
    trash::delete(&path).map_err(|e| tr!("ごみ箱に入れられません「{path}」: {e}", "Cannot move '{path}' to the trash: {e}"))
}

/// 構文の誤り（エディタの保存のときに確かめる）
#[tauri::command]
pub fn check_syntax(text: String) -> Option<Error> {
    check(&text)
}

#[cfg(all(test, unix))]
mod tests {
    use super::{move_into, write_text_file};

    #[test]
    fn moving_into_a_folder() {
        let dir = std::env::temp_dir().join(format!("modelab-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub/inner")).unwrap();
        let path = |name: &str| dir.join(name).display().to_string();
        std::fs::write(path("a"), "1").unwrap();
        assert_eq!(move_into(path("a"), path("sub"), false), Ok(Some(path("sub/a"))));
        // 同じ名前があれば、確かめるまで上書きしない
        std::fs::write(path("a"), "2").unwrap();
        assert_eq!(move_into(path("a"), path("sub"), false), Ok(None));
        assert_eq!(std::fs::read_to_string(path("sub/a")).unwrap(), "1");
        move_into(path("a"), path("sub"), true).unwrap();
        assert_eq!(std::fs::read_to_string(path("sub/a")).unwrap(), "2");
        assert!(move_into(path("sub"), path("sub/inner"), false).is_err());
        std::fs::create_dir(path("inner")).unwrap();
        assert!(move_into(path("inner"), path("sub"), true).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writing_keeps_symlinks() {
        let dir = std::env::temp_dir().join(format!("modelab-symlink-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (target, link) = (dir.join("target"), dir.join("link"));
        std::fs::write(&target, "a").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        write_text_file(link.display().to_string(), "b".into()).unwrap();
        assert!(link.is_symlink());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "b");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
