// MAT ファイル（Level 5。MATLAB の v6・v7 と同じ形式）の読み書き。
//
// 書くときは圧縮しない v5 の形式にする（MATLAB の load と SciPy の loadmat で読める）。
// 伝達関数は num・den・Ts を持つ構造体として書き、読み込んだときに伝達関数に戻す（MATLAB の tf の形式は公開されていない）。
// 読むときは、MATLAB の既定（v7）の zlib で圧縮した要素も読む。数値・論理値・文字の 2 次元の行列と 1×1 の構造体を読み、
// 構造体の配列・セル配列・疎行列・オブジェクトなどは飛ばして、その名前を返す。v7.3（HDF5）は読めない。

use std::io::Read;

use std::sync::Arc;

use crate::control::Tf;
use crate::error::{Result, bail};
use crate::value::{Array, Class, Record, Value};
use crate::lang::pick;
use crate::tr;

// データ要素の型
const MI_INT8: u32 = 1;
const MI_UINT8: u32 = 2;
const MI_INT16: u32 = 3;
const MI_UINT16: u32 = 4;
const MI_INT32: u32 = 5;
const MI_UINT32: u32 = 6;
const MI_SINGLE: u32 = 7;
const MI_DOUBLE: u32 = 9;
const MI_INT64: u32 = 12;
const MI_UINT64: u32 = 13;
const MI_MATRIX: u32 = 14;
const MI_COMPRESSED: u32 = 15;
const MI_UTF8: u32 = 16;
const MI_UTF16: u32 = 17;
const MI_UTF32: u32 = 18;

// 配列の型
const MX_CELL: u8 = 1;
const MX_STRUCT: u8 = 2;
const MX_OBJECT: u8 = 3;
const MX_CHAR: u8 = 4;
const MX_SPARSE: u8 = 5;
const MX_DOUBLE: u8 = 6;
const MX_UINT8: u8 = 9;
const MX_UINT64: u8 = 15;

const FLAG_COMPLEX: u8 = 0x08;
const FLAG_LOGICAL: u8 = 0x02;

const HEADER_LEN: usize = 128;

/// 読み込んだ結果。skipped は読めなかった変数の名前と、その理由
#[derive(Debug, Default)]
pub struct MatContents {
    pub variables: Vec<(String, Value)>,
    pub skipped: Vec<(String, String)>,
}

// ==== 書き出し ====

