// ファイルの入出力（save・load、CSV の readmatrix・writematrix、fopen などのファイル番号での読み書き）。
// パスは現在のフォルダから見る。MAT ファイルは v5 の形式で書き、v5・v7 を読む（crate::matfile）。

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::files::resolve_path;
use super::{Builtin, array, arity, is_text, none, number, one, text, texts};
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::matfile;
use crate::text::decode_text;
use crate::value::{Array, Class, Value};
use crate::lang::pick;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("save", save),
    ("load", load),
    ("readmatrix", readmatrix),
    ("writematrix", writematrix),
    ("csvread", csvread),
    ("csvwrite", csvwrite),
    ("dlmread", dlmread),
    ("dlmwrite", dlmwrite),
    ("fopen", fopen),
    ("fclose", fclose),
    ("fgetl", fgetl),
    ("fgets", fgets),
    ("feof", feof),
];

const DEFAULT_MAT: &str = "matlab.mat";

fn with_extension(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_none() { path.with_extension(ext) } else { path }
}

fn is_mat(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mat"))
}

pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.modelab-tmp"));
    std::fs::write(&temp, bytes).or_else(|e| bail!("ファイル「{}」に書けません: {e}", "Cannot write the file '{}': {e}", path.display()))?;
    std::fs::rename(&temp, path).or_else(|e| {
        let _ = std::fs::remove_file(&temp);
        bail!("ファイル「{}」に書けません: {e}", "Cannot write the file '{}': {e}", path.display())
    })
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).or_else(|e| bail!("ファイル「{}」を読めません: {e}", "Cannot read the file '{}': {e}", path.display()))
}

// ==== save・load ====

// save、save file、save file A B、save(file, 'A', 'B')、save file -append、save file A -ascii
fn save(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let words = texts("save", &args)?;
    let (options, names): (Vec<String>, Vec<String>) = words.into_iter().partition(|w| w.starts_with('-'));
    let mut names = names.into_iter();
    let file = names.next().unwrap_or_else(|| DEFAULT_MAT.to_string());
    let wanted: Vec<String> = names.collect();
    let ascii = options.iter().any(|o| o == "-ascii");
    let double = options.iter().any(|o| o == "-double");
    let append = options.iter().any(|o| o == "-append");
    let path = resolve_path(interp, &file);
    let path = if ascii { path } else { with_extension(path, "mat") };

    let all = interp.var_list();
    let selected: Vec<(String, Value)> = if wanted.is_empty() {
        all
    } else {
        wanted
            .iter()
            .map(|name| match all.iter().find(|(n, _)| n == name) {
                Some(found) => Ok(found.clone()),
                None => bail!("save の変数「{name}」がありません。", "The variable '{name}' to save does not exist."),
            })
            .collect::<Result<_>>()?
    };
    let mut variables = Vec::new();
    for (name, value) in selected {
        match value {
            Value::Array(_) => variables.push((name, value)),
            _ if !ascii && matfile::savable(&value) => variables.push((name, value)),
            other => interp.warn(tr!("{} の変数「{name}」は保存できないので飛ばしました。", "Skipped '{name}': a {} cannot be saved.", other.class_name())),
        }
    }

    if ascii {
        // 数値を空白区切りの文字で（-double なら 16 桁、ほかは 8 桁）
        let digits = if double { 16 } else { 8 };
        let mut out = String::new();
        for a in variables.iter().filter_map(|(_, v)| if let Value::Array(a) = v { Some(a) } else { None }) {
            for r in 0..a.rows {
                let row: Vec<String> = (0..a.cols).map(|c| format!("{:.*e}", digits - 1, a.get(r, c))).collect();
                out.push_str(&format!("  {}\n", row.join("  ")));
            }
        }
        write_atomically(&path, out.as_bytes())?;
        return none();
    }
    if append && path.exists() {
        let mut existing = matfile::read(&read_bytes(&path)?)?.variables;
        existing.retain(|(name, _)| !variables.iter().any(|(n, _)| n == name));
        existing.extend(variables);
        variables = existing;
    }
    write_atomically(&path, &matfile::write(&variables))?;
    none()
}

