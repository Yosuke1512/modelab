// MAT ファイル（Level 5。MATLAB の v6・v7 と同じ形式）の読み書き。
//
// 書くときは圧縮しない v5 の形式にする（MATLAB の load と SciPy の loadmat で読める）。
// 読むときは、MATLAB の既定（v7）の zlib で圧縮した要素も読む。数値・論理値・文字の 2 次元の行列だけを読み、
// 構造体・セル配列・疎行列・オブジェクトなどは飛ばして、その名前を返す。v7.3（HDF5）は読めない。

use std::io::Read;

use crate::error::{Result, bail};
use crate::value::{Array, Class};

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
    pub variables: Vec<(String, Array)>,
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
pub fn write(variables: &[(String, Array)]) -> Vec<u8> {
    let mut out = Vec::new();
    let text = "MATLAB 5.0 MAT-file, written by modelab";
    let mut header = [b' '; 116];
    header[..text.len()].copy_from_slice(text.as_bytes());
    out.extend_from_slice(&header);
    // サブシステムのデータの位置（使わない）
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&0x0100u16.to_le_bytes());
    out.extend_from_slice(b"IM");
    for (name, a) in variables {
        out.extend(matrix_element(name, a));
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
        let Some(b) = self.bytes.get(at..at + 4) else { bail!("MAT ファイルが途中で切れています。") };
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
                bail!("MAT ファイルの小さなデータ要素の長さが正しくありません。");
            }
            let data = &self.bytes[self.pos + 4..self.pos + 4 + len];
            self.pos += 8;
            return Ok(Element { data_type, data });
        }
        let data_type = first;
        let len = self.u32_at(self.pos + 4)? as usize;
        let start = self.pos + 8;
        let Some(data) = self.bytes.get(start..start + len) else { bail!("MAT ファイルが途中で切れています。") };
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
        other => bail!("MAT ファイルのデータ要素の型 {other} は読めません。"),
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
    Variable(String, Array),
    Skipped(String, String),
}

fn class_name(class: u8) -> &'static str {
    match class {
        MX_CELL => "セル配列",
        MX_STRUCT => "構造体",
        MX_OBJECT => "オブジェクト",
        MX_SPARSE => "疎行列",
        16 => "オブジェクト",
        17 => "関数ハンドル",
        _ => "読めない型",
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
    if !(class == MX_CHAR || (MX_DOUBLE..=MX_UINT64).contains(&class)) {
        return Ok(Parsed::Skipped(name, class_name(class).into()));
    }
    // 3 次元以上は、後ろの大きさがすべて 1 のときだけ読む
    if dims.len() > 2 && dims[2..].iter().any(|&d| d != 1) {
        return Ok(Parsed::Skipped(name, "3 次元以上の配列".into()));
    }
    let (rows, cols) = (dims.first().copied().unwrap_or(0), dims.get(1).copied().unwrap_or(1));
    let real_element = r.element()?;
    let real = if class == MX_CHAR { decode_chars(&real_element, big_endian)? } else { numbers(&real_element, big_endian)? };
    if real.len() != rows * cols {
        bail!("MAT ファイルの変数「{name}」の要素の数が大きさと合いません。");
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
            bail!("MAT ファイルの変数「{name}」の虚部の要素の数が合いません。");
        }
        array.imag = Some(im);
        array = array.simplify();
    }
    Ok(Parsed::Variable(name, array))
}

fn parse_elements(bytes: &[u8], big_endian: bool, contents: &mut MatContents) -> Result<()> {
    let mut r = Reader::new(bytes, big_endian);
    while !r.at_end() {
        let element = r.element()?;
        match element.data_type {
            MI_MATRIX => match parse_matrix(element.data, big_endian)? {
                Parsed::Variable(name, array) => contents.variables.push((name, array)),
                Parsed::Skipped(name, reason) => contents.skipped.push((name, reason)),
            },
            MI_COMPRESSED => {
                let mut inflated = Vec::new();
                flate2::read::ZlibDecoder::new(element.data)
                    .read_to_end(&mut inflated)
                    .or_else(|e| bail!("MAT ファイルの圧縮されたデータを読めません: {e}"))?;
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
        bail!("MAT ファイルではないか、壊れています。");
    }
    let text = String::from_utf8_lossy(&bytes[..116]);
    if text.starts_with("MATLAB 7.3") {
        bail!("v7.3（HDF5）の MAT ファイルはまだ読めません。MATLAB で save(…, '-v7') として保存し直してください。");
    }
    let big_endian = match &bytes[126..128] {
        b"IM" => false,
        b"MI" => true,
        _ => bail!("MAT ファイルではないか、v4 の古い形式です（v5 以降の形式だけ読めます）。"),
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
        let variables: Vec<(String, Array)> =
            [("A", a), ("z", z), ("b", b), ("s", s), ("e", e)].into_iter().map(|(n, v)| (n.to_string(), v)).collect();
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