fn push_element(out: &mut Vec<u8>, data_type: u32, data: &[u8]) {
    out.extend_from_slice(&data_type.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    // 8 バイトの境界にそろえる
    out.resize(out.len().next_multiple_of(8), 0);
}

/// MAT ファイルに書ける値か（関数ハンドルとエラーの情報は書けない）
pub fn savable(value: &Value) -> bool {
    match value {
        Value::Array(_) | Value::Tf(_) => true,
        Value::Record(r) => r.fields.iter().all(|(_, v)| savable(v)),
        Value::Func(_) | Value::Exception(_) => false,
    }
}

fn value_element(name: &str, value: &Value) -> Vec<u8> {
    match value {
        Value::Array(a) => matrix_element(name, a),
        Value::Tf(tf) => {
            let fields = [
                ("num".to_string(), Value::from(Array::row(tf.num.clone()))),
                ("den".to_string(), Array::row(tf.den.clone()).into()),
                ("Ts".to_string(), Array::scalar(tf.ts.unwrap_or(0.0)).into()),
            ];
            struct_element(name, &fields)
        }
        Value::Record(r) => struct_element(name, &r.fields),
        // savable で除いてある
        Value::Func(_) | Value::Exception(_) => Vec::new(),
    }
}

// 1×1 の構造体: フィールド名の長さ、フィールド名（NUL で埋めた固定長）、フィールドの値（名前のない行列）を並べる
fn struct_element(name: &str, fields: &[(String, Value)]) -> Vec<u8> {
    let mut body = Vec::new();
    push_element(&mut body, MI_UINT32, &[u32::from(MX_STRUCT).to_le_bytes(), 0u32.to_le_bytes()].concat());
    push_element(&mut body, MI_INT32, &[1i32.to_le_bytes(), 1i32.to_le_bytes()].concat());
    push_element(&mut body, MI_INT8, name.as_bytes());
    let longest = fields.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    let width = if longest < 32 { 32 } else { 64 };
    push_element(&mut body, MI_INT32, &(width as i32).to_le_bytes());
    let mut names = vec![0u8; width * fields.len()];
    for (i, (k, _)) in fields.iter().enumerate() {
        let bytes = &k.as_bytes()[..k.len().min(width - 1)];
        names[i * width..i * width + bytes.len()].copy_from_slice(bytes);
    }
    push_element(&mut body, MI_INT8, &names);
    for (_, v) in fields {
        body.extend(value_element("", v));
    }
    let mut element = Vec::with_capacity(body.len() + 8);
    push_element(&mut element, MI_MATRIX, &body);
    element
}

fn matrix_element(name: &str, a: &Array) -> Vec<u8> {
    let (class, mut flags) = match a.class {
        Class::Double => (MX_DOUBLE, 0),
        Class::Logical => (MX_UINT8, FLAG_LOGICAL),
        Class::Char => (MX_CHAR, 0),
    };
    if a.is_complex() {
        flags |= FLAG_COMPLEX;
    }
    let mut body = Vec::new();
    let flag_word = u32::from(class) | (u32::from(flags) << 8);
    push_element(&mut body, MI_UINT32, &[flag_word.to_le_bytes(), 0u32.to_le_bytes()].concat());
    push_element(&mut body, MI_INT32, &[(a.rows as i32).to_le_bytes(), (a.cols as i32).to_le_bytes()].concat());
    push_element(&mut body, MI_INT8, name.as_bytes());
    let encode = |values: &[f64]| -> (u32, Vec<u8>) {
        match a.class {
            Class::Double => (MI_DOUBLE, values.iter().flat_map(|x| x.to_le_bytes()).collect()),
            Class::Logical => (MI_UINT8, values.iter().map(|&x| u8::from(x != 0.0)).collect()),
            // 文字は UTF-8 で（SciPy と同じ。MATLAB も読める）。大きさは文字の数で書く
            Class::Char => (MI_UTF8, values.iter().map(|&x| char::from_u32(x as u32).unwrap_or('\u{FFFD}')).collect::<String>().into_bytes()),
        }
    };
    let (data_type, real) = encode(&a.data);
    push_element(&mut body, data_type, &real);
    if let Some(im) = &a.imag {
        let (data_type, imag) = encode(im);
        push_element(&mut body, data_type, &imag);
    }
    let mut element = Vec::with_capacity(body.len() + 8);
    push_element(&mut element, MI_MATRIX, &body);
    element
}

/// 変数を MAT ファイルの中身（バイト列）にする
pub fn write(variables: &[(String, Value)]) -> Vec<u8> {
    let mut out = Vec::new();
    let text = "MATLAB 5.0 MAT-file, written by modelab";
    let mut header = [b' '; 116];
    header[..text.len()].copy_from_slice(text.as_bytes());
    out.extend_from_slice(&header);
    // サブシステムのデータの位置（使わない）
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&0x0100u16.to_le_bytes());
    out.extend_from_slice(b"IM");
    for (name, value) in variables {
        out.extend(value_element(name, value));
    }
    out
}

// ==== 読み込み ====

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    big_endian: bool,
}

struct Element<'a> {
    data_type: u32,
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], big_endian: bool) -> Self {
        Self { bytes, pos: 0, big_endian }
    }

    fn u32_at(&self, at: usize) -> Result<u32> {
        let Some(b) = self.bytes.get(at..at + 4) else { bail!("MAT ファイルが途中で切れています。", "The MAT file is truncated.") };
        let b = [b[0], b[1], b[2], b[3]];
        Ok(if self.big_endian { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
    }

    fn at_end(&self) -> bool {
        self.pos + 8 > self.bytes.len()
    }

    // データ要素を 1 つ読む（4 バイト以下の小さな要素は、タグの中にデータがある）
    fn element(&mut self) -> Result<Element<'a>> {
        let first = self.u32_at(self.pos)?;
        if first >> 16 != 0 {
            let (data_type, len) = (first & 0xFFFF, (first >> 16) as usize);
            if len > 4 {
                bail!("MAT ファイルの小さなデータ要素の長さが正しくありません。", "Invalid length of a small data element in the MAT file.");
            }
            let data = &self.bytes[self.pos + 4..self.pos + 4 + len];
            self.pos += 8;
            return Ok(Element { data_type, data });
        }
        let data_type = first;
        let len = self.u32_at(self.pos + 4)? as usize;
        let start = self.pos + 8;
        let Some(data) = self.bytes.get(start..start + len) else { bail!("MAT ファイルが途中で切れています。", "The MAT file is truncated.") };
        // 圧縮した要素は 8 バイトの境界にそろえない
        self.pos = if data_type == MI_COMPRESSED { start + len } else { start + len.next_multiple_of(8) };
        Ok(Element { data_type, data })
    }
}