// ファイル名から変数名を作る（data-1.txt → data_1）
fn variable_name_of(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut name: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        name.insert(0, 'X');
    }
    name
}

// load、load file、load file A B。MAT でないファイルは、数値の表をファイル名の変数に読む
fn load(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    if nargout > 0 {
        bail!("S = load(…) の形（構造体を返す）は使えません。load file のように実行すると、変数がワークスペースに入ります。", "S = load(…) (returning a struct) is not supported. Run it as load file to put the variables in the workspace.");
    }
    let words = texts("load", &args)?;
    let (_, names): (Vec<String>, Vec<String>) = words.into_iter().partition(|w| w.starts_with('-'));
    let mut names = names.into_iter();
    let file = names.next().unwrap_or_else(|| DEFAULT_MAT.to_string());
    let wanted: Vec<String> = names.collect();
    let mut path = resolve_path(interp, &file);
    if !path.exists() && path.extension().is_none() {
        path = path.with_extension("mat");
    }
    if !path.exists() {
        bail!("ファイル「{}」がありません。", "The file '{}' does not exist.", path.display());
    }
    if !is_mat(&path) {
        let table = parse_table(&String::from_utf8_lossy(&read_bytes(&path)?), &TableOptions::default())?;
        interp.set_var(&variable_name_of(&path), table.into());
        return none();
    }
    let contents = matfile::read(&read_bytes(&path)?)?;
    for name in &wanted {
        if !contents.variables.iter().any(|(n, _)| n == name) {
            interp.warn(tr!("変数「{name}」は「{}」にありません。", "The variable '{name}' is not in '{}'.", path.display()));
        }
    }
    for (name, value) in contents.variables {
        if wanted.is_empty() || wanted.contains(&name) {
            interp.set_var(&name, value);
        }
    }
    for (name, reason) in contents.skipped {
        if wanted.is_empty() || wanted.contains(&name) {
            interp.warn(tr!("{reason}の変数「{name}」は読めないので飛ばしました。", "Skipped '{name}': {reason} cannot be read."));
        }
    }
    none()
}

// ==== CSV・表 ====

#[derive(Default)]
struct TableOptions {
    delimiter: Option<char>,
    header_lines: Option<usize>,
}

fn delimiter_of(name: &str) -> Result<char> {
    Ok(match name {
        "," | "comma" => ',',
        "\t" | "\\t" | "tab" => '\t',
        ";" | "semi" => ';',
        " " | "space" => ' ',
        "|" | "bar" => '|',
        other => bail!("区切り「{other}」は使えません（',' 'tab' ';' ' ' '|'）。", "Unknown delimiter '{other}' (',' 'tab' ';' ' ' '|')."),
    })
}

fn parse_number(field: &str) -> Option<f64> {
    let t = field.trim().trim_matches('"').trim();
    match t.to_lowercase().as_str() {
        "inf" | "+inf" => Some(f64::INFINITY),
        "-inf" => Some(f64::NEG_INFINITY),
        "nan" => Some(f64::NAN),
        _ => t.parse().ok(),
    }
}

fn split_fields(line: &str, delimiter: Option<char>) -> Vec<String> {
    match delimiter {
        Some(' ') | None => line.split_whitespace().map(String::from).collect(),
        Some(d) => line.split(d).map(|s| s.trim().to_string()).collect(),
    }
}

