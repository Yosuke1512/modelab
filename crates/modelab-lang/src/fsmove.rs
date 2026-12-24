//! ファイルとフォルダを移す。mv と、アプリの「現在のフォルダ」のドラッグで使う。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// 移した方法。別のドライブへは名前の変更で移せないので、写してから元を消す
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moved {
    Renamed,
    Copied,
}

// リンクの先ではなく、その場所そのものを表すパス（親のフォルダだけ、リンクをたどる）
fn entry_key(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?;
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let name = if cfg!(windows) { name.to_string_lossy().to_lowercase().into() } else { name.to_os_string() };
    Some(fs::canonicalize(parent).ok()?.join(name))
}

#[cfg(unix)]
fn same_inode(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_inode(_: &Path, _: &Path) -> bool {
    false
}

/// from を to に移すと、自分自身に移すことになるか（to が from へのリンクの元のときも。大文字と小文字だけを変える名前の変更は除く）
pub fn is_same(from: &Path, to: &Path) -> bool {
    let (Some(a), Some(b)) = (entry_key(from), entry_key(to)) else { return false };
    if a == b {
        return from.file_name() == to.file_name();
    }
    if from.is_symlink() && !to.is_symlink() && to.exists() && fs::canonicalize(from).ok() == fs::canonicalize(to).ok() {
        return true;
    }
    same_inode(from, to)
}

/// フォルダ from を、その中（to）に移そうとしているか
pub fn is_inside(from: &Path, to: &Path) -> bool {
    if from.is_symlink() || !from.is_dir() {
        return false;
    }
    let (Ok(from), Some(parent)) = (fs::canonicalize(from), to.parent()) else { return false };
    fs::canonicalize(parent).is_ok_and(|p| p.starts_with(&from))
}

/// from を to に移す。to にファイルか空のフォルダがあれば、置き換える
pub fn move_path(from: &Path, to: &Path) -> io::Result<Moved> {
    // Windows の名前の変更は、空のフォルダを置き換えられない（大文字と小文字だけの変更は、同じフォルダなので消さない）
    if to.is_dir() && !to.is_symlink() && from.is_dir() && entry_key(from) != entry_key(to) {
        fs::remove_dir(to)?;
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(Moved::Renamed),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_then_remove(from, to)?;
            Ok(Moved::Copied)
        }
        Err(e) => Err(e),
    }
}

// 同じフォルダに仮の名前で写し終えてから置き換える（途中で失敗しても、移す先のファイルと元のファイルを壊さない）
fn copy_then_remove(from: &Path, to: &Path) -> io::Result<()> {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let part = to.with_file_name(format!(".{name}.mv-{}", std::process::id()));
    let copied = copy_all(from, &part).and_then(|()| fs::rename(&part, to));
    if let Err(e) = copied {
        let _ = remove_all(&part);
        return Err(e);
    }
    remove_all(from)
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.is_symlink() {
        return copy_link(from, to);
    }
    if meta.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        return fs::set_permissions(to, meta.permissions());
    }
    if !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "not a regular file"));
    }
    fs::copy(from, to)?;
    // 更新日時も引き継ぐ（読み取り専用のファイルなどで変えられなければ、あきらめる）
    if let (Ok(time), Ok(file)) = (meta.modified(), fs::File::options().write(true).open(to)) {
        let _ = file.set_modified(time);
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

#[cfg(windows)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    let target = fs::read_link(from)?;
    if from.is_dir() { std::os::windows::fs::symlink_dir(target, to) } else { std::os::windows::fs::symlink_file(target, to) }
}

fn remove_all(path: &Path) -> io::Result<()> {
    if path.is_dir() && !path.is_symlink() { fs::remove_dir_all(path) } else { fs::remove_file(path).or_else(|e| if path.is_symlink() { fs::remove_dir(path) } else { Err(e) }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_a_tree_then_removes_the_source() {
        let dir = std::env::temp_dir().join(format!("modelab-fsmove-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a/sub")).unwrap();
        fs::write(dir.join("a/sub/x"), "1").unwrap();
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        fs::File::options().write(true).open(dir.join("a/sub/x")).unwrap().set_modified(time).unwrap();
        copy_then_remove(&dir.join("a"), &dir.join("b")).unwrap();
        assert!(!dir.join("a").exists());
        assert_eq!(fs::read_to_string(dir.join("b/sub/x")).unwrap(), "1");
        assert_eq!(fs::metadata(dir.join("b/sub/x")).unwrap().modified().unwrap(), time);
        // 写せなければ、どちらも元のまま残り、仮のファイルも残らない
        fs::write(dir.join("f"), "2").unwrap();
        assert!(copy_then_remove(&dir.join("f"), &dir.join("b")).is_err());
        let mut names: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["b", "f"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