// データ要素の値を f64 にする（MATLAB は小さな整数の double を、小さな整数型で書くことがある）
fn numbers(element: &Element, big_endian: bool) -> Result<Vec<f64>> {
    macro_rules! read {
        ($t:ty, $n:expr) => {
            element
                .data
                .chunks_exact($n)
                .map(|c| {
                    let b: [u8; $n] = c.try_into().expect("長さは合っている");
                    (if big_endian { <$t>::from_be_bytes(b) } else { <$t>::from_le_bytes(b) }) as f64
                })
                .collect()
        };
    }
    Ok(match element.data_type {
        MI_INT8 => element.data.iter().map(|&b| f64::from(b as i8)).collect(),
        MI_UINT8 | MI_UTF8 => element.data.iter().map(|&b| f64::from(b)).collect(),
        MI_INT16 => read!(i16, 2),
        MI_UINT16 | MI_UTF16 => read!(u16, 2),
        MI_INT32 => read!(i32, 4),
        MI_UINT32 | MI_UTF32 => read!(u32, 4),
        MI_SINGLE => read!(f32, 4),
        MI_DOUBLE => read!(f64, 8),
        MI_INT64 => read!(i64, 8),
        MI_UINT64 => read!(u64, 8),
        other => bail!("MAT ファイルのデータ要素の型 {other} は読めません。", "Cannot read data elements of type {other} in the MAT file."),
    })
}

fn decode_chars(element: &Element, big_endian: bool) -> Result<Vec<f64>> {
    match element.data_type {
        MI_UTF8 => Ok(String::from_utf8_lossy(element.data).chars().map(|c| f64::from(c as u32)).collect()),
        MI_UTF16 | MI_UINT16 => {
            let units: Vec<u16> = numbers(element, big_endian)?.into_iter().map(|x| x as u16).collect();
            Ok(char::decode_utf16(units).map(|c| f64::from(c.unwrap_or('\u{FFFD}') as u32)).collect())
        }
        _ => numbers(element, big_endian),
    }
}

enum Parsed {
    Variable(String, Value),
    Skipped(String, String),
}

fn class_name(class: u8) -> &'static str {
    match class {
        MX_CELL => pick("セル配列", "a cell array"),
        MX_STRUCT => pick("構造体", "a struct"),
        MX_OBJECT => pick("オブジェクト", "an object"),
        MX_SPARSE => pick("疎行列", "a sparse matrix"),
        16 => pick("オブジェクト", "an object"),
        17 => pick("関数ハンドル", "a function handle"),
        _ => pick("読めない型", "an unsupported type"),
    }
}