/// 数値の表を読む。区切りは指定がなければ、タブ・カンマ・セミコロン・空白の順に探す。
/// 先頭の、数値で始まらない行は見出しとして飛ばす。読めない値と足りない値は NaN
fn parse_table(source: &str, options: &TableOptions) -> Result<Array> {
    let lines: Vec<&str> = source
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('%') && !l.trim_start().starts_with('#'))
        .collect();
    let delimiter = options.delimiter.or_else(|| {
        let sample = lines.iter().take(20).copied().collect::<Vec<_>>().join("\n");
        ['\t', ',', ';'].into_iter().find(|d| sample.contains(*d))
    });
    let skip = options.header_lines.unwrap_or_else(|| {
        lines
            .iter()
            .take_while(|line| split_fields(line, delimiter).first().is_some_and(|f| !f.is_empty() && parse_number(f).is_none()))
            .count()
    });
    let rows: Vec<Vec<f64>> = lines
        .iter()
        .skip(skip)
        .map(|line| split_fields(line, delimiter).iter().map(|f| parse_number(f).unwrap_or(f64::NAN)).collect())
        .collect();
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut data = vec![f64::NAN; rows.len() * cols];
    for (r, row) in rows.iter().enumerate() {
        for (c, &x) in row.iter().enumerate() {
            data[c * rows.len() + r] = x;
        }
    }
    Ok(Array::num(rows.len(), cols, data))
}

fn table_options(name: &str, args: &[Value]) -> Result<TableOptions> {
    let mut options = TableOptions::default();
    let mut k = 0;
    while k < args.len() {
        let key = text(&args[k], &tr!("{name} のオプション", "the options of {name}"))?;
        let Some(value) = args.get(k + 1) else { bail!("{name} のオプション「{key}」に値がありません。", "The option '{key}' of {name} has no value.") };
        match key.to_lowercase().as_str() {
            "delimiter" => options.delimiter = Some(delimiter_of(&text(value, pick("区切り", "the delimiter"))?)?),
            "numheaderlines" => options.header_lines = Some(number(value.array()?, "NumHeaderLines")?.max(0.0) as usize),
            _ => bail!("{name} のオプション「{key}」は使えません（Delimiter、NumHeaderLines）。", "Unknown option '{key}' for {name} (Delimiter, NumHeaderLines)."),
        }
        k += 2;
    }
    Ok(options)
}

fn read_table(interp: &Interp, file: &Value, options: &TableOptions) -> Result<Array> {
    let path = resolve_path(interp, &text(file, pick("ファイルの名前", "the file name"))?);
    let (source, _) = decode_text(&read_bytes(&path)?);
    parse_table(&source, options)
}

fn readmatrix(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("readmatrix", &args, 1, usize::MAX)?;
    let options = table_options("readmatrix", &args[1..])?;
    one(read_table(interp, &args[0], &options)?)
}

// 値を、読み戻しても損なわない最短の文字にする
fn number_text(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Inf" } else { "-Inf" }.into();
    }
    let a = x.abs();
    if a != 0.0 && !(1e-5..1e15).contains(&a) { format!("{x:e}") } else { format!("{x}") }
}

fn table_text(a: &Array, delimiter: char) -> String {
    let mut out = String::new();
    if a.class == Class::Char {
        for r in 0..a.rows {
            out.push_str(&a.row_text(r));
            out.push('\n');
        }
        return out;
    }
    for r in 0..a.rows {
        let row: Vec<String> = (0..a.cols)
            .map(|c| {
                let i = c * a.rows + r;
                let re = number_text(a.data[i]);
                if !a.is_complex() {
                    return re;
                }
                let im = a.im(i);
                format!("{re}{}{}i", if im < 0.0 { '-' } else { '+' }, number_text(im.abs()))
            })
            .collect();
        out.push_str(&row.join(&delimiter.to_string()));
        out.push('\n');
    }
    out
}

fn write_table(interp: &Interp, a: &Array, file: &Value, delimiter: char) -> Result<()> {
    let path = resolve_path(interp, &text(file, pick("ファイルの名前", "the file name"))?);
    write_atomically(&path, table_text(a, delimiter).as_bytes())
}

// writematrix(A, file)、writematrix(A, file, 'Delimiter', 'tab')
fn writematrix(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("writematrix", &args, 2, usize::MAX)?;
    let options = table_options("writematrix", &args[2..])?;
    write_table(interp, array(&args, 0)?, &args[1], options.delimiter.unwrap_or(','))?;
    none()
}

