// mv: Linux の mv（GNU coreutils）と同じ使い方で、ファイルとフォルダを移す・名前を変える。
// シェルの代わりに、~ と * ? [ ] もここで広げる。1 つが失敗しても残りは移し、最後にまとめてエラーにする（mv の終了コード 1 に当たる）。
// 違うところ: -i は、コンソールでは聞けないので上書きせずに警告する。-n で飛ばしたときも、エラーではなく警告にする。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::files::{normalize, resolve_path};
use super::{Builtin, none, texts};
use crate::error::{Error, Result};
use crate::fsmove::{self, Moved};
use crate::interp::Interp;
use crate::lang::pick;
use crate::tr;
use crate::value::Value;

pub(super) const TABLE: &[(&str, Builtin)] = &[("mv", mv)];

#[derive(Clone, Copy, PartialEq)]
enum Overwrite {
    Force,
    Ask,
    Never,
}

#[derive(Clone, Copy, PartialEq)]
enum Update {
    All,
    None,
    Older,
}

#[derive(Clone, Copy, PartialEq)]
enum Backup {
    Off,
    Simple,
    Existing,
    Numbered,
}

struct Options {
    overwrite: Overwrite,
    update: Update,
    backup: Backup,
    suffix: String,
    verbose: bool,
    strip_slashes: bool,
    target_dir: Option<String>,
    no_target_dir: bool,
}

fn fail<T>(message: String) -> Result<T> {
    Err(Error::new(format!("mv: {message}")))
}

fn usage<T>(message: String) -> Result<T> {
    fail(format!("{message}{}", pick("（使い方は help mv）", " (see help mv)")))
}

fn backup_kind(name: &str) -> Result<Backup> {
    Ok(match name {
        "none" | "off" => Backup::Off,
        "simple" | "never" => Backup::Simple,
        "existing" | "nil" => Backup::Existing,
        "numbered" | "t" => Backup::Numbered,
        _ => return usage(tr!("--backup に '{name}' は使えません（none、simple、existing、numbered のどれか）", "invalid argument '{name}' for 'backup type' (none, simple, existing, or numbered)")),
    })
}

fn parse_options(args: Vec<String>) -> Result<(Options, Vec<String>)> {
    let mut o = Options {
        overwrite: Overwrite::Force,
        update: Update::All,
        backup: Backup::Off,
        suffix: "~".into(),
        verbose: false,
        strip_slashes: false,
        target_dir: None,
        no_target_dir: false,
    };
    let mut operands = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--" {
            operands.extend(args);
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (long, None),
            };
            let takes_value = matches!(name, "target-directory" | "suffix" | "backup" | "update");
            if value.is_some() && !takes_value {
                return usage(tr!("オプション '--{name}' に値は付けられません", "option '--{name}' doesn't allow an argument"));
            }
            match name {
                "force" => o.overwrite = Overwrite::Force,
                "interactive" => o.overwrite = Overwrite::Ask,
                "no-clobber" => o.overwrite = Overwrite::Never,
                "verbose" => o.verbose = true,
                "no-target-directory" => o.no_target_dir = true,
                "strip-trailing-slashes" => o.strip_slashes = true,
                "backup" => o.backup = value.map_or(Ok(Backup::Existing), |v| backup_kind(&v))?,
                "update" => {
                    o.update = match value.as_deref() {
                        None | Some("older") => Update::Older,
                        Some("all") => Update::All,
                        Some("none") => Update::None,
                        Some(v) => return usage(tr!("--update に '{v}' は使えません（all、none、older のどれか）", "invalid argument '{v}' for '--update' (all, none, or older)")),
                    }
                }
                "target-directory" | "suffix" => {
                    let Some(value) = value.or_else(|| args.next()) else { return usage(tr!("オプション '--{name}' には値が要ります", "option '--{name}' requires an argument")) };
                    if name == "suffix" { set_suffix(&mut o, value) } else { o.target_dir = Some(value) }
                }
                _ => return usage(tr!("オプション '--{name}' はありません", "unrecognized option '--{name}'")),
            }
            continue;
        }
        let Some(short) = arg.strip_prefix('-').filter(|s| !s.is_empty()) else {
            operands.push(arg);
            continue;
        };
        for (i, c) in short.char_indices() {
            match c {
                'f' => o.overwrite = Overwrite::Force,
                'i' => o.overwrite = Overwrite::Ask,
                'n' => o.overwrite = Overwrite::Never,
                'u' => o.update = Update::Older,
                'v' => o.verbose = true,
                'T' => o.no_target_dir = true,
                'b' => o.backup = Backup::Existing,
                't' | 'S' => {
                    // 値は、続けて書いても（-tdir）、次の引数でもよい
                    let rest = &short[i + 1..];
                    let Some(value) = Some(rest.to_string()).filter(|r| !r.is_empty()).or_else(|| args.next()) else { return usage(tr!("オプション '-{c}' には値が要ります", "option requires an argument -- '{c}'")) };
                    if c == 'S' { set_suffix(&mut o, value) } else { o.target_dir = Some(value) }
                    break;
                }
                _ => return usage(tr!("オプション '-{c}' はありません", "invalid option -- '{c}'")),
            }
        }
    }
    if o.backup != Backup::Off && o.overwrite == Overwrite::Never {
        return usage(pick("--backup と --no-clobber は同時に使えません", "options --backup and --no-clobber are mutually exclusive").into());
    }
    if o.target_dir.is_some() && o.no_target_dir {
        return usage(pick("--target-directory（-t）と --no-target-directory（-T）は同時に使えません", "cannot combine --target-directory (-t) and --no-target-directory (-T)").into());
    }
    Ok((o, operands))
}