fn parse_matrix(data: &[u8], big_endian: bool) -> Result<Parsed> {
    let mut r = Reader::new(data, big_endian);
    let flags = r.element()?;
    let flag_word = numbers(&flags, big_endian)?.first().copied().unwrap_or(0.0) as u32;
    let class = (flag_word & 0xFF) as u8;
    let bits = ((flag_word >> 8) & 0xFF) as u8;
    let dims: Vec<usize> = numbers(&r.element()?, big_endian)?.into_iter().map(|d| d as usize).collect();
    let name = String::from_utf8_lossy(r.element()?.data).into_owned();
    if class == MX_STRUCT {
        return parse_struct(&mut r, name, &dims, big_endian);
    }
    if !(class == MX_CHAR || (MX_DOUBLE..=MX_UINT64).contains(&class)) {
        return Ok(Parsed::Skipped(name, class_name(class).into()));
    }
    // 3 次元以上は、後ろの大きさがすべて 1 のときだけ読む
    if dims.len() > 2 && dims[2..].iter().any(|&d| d != 1) {
        return Ok(Parsed::Skipped(name, pick("3 次元以上の配列", "an array with 3 or more dimensions").into()));
    }
    let (rows, cols) = (dims.first().copied().unwrap_or(0), dims.get(1).copied().unwrap_or(1));
    let real_element = r.element()?;
    let real = if class == MX_CHAR { decode_chars(&real_element, big_endian)? } else { numbers(&real_element, big_endian)? };
    if real.len() != rows * cols {
        bail!("MAT ファイルの変数「{name}」の要素の数が大きさと合いません。", "The number of elements of '{name}' in the MAT file does not match its size.");
    }
    let imag = if bits & FLAG_COMPLEX != 0 { Some(numbers(&r.element()?, big_endian)?) } else { None };
    let array_class = if class == MX_CHAR {
        Class::Char
    } else if bits & FLAG_LOGICAL != 0 {
        Class::Logical
    } else {
        Class::Double
    };
    let mut array = Array::new(array_class, rows, cols, real);
    if let Some(im) = imag {
        if im.len() != rows * cols {
            bail!("MAT ファイルの変数「{name}」の虚部の要素の数が合いません。", "The number of imaginary elements of '{name}' in the MAT file does not match.");
        }
        array.imag = Some(im);
        array = array.simplify();
    }
    Ok(Parsed::Variable(name, array.into()))
}

// 1×1 の構造体を読む。num・den・Ts だけを持つものは伝達関数に戻す
fn parse_struct(r: &mut Reader, name: String, dims: &[usize], big_endian: bool) -> Result<Parsed> {
    if dims.iter().product::<usize>() != 1 {
        return Ok(Parsed::Skipped(name, pick("構造体の配列", "a struct array").into()));
    }
    let width = numbers(&r.element()?, big_endian)?.first().copied().unwrap_or(0.0) as usize;
    let names_element = r.element()?;
    if width == 0 {
        return Ok(Parsed::Variable(name, Value::Record(Arc::new(Record { fields: Vec::new() }))));
    }
    let names: Vec<String> = names_element
        .data
        .chunks(width)
        .map(|c| String::from_utf8_lossy(&c[..c.iter().position(|&b| b == 0).unwrap_or(c.len())]).into_owned())
        .collect();
    let mut fields = Vec::with_capacity(names.len());
    for field in names {
        let element = r.element()?;
        if element.data_type != MI_MATRIX {
            bail!("MAT ファイルの構造体「{name}」のフィールド「{field}」が読めません。", "Cannot read the field '{field}' of the struct '{name}' in the MAT file.");
        }
        // 空のフィールドは、中身のない行列の要素として書かれる
        let value = if element.data.is_empty() {
            Array::empty().into()
        } else {
            match parse_matrix(element.data, big_endian)? {
                Parsed::Variable(_, v) => v,
                Parsed::Skipped(_, reason) => {
                    return Ok(Parsed::Skipped(name, tr!("{reason}を含む構造体", "a struct containing {reason}")));
                }
            }
        };
        fields.push((field, value));
    }
    Ok(Parsed::Variable(name, transfer_function(&fields).unwrap_or_else(|| Value::Record(Arc::new(Record { fields })))))
}

// フィールドが num・den・Ts だけで、どれも実数のベクトルなら伝達関数
fn transfer_function(fields: &[(String, Value)]) -> Option<Value> {
    let get = |key: &str| -> Option<&Array> {
        match fields.iter().find(|(k, _)| k == key)?.1 {
            Value::Array(ref a) if a.class == Class::Double && !a.is_complex() && (a.is_vector() || a.is_empty()) => Some(a),
            _ => None,
        }
    };
    if fields.len() != 3 {
        return None;
    }
    let (num, den, ts) = (get("num")?, get("den")?, get("Ts")?);
    let ts = match ts.data.as_slice() {
        [t] if *t == 0.0 => None,
        [t] => Some(*t),
        _ => return None,
    };
    Tf::new(num.data.clone(), den.data.clone(), ts).ok().map(Value::from)
}