// csvread(file)、csvread(file, r, c)。r、c は 0 始まりの、読み始める行と列
fn csvread(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("csvread", &args, 1, 3)?;
    let table = read_table(interp, &args[0], &TableOptions { delimiter: Some(','), header_lines: Some(0) })?;
    let offset = |k: usize| -> Result<usize> { args.get(k).map_or(Ok(0), |v| Ok(number(v.array()?, pick("csvread の位置", "the offset in csvread"))?.max(0.0) as usize)) };
    let (r0, c0) = (offset(1)?, offset(2)?);
    let rows: Vec<usize> = (r0..table.rows).collect();
    let cols: Vec<usize> = (c0..table.cols).collect();
    let idx: Vec<usize> = cols.iter().flat_map(|&c| rows.iter().map(move |&r| c * table.rows + r)).collect();
    one(table.gather(rows.len(), cols.len(), &idx))
}

fn csvwrite(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("csvwrite", &args, 2, 2)?;
    write_table(interp, array(&args, 1)?, &args[0], ',')?;
    none()
}

// dlmread(file)、dlmread(file, 区切り)
fn dlmread(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("dlmread", &args, 1, 2)?;
    let delimiter = match args.get(1) {
        Some(d) => Some(delimiter_of(&text(d, pick("区切り", "the delimiter"))?)?),
        None => None,
    };
    one(read_table(interp, &args[0], &TableOptions { delimiter, header_lines: Some(0) })?)
}

// dlmwrite(file, M)、dlmwrite(file, M, 区切り)
fn dlmwrite(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("dlmwrite", &args, 2, 3)?;
    let delimiter = match args.get(2) {
        Some(d) => delimiter_of(&text(d, pick("区切り", "the delimiter"))?)?,
        None => ',',
    };
    write_table(interp, array(&args, 1)?, &args[0], delimiter)?;
    none()
}

// ==== ファイル番号での読み書き ====

enum OpenFile {
    // 読むファイルは開いたときにまとめて読み、位置を進める
    Read { lines: Vec<String>, next: usize },
    Write(std::io::BufWriter<std::fs::File>),
}

/// fopen で開いたファイル（番号は 3 から。1 と 2 はコンソール）
#[derive(Default)]
pub(crate) struct OpenFiles {
    files: BTreeMap<i32, OpenFile>,
}

impl OpenFiles {
    /// fprintf(fid, …) の書き出し
    pub(crate) fn write(&mut self, fid: i32, text: &str) -> Result<()> {
        match self.files.get_mut(&fid) {
            Some(OpenFile::Write(writer)) => writer.write_all(text.as_bytes()).or_else(|e| bail!("ファイルに書けません: {e}", "Cannot write the file: {e}")),
            Some(OpenFile::Read { .. }) => bail!("ファイル番号 {fid} は読むために開いたので、書けません。", "File {fid} was opened for reading, so it cannot be written."),
            None => bail!("ファイル番号 {fid} は開いていません。", "File {fid} is not open."),
        }
    }
}

fn fid_of(value: &Value) -> Result<i32> {
    Ok(number(value.array()?, pick("ファイル番号", "the file identifier"))? as i32)
}

// fid = fopen(file, 'r'|'w'|'a')、[fid, msg] = fopen(…)。開けなければ fid は -1
fn fopen(interp: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("fopen", &args, 1, 3)?;
    let path = resolve_path(interp, &text(&args[0], pick("fopen のファイル", "the file in fopen"))?);
    let mode = match args.get(1) {
        Some(m) => text(m, pick("fopen の開き方", "the permission in fopen"))?,
        None => "r".into(),
    };
    let opened = match mode.trim_end_matches(['t', 'b']) {
        "r" | "r+" => std::fs::read(&path).map(|bytes| {
            let (source, _) = decode_text(&bytes);
            OpenFile::Read { lines: source.split_inclusive('\n').map(String::from).collect(), next: 0 }
        }),
        "w" | "w+" => std::fs::File::create(&path).map(|f| OpenFile::Write(std::io::BufWriter::new(f))),
        "a" | "a+" => std::fs::OpenOptions::new().append(true).create(true).open(&path).map(|f| OpenFile::Write(std::io::BufWriter::new(f))),
        other => bail!("fopen の開き方「{other}」は使えません（'r'、'w'、'a'）。", "Unknown permission '{other}' for fopen ('r', 'w', 'a')."),
    };
    let (fid, message) = match opened {
        Ok(file) => {
            let files = &mut interp.open_files.files;
            let fid = files.keys().next_back().map_or(3, |last| last + 1).max(3);
            files.insert(fid, file);
            (fid, String::new())
        }
        Err(e) => (-1, e.to_string()),
    };
    let mut out = vec![Array::scalar(f64::from(fid)).into()];
    if nargout >= 2 {
        out.push(Array::text(&message).into());
    }
    Ok(out)
}

