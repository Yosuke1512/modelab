// ファイルとフォルダのコマンド（現在のフォルダの一覧、スクリプトエディタの読み書き）。
// 書き込みは一時ファイルに書いてから置き換え、途中で落ちても元のファイルを壊さない。

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use modelab_lang::{Error, TextEncoding, check_syntax as check, decode_text};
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
    format!("{action}「{}」: {error}", path.display())
}

#[tauri::command]
pub fn list_dir(path: String) -> Result<Vec<DirEntry>, String> {
    let dir = PathBuf::from(&path);
    let entries = std::fs::read_dir(&dir).map_err(|e| message("フォルダを読めません", &dir, e))?;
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
    let bytes = std::fs::read(&path).map_err(|e| message("ファイルを読めません", &path, e))?;
    let (text, encoding) = decode_text(&bytes);
    let modified = std::fs::metadata(&path).ok().as_ref().and_then(modified_ms);
    Ok(TextFile { text, encoding, modified })
}

/// UTF-8 で書く。戻り値は書いた後の更新日時
#[tauri::command]
pub fn write_text_file(path: String, text: String) -> Result<Option<u64>, String> {
    let path = PathBuf::from(path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.modelab-tmp"));
    std::fs::write(&temp, text.as_bytes()).map_err(|e| message("ファイルに書けません", &path, e))?;
    std::fs::rename(&temp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        message("ファイルに書けません", &path, e)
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
        .map_err(|e| message("ファイルを作れません", &path, e))
}

#[tauri::command]
pub fn create_dir(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    std::fs::create_dir(&path).map_err(|e| message("フォルダを作れません", &path, e))
}

#[tauri::command]
pub fn rename_path(from: String, to: String) -> Result<(), String> {
    let (from, to) = (PathBuf::from(from), PathBuf::from(to));
    // 大文字と小文字だけが違う名前への変更は、同じファイルなので許す
    let same_file = from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
    if to.exists() && !same_file {
        return Err(format!("「{}」はすでにあります。", to.display()));
    }
    std::fs::rename(&from, &to).map_err(|e| message("名前を変更できません", &from, e))
}

#[tauri::command]
pub fn trash_path(path: String) -> Result<(), String> {
    trash::delete(&path).map_err(|e| format!("ごみ箱に入れられません「{path}」: {e}"))
}

/// 構文の誤り（エディタの保存のときに確かめる）
#[tauri::command]
pub fn check_syntax(text: String) -> Option<Error> {
    check(&text)
}