fn parse_elements(bytes: &[u8], big_endian: bool, contents: &mut MatContents) -> Result<()> {
    let mut r = Reader::new(bytes, big_endian);
    while !r.at_end() {
        let element = r.element()?;
        match element.data_type {
            MI_MATRIX => match parse_matrix(element.data, big_endian)? {
                Parsed::Variable(name, value) => contents.variables.push((name, value)),
                Parsed::Skipped(name, reason) => contents.skipped.push((name, reason)),
            },
            MI_COMPRESSED => {
                let mut inflated = Vec::new();
                flate2::read::ZlibDecoder::new(element.data)
                    .read_to_end(&mut inflated)
                    .or_else(|e| bail!("MAT ファイルの圧縮されたデータを読めません: {e}", "Cannot read the compressed data in the MAT file: {e}"))?;
                parse_elements(&inflated, big_endian, contents)?;
            }
            // ほかの要素は読み飛ばす
            _ => {}
        }
    }
    Ok(())
}

/// MAT ファイルの中身を読む
pub fn read(bytes: &[u8]) -> Result<MatContents> {
    if bytes.len() < HEADER_LEN {
        bail!("MAT ファイルではないか、壊れています。", "Not a MAT file, or the file is corrupt.");
    }
    let text = String::from_utf8_lossy(&bytes[..116]);
    if text.starts_with("MATLAB 7.3") {
        bail!("v7.3（HDF5）の MAT ファイルはまだ読めません。MATLAB で save(…, '-v7') として保存し直してください。", "v7.3 (HDF5) MAT files are not supported yet. Save the file again in MATLAB with save(…, '-v7').");
    }
    let big_endian = match &bytes[126..128] {
        b"IM" => false,
        b"MI" => true,
        _ => bail!("MAT ファイルではないか、v4 の古い形式です（v5 以降の形式だけ読めます）。", "Not a MAT file, or an old v4 file (only v5 and later can be read)."),
    };
    let mut contents = MatContents::default();
    parse_elements(&bytes[HEADER_LEN..], big_endian, &mut contents)?;
    Ok(contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let a = Array::num(2, 3, vec![1.0, 2.0, 3.0, 4.0, 5.5, -6.0]);
        let z = Array::complex(1, 2, vec![1.0, 0.0], vec![2.0, -1.0]);
        let b = Array::new(Class::Logical, 1, 3, vec![1.0, 0.0, 1.0]);
        let s = Array::text("日本語 OK");
        let e = Array::empty();
        let variables: Vec<(String, Value)> =
            [("A", a), ("z", z), ("b", b), ("s", s), ("e", e)].into_iter().map(|(n, v)| (n.to_string(), v.into())).collect();
        let contents = read(&write(&variables)).unwrap();
        assert!(contents.skipped.is_empty());
        assert_eq!(contents.variables, variables);
    }

    #[test]
    fn transfer_functions_and_structs() {
        let g = Value::from(Tf::new(vec![1.0, 3.0], vec![1.0, 2.0, 1.0], None).unwrap());
        let d = Value::from(Tf::new(vec![0.5], vec![1.0, -0.5], Some(0.1)).unwrap());
        let info = Value::Record(Arc::new(Record::new(vec![
            ("RiseTime", Array::scalar(1.5).into()),
            ("Name", Array::text("step").into()),
            ("Empty", Array::empty().into()),
            ("Inner", Value::Record(Arc::new(Record::new(vec![("x", Array::row(vec![1.0, 2.0]).into())])))),
        ])));
        let variables: Vec<(String, Value)> = vec![("G".into(), g), ("D".into(), d), ("info".into(), info)];
        let contents = read(&write(&variables)).unwrap();
        assert!(contents.skipped.is_empty());
        assert_eq!(contents.variables, variables);
    }

    #[test]
    fn rejects_other_files() {
        assert!(read(b"short").is_err());
        let mut v73 = vec![b' '; 128];
        v73[..19].copy_from_slice(b"MATLAB 7.3 MAT-file");
        assert!(read(&v73).unwrap_err().message.contains("v7.3"));
    }
}