fn fclose(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("fclose", &args, 1, 1)?;
    if is_text(&args[0]) && text(&args[0], "")? == "all" {
        interp.open_files.files.clear();
        return one(Array::scalar(0.0));
    }
    let fid = fid_of(&args[0])?;
    match interp.open_files.files.remove(&fid) {
        Some(OpenFile::Write(mut writer)) => writer.flush().or_else(|e| bail!("ファイルに書けません: {e}", "Cannot write the file: {e}"))?,
        Some(OpenFile::Read { .. }) => {}
        None => bail!("ファイル番号 {fid} は開いていません。", "File {fid} is not open."),
    }
    one(Array::scalar(0.0))
}

// 次の行。終わりなら -1
fn next_line(interp: &mut Interp, args: &[Value], keep_newline: bool, name: &str) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let fid = fid_of(&args[0])?;
    match interp.open_files.files.get_mut(&fid) {
        Some(OpenFile::Read { lines, next }) => match lines.get(*next) {
            Some(line) => {
                *next += 1;
                let line = if keep_newline { line.clone() } else { line.trim_end_matches(['\n', '\r']).to_string() };
                one(Array::text(&line))
            }
            None => one(Array::scalar(-1.0)),
        },
        Some(OpenFile::Write(_)) => bail!("ファイル番号 {fid} は書くために開いたので、読めません。", "File {fid} was opened for writing, so it cannot be read."),
        None => bail!("ファイル番号 {fid} は開いていません。", "File {fid} is not open."),
    }
}

fn fgetl(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    next_line(interp, &args, false, "fgetl")
}

fn fgets(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    next_line(interp, &args, true, "fgets")
}

fn feof(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("feof", &args, 1, 1)?;
    let fid = fid_of(&args[0])?;
    match interp.open_files.files.get(&fid) {
        Some(OpenFile::Read { lines, next }) => one(Array::logical(*next >= lines.len())),
        Some(OpenFile::Write(_)) => one(Array::logical(false)),
        None => bail!("ファイル番号 {fid} は開いていません。", "File {fid} is not open."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        let t = parse_table("t,x\n0,1.5\n1,\n2,3,9\n", &TableOptions::default()).unwrap();
        assert_eq!((t.rows, t.cols), (3, 3));
        assert_eq!(t.get(0, 1), 1.5);
        assert!(t.get(1, 1).is_nan());
        assert_eq!(t.get(2, 2), 9.0);
        let t = parse_table("1 2\n3   4\n", &TableOptions::default()).unwrap();
        assert_eq!(t.data, [1.0, 3.0, 2.0, 4.0]);
        let t = parse_table("# comment\n1\t2\n", &TableOptions::default()).unwrap();
        assert_eq!(t.data, [1.0, 2.0]);
    }

    #[test]
    fn numbers_round_trip() {
        for x in [0.1, 1.0 / 3.0, 1e-7, 6.02e23, -2.5, 0.0, 123456789.0] {
            assert_eq!(number_text(x).parse::<f64>().unwrap(), x, "{x}");
        }
        assert_eq!(number_text(0.1), "0.1");
        assert_eq!(number_text(1e-7), "1e-7");
    }
}