fn set_suffix(o: &mut Options, suffix: String) {
    o.suffix = suffix;
    if o.backup == Backup::Off {
        o.backup = Backup::Existing;
    }
}

const fn is_separator(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

fn strip_slashes(path: &str) -> &str {
    let stripped = path.trim_end_matches(is_separator);
    if stripped.is_empty() || stripped.ends_with(':') { path } else { stripped }
}

// パスの最後の名前（. や .. も、そのまま返す）
fn last_name(path: &str) -> &str {
    strip_slashes(path).rsplit(is_separator).next().unwrap_or(path)
}

// シェルのファイル名のパターン（* ? [abc] [a-z] [!a]）
fn glob_match(pattern: &[char], name: &[char]) -> bool {
    let Some(&p) = pattern.first() else { return name.is_empty() };
    if p == '*' {
        return (0..=name.len()).any(|k| glob_match(&pattern[1..], &name[k..]));
    }
    let Some(&c) = name.first() else { return false };
    if p == '['
        && let Some(len) = pattern.iter().skip(2).position(|&x| x == ']').map(|k| k + 2)
    {
        let negated = matches!(pattern[1], '!' | '^');
        let set = &pattern[if negated { 2 } else { 1 }..len];
        let mut found = false;
        let mut k = 0;
        while k < set.len() {
            if k + 2 < set.len() && set[k + 1] == '-' {
                found |= (set[k]..=set[k + 2]).contains(&c);
                k += 3;
            } else {
                found |= set[k] == c;
                k += 1;
            }
        }
        return found != negated && glob_match(&pattern[len + 1..], &name[1..]);
    }
    (p == '?' || p == c) && glob_match(&pattern[1..], &name[1..])
}

// * ? [ ] を、合うファイルの名前に広げる。合うものがなければ、書いたまま返す（bash と同じ）
fn expand(interp: &Interp, token: String) -> Vec<String> {
    let magic = |s: &str| s.contains(['*', '?', '[']);
    // [ ] を含む名前のファイルがそのままあれば、それを指す
    if !magic(&token) || fs::symlink_metadata(resolve_path(interp, &token)).is_ok() {
        return vec![token];
    }
    let fold = |s: &str| -> Vec<char> { if cfg!(windows) { s.to_lowercase().chars().collect() } else { s.chars().collect() } };
    let mut found = vec![String::new()];
    let parts: Vec<&str> = token.split_inclusive(is_separator).collect();
    for part in parts {
        let name = part.trim_end_matches(is_separator);
        let separator = &part[name.len()..];
        if !magic(name) {
            found.iter_mut().for_each(|f| f.push_str(part));
            continue;
        }
        let pattern = fold(name);
        let mut next = Vec::new();
        for prefix in &found {
            let dir = if prefix.is_empty() { interp.cwd().to_path_buf() } else { resolve_path(interp, prefix) };
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let file = entry.file_name().to_string_lossy().into_owned();
                // . で始まる名前は、パターンも . で始まるときだけ
                if (file.starts_with('.') && !name.starts_with('.')) || !glob_match(&pattern, &fold(&file)) || (!separator.is_empty() && !entry.path().is_dir()) {
                    continue;
                }
                next.push(format!("{prefix}{file}{separator}"));
            }
        }
        found = next;
    }
    found.retain(|f| fs::symlink_metadata(resolve_path(interp, f)).is_ok());
    found.sort_by_key(|f| (f.to_lowercase(), f.clone()));
    if found.is_empty() { vec![token] } else { found }
}

fn io_text(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => pick("そのようなファイルやフォルダはありません", "No such file or directory").into(),
        io::ErrorKind::PermissionDenied => pick("許可がありません", "Permission denied").into(),
        io::ErrorKind::NotADirectory => not_a_directory().into(),
        _ => e.to_string(),
    }
}

fn not_a_directory() -> &'static str {
    pick("フォルダではありません", "Not a directory")
}

