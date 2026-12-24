// 異常終了からの復旧（仕様書 13.2）。保存していないスクリプトと図の中身を、アプリのデータのフォルダの recovery に書いておく。
// 普通に終わったとき（メインウィンドウを閉じたとき）は消す。アプリが落ちたり電源が切れたりして残っていたら、
// 次に起動したときに画面が復旧するか聞く（app/src/recovery.ts）。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use modelab_lang::tr;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};

/// 1 つの文書の、保存していない中身
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryEntry {
    /// 文書を見分ける鍵（画面の文書の ID）
    pub key: String,
    /// "script" か "diagram"
    pub kind: String,
    /// 元のファイル（まだ保存していない図はなし）
    pub path: Option<String>,
    pub title: String,
    pub text: String,
    /// 書いた時刻（1970 年からのミリ秒）
    pub saved_at: u64,
}

fn dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("recovery"))
}

// 鍵からファイルの名前を作る（鍵には「:」や「/」が入るので、そのままは使わない）
fn file_of(dir: &Path, key: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    dir.join(format!("{:016x}.json", hasher.finish()))
}

pub fn write(dir: &Path, entry: &RecoveryEntry) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = file_of(dir, &entry.key);
    // 書いている途中で落ちても壊れたファイルを残さないように、別の名前に書いてから置き換える
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, serde_json::to_vec(entry).map_err(std::io::Error::other)?)?;
    std::fs::rename(&temp, &path)
}

pub fn remove(dir: &Path, key: &str) {
    let _ = std::fs::remove_file(file_of(dir, key));
}

/// 残っている中身（読めないファイルは飛ばす）。書いた順
pub fn list(dir: &Path) -> Vec<RecoveryEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut list: Vec<RecoveryEntry> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .collect();
    list.sort_by_key(|e| e.saved_at);
    list
}

pub fn clear(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

#[tauri::command]
pub fn recovery_write(app: AppHandle, entry: RecoveryEntry) -> Result<(), String> {
    let dir = dir(&app)?;
    write(&dir, &entry).map_err(|e| tr!("復旧用のファイルを書けません（{}）: {e}", "Cannot write the recovery file ({}): {e}", dir.display()))
}

#[tauri::command]
pub fn recovery_remove(app: AppHandle, key: String) -> Result<(), String> {
    remove(&dir(&app)?, &key);
    Ok(())
}

#[tauri::command]
pub fn recovery_list(app: AppHandle) -> Result<Vec<RecoveryEntry>, String> {
    Ok(list(&dir(&app)?))
}

#[tauri::command]
pub fn recovery_clear(app: AppHandle) -> Result<(), String> {
    clear(&dir(&app)?);
    Ok(())
}

/// メインウィンドウを閉じた（普通に終わった）ときに呼ぶ
pub fn clear_on_exit<R: Runtime>(app: &AppHandle<R>) {
    if let Ok(dir) = dir(app) {
        clear(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, text: &str, saved_at: u64) -> RecoveryEntry {
        RecoveryEntry { key: key.into(), kind: "script".into(), path: Some(format!("/work/{key}.m")), title: format!("{key}.m"), text: text.into(), saved_at }
    }

    #[test]
    fn write_list_remove() {
        let dir = std::env::temp_dir().join(format!("modelab-recovery-{}", std::process::id()));
        clear(&dir);
        assert!(list(&dir).is_empty());
        write(&dir, &entry("script:/work/a.m", "x = 1", 2)).unwrap();
        write(&dir, &entry("diagram:1", "{}", 1)).unwrap();
        // 同じ鍵は上書きする
        write(&dir, &entry("script:/work/a.m", "x = 2", 3)).unwrap();
        let keys: Vec<(String, String)> = list(&dir).into_iter().map(|e| (e.key, e.text)).collect();
        assert_eq!(keys, [("diagram:1".to_string(), "{}".to_string()), ("script:/work/a.m".to_string(), "x = 2".to_string())]);
        // 読めないファイルは飛ばす
        std::fs::write(dir.join("broken.json"), "{").unwrap();
        assert_eq!(list(&dir).len(), 2);
        remove(&dir, "diagram:1");
        assert_eq!(list(&dir).len(), 1);
        clear(&dir);
        assert!(list(&dir).is_empty());
    }
}