// 上書きの前に、元からあるファイルに付ける名前
fn backup_path(to: &Path, o: &Options) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let last = fs::read_dir(to.parent().unwrap_or(Path::new(".")))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix(&format!("{name}.~"))?.strip_suffix('~')?.parse::<u64>().ok())
        .max();
    let numbered = o.backup == Backup::Numbered || (o.backup == Backup::Existing && last.is_some());
    to.with_file_name(if numbered { format!("{name}.~{}~", last.unwrap_or(0) + 1) } else { format!("{name}{}", o.suffix) })
}

enum Outcome {
    Moved,
    // 移さなかった（-u で古いときは、知らせもしない）
    Skipped(Option<String>),
}

fn move_one(interp: &mut Interp, from_text: &str, to_text: &str, o: &Options, created: &[PathBuf]) -> std::result::Result<Outcome, String> {
    let cannot_stat = |path: &str, why: &str| tr!("'{path}' を調べられません: {why}", "cannot stat '{path}': {why}");
    let cannot_move = |why: &str| tr!("'{from_text}' を '{to_text}' に移せません: {why}", "cannot move '{from_text}' to '{to_text}': {why}");
    let missing = pick("そのようなファイルやフォルダはありません", "No such file or directory");
    if from_text.is_empty() {
        return Err(cannot_stat("", missing));
    }
    let from = resolve_path(interp, strip_slashes(from_text));
    let from_meta = fs::symlink_metadata(&from).map_err(|e| cannot_stat(from_text, &io_text(&e)))?;
    let from_is_dir = from_meta.is_dir();
    if from_text.ends_with(is_separator) && !from.is_dir() {
        return Err(cannot_stat(from_text, not_a_directory()));
    }
    // フォルダへのリンクに / を付けると、リンクそのものは移せない
    if from_text.ends_with(is_separator) && from_meta.is_symlink() {
        return Err(cannot_move(not_a_directory()));
    }
    if to_text.is_empty() {
        return Err(cannot_move(missing));
    }
    if matches!(last_name(from_text), "." | "..") || from.parent().is_none() {
        return Err(cannot_move(pick("使用中のフォルダです", "Device or resource busy")));
    }
    let to = resolve_path(interp, strip_slashes(to_text));
    let mut backup = None;
    match fs::symlink_metadata(&to) {
        Err(_) => {
            if to_text.ends_with(is_separator) && !from_is_dir {
                return Err(cannot_move(not_a_directory()));
            }
            if fsmove::is_inside(&from, &to) {
                return Err(tr!("'{from_text}' を、その中の '{to_text}' には移せません", "cannot move '{from_text}' to a subdirectory of itself, '{to_text}'"));
            }
        }
        Ok(to_meta) => {
            if to_text.ends_with(is_separator) && !to.is_dir() {
                return Err(cannot_stat(to_text, not_a_directory()));
            }
            if created.contains(&normalize(&to)) {
                return Err(tr!("いま移したばかりの '{to_text}' を、'{from_text}' で上書きはしません", "will not overwrite just-created '{to_text}' with '{from_text}'"));
            }
            if o.overwrite == Overwrite::Never || o.update == Update::None {
                let note = (o.overwrite == Overwrite::Never).then(|| tr!("'{to_text}' はすでにあるので、移しませんでした", "not replacing '{to_text}'"));
                return Ok(Outcome::Skipped(note));
            }
            if fsmove::is_same(&from, &to) {
                return Err(tr!("'{from_text}' と '{to_text}' は同じファイルです", "'{from_text}' and '{to_text}' are the same file"));
            }
            let renames_case = from.parent() == to.parent() && cfg!(windows) && from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
            if !renames_case {
                if fsmove::is_inside(&from, &to) {
                    return Err(tr!("'{from_text}' を、その中の '{to_text}' には移せません", "cannot move '{from_text}' to a subdirectory of itself, '{to_text}'"));
                }
                if o.update == Update::Older
                    && let (Ok(a), Ok(b)) = (from_meta.modified(), to_meta.modified())
                    && a <= b
                {
                    return Ok(Outcome::Skipped(None));
                }
                if o.overwrite == Overwrite::Ask {
                    return Ok(Outcome::Skipped(Some(tr!(
                        "'{to_text}' はすでにあるので、移しませんでした（コンソールでは上書きするか聞けません。上書きするなら -i を外してください）",
                        "not replacing '{to_text}' (the console cannot ask; omit -i to overwrite)"
                    ))));
                }
                if o.backup != Backup::Off {
                    backup = Some(backup_path(&to, o));
                } else if from_is_dir && !to_meta.is_dir() {
                    return Err(tr!("フォルダでない '{to_text}' を、フォルダ '{from_text}' で上書きできません", "cannot overwrite non-directory '{to_text}' with directory '{from_text}'"));
                } else if !from_is_dir && to_meta.is_dir() {
                    return Err(tr!("フォルダ '{to_text}' を、フォルダでない '{from_text}' で上書きできません", "cannot overwrite directory '{to_text}' with non-directory '{from_text}'"));
                } else if to_meta.is_dir() && fs::read_dir(&to).is_ok_and(|mut d| d.next().is_some()) {
                    return Err(tr!("'{to_text}' を上書きできません: フォルダが空ではありません", "cannot overwrite '{to_text}': Directory not empty"));
                }
            }
        }
    }
    if let Some(backup) = &backup {
        fs::rename(&to, backup).map_err(|e| tr!("'{to_text}' の控えを作れません: {}", "cannot backup '{to_text}': {}", io_text(&e)))?;
    }
    let moved = match fsmove::move_path(&from, &to) {
        Ok(moved) => moved,
        Err(e) => {
            // 移せなければ、控えを元の名前に戻す
            if let Some(backup) = &backup {
                let _ = fs::rename(backup, &to);
            }
            return Err(cannot_move(&io_text(&e)));
        }
    };
    interp.path_moved(normalize(&from), normalize(&to));
    if o.verbose {
        let note = backup.map(|b| {
            let text = format!("{}{}", &to_text[..to_text.len() - last_name(to_text).len()], b.file_name().unwrap_or_default().to_string_lossy());
            tr!("（控え: '{text}'）", " (backup: '{text}')")
        });
        let note = note.unwrap_or_default();
        interp.print(match moved {
            Moved::Renamed => tr!("'{from_text}' -> '{to_text}' に移しました{note}\n", "renamed '{from_text}' -> '{to_text}'{note}\n"),
            Moved::Copied => tr!("'{from_text}' -> '{to_text}' に写して、元を消しました{note}\n", "copied '{from_text}' -> '{to_text}'{note}\nremoved '{from_text}'\n"),
        });
    }
    Ok(Outcome::Moved)
}

fn mv(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let (o, operands) = parse_options(texts("mv", &args)?)?;
    let mut operands: Vec<String> = operands.into_iter().flat_map(|a| expand(interp, a)).collect();
    if operands.is_empty() {
        return usage(pick("移すファイルを指定してください", "missing file operand").into());
    }
    let (into_dir, target) = match &o.target_dir {
        Some(dir) => (true, expand(interp, dir.clone()).swap_remove(0)),
        None => {
            if operands.len() == 1 {
                return usage(tr!("'{}' の移す先を指定してください", "missing destination file operand after '{}'", operands[0]));
            }
            if o.no_target_dir && operands.len() > 2 {
                return usage(tr!("余分な引数 '{}' があります", "extra operand '{}'", operands[2]));
            }
            let target = operands.pop().unwrap_or_default();
            let is_dir = !target.is_empty() && resolve_path(interp, &target).is_dir();
            (!o.no_target_dir && (is_dir || operands.len() > 1), target)
        }
    };
    if into_dir {
        let dir = resolve_path(interp, &target);
        if !dir.is_dir() {
            let why = if dir.exists() { not_a_directory() } else { pick("そのようなファイルやフォルダはありません", "No such file or directory") };
            return fail(tr!("移す先 '{target}': {why}", "target '{target}': {why}"));
        }
    }
    let mut errors = Vec::new();
    let mut created = Vec::new();
    for operand in &operands {
        interp.check_interrupt()?;
        let from = if o.strip_slashes { strip_slashes(operand) } else { operand };
        let to = match (into_dir, target.ends_with(is_separator)) {
            (false, _) => target.clone(),
            (true, true) => format!("{target}{}", last_name(from)),
            (true, false) => format!("{target}/{}", last_name(from)),
        };
        match move_one(interp, from, &to, &o, &created) {
            Ok(Outcome::Moved) => created.push(normalize(&resolve_path(interp, strip_slashes(&to)))),
            Ok(Outcome::Skipped(note)) => {
                if let Some(note) = note {
                    interp.warn(format!("mv: {note}"));
                }
            }
            Err(message) => errors.push(format!("mv: {message}")),
        }
    }
    if errors.is_empty() { none() } else { Err(Error::new(errors.join("\n"))) }
}

#[cfg(test)]
mod tests {
    use super::glob_match;

    #[test]
    fn shell_patterns() {
        let m = |p: &str, s: &str| glob_match(&p.chars().collect::<Vec<_>>(), &s.chars().collect::<Vec<_>>());
        assert!(m("*.csv", "a.csv") && m("a?.m", "ab.m") && m("[a-c]1", "b1") && m("[!a]1", "b1") && m("*", "日本") && m("a[]]", "a]"));
        assert!(!m("*.csv", "a.csv.bak") && !m("a?.m", "a.m") && !m("[a-c]1", "d1") && !m("[!b]1", "b1") && !m("[", "a"));
    }
}
