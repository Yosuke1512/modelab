// 添字による読み出し・代入・削除。添字は 1 始まりで、列優先の線形の添字（A(k)）と、
// 行と列の添字（A(i, j)）がある。複素数の行列では、実部と虚部を同じ位置で扱う。

use std::collections::HashSet;

use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::value::{Array, Class};
use crate::lang::pick;

#[derive(Debug, Clone, PartialEq)]
pub enum Sub {
    // 「:」（すべて）
    All,
    // 0 始まりの位置と、添字そのものの形（結果の形を決めるのに使う）
    Pos { idx: Vec<usize>, rows: usize, cols: usize },
}

pub fn to_sub(a: &Array) -> Result<Sub> {
    if a.class == Class::Char && a.to_text() == ":" {
        return Ok(Sub::All);
    }
    if a.is_complex() {
        bail!("添字に複素数は使えません。", "Indices cannot be complex.");
    }
    if a.class == Class::Logical {
        let idx: Vec<usize> = a.data.iter().enumerate().filter(|(_, x)| **x != 0.0).map(|(i, _)| i).collect();
        let k = idx.len();
        let (rows, cols) = if a.rows == 1 { (1, k) } else { (k, 1) };
        return Ok(Sub::Pos { idx, rows, cols });
    }
    let mut idx = Vec::with_capacity(a.numel());
    for &v in &a.data {
        if !(v >= 1.0 && v.fract() == 0.0 && v.is_finite()) {
            bail!("添字は正の整数か論理値にしてください（{}）。", "Indices must be positive integers or logical values ({}).", fmt_g(v, 5));
        }
        idx.push(v as usize - 1);
    }
    Ok(Sub::Pos { idx, rows: a.rows, cols: a.cols })
}

fn positions(sub: &Sub, n: usize) -> Vec<usize> {
    match sub {
        Sub::All => (0..n).collect(),
        Sub::Pos { idx, .. } => idx.clone(),
    }
}

fn is_one(sub: &Sub) -> bool {
    matches!(sub, Sub::Pos { idx, .. } if idx == &[0])
}

// 3 つ目以降の添字が 1 だけなら、2 次元の添字として扱う
fn normalize(subs: &[Sub]) -> Result<&[Sub]> {
    if subs.len() > 2 {
        if subs[2..].iter().all(is_one) {
            return Ok(&subs[..2]);
        }
        bail!("3 次元以上の添字は使えません。", "Indices with 3 or more dimensions are not supported.");
    }
    Ok(subs)
}

fn check_bounds(idx: &[usize], n: usize, what: &str) -> Result<()> {
    if let Some(&i) = idx.iter().find(|&&i| i >= n) {
        bail!("{what}の添字が範囲外です: {}（{what}の数は {n}）。", "Index {} is out of range ({n} {what}).", i + 1);
    }
    Ok(())
}

pub fn read(a: &Array, subs: &[Sub]) -> Result<Array> {
    match normalize(subs)? {
        [] => Ok(a.clone()),
        [sub] => read_linear(a, sub),
        [r, c] => read_2d(a, r, c),
        _ => unreachable!(),
    }
}

fn read_linear(a: &Array, sub: &Sub) -> Result<Array> {
    let n = a.numel();
    let Sub::Pos { idx, rows, cols } = sub else {
        return Ok(a.gather(n, 1, &(0..n).collect::<Vec<_>>()));
    };
    check_bounds(idx, n, pick("要素", "elements"))?;
    let k = idx.len();
    // ベクトルをベクトルの添字で読むと、元のベクトルの向きになる
    let index_is_vector = *rows == 1 || *cols == 1;
    let (r, c) = if index_is_vector && a.rows == 1 && a.cols != 1 {
        (1, k)
    } else if index_is_vector && a.cols == 1 && a.rows != 1 {
        (k, 1)
    } else {
        (*rows, *cols)
    };
    Ok(a.gather(r, c, idx))
}

fn read_2d(a: &Array, r: &Sub, c: &Sub) -> Result<Array> {
    let ri = positions(r, a.rows);
    let ci = positions(c, a.cols);
    check_bounds(&ri, a.rows, pick("行", "rows"))?;
    check_bounds(&ci, a.cols, pick("列", "columns"))?;
    let idx: Vec<usize> = ci.iter().flat_map(|&j| ri.iter().map(move |&i| j * a.rows + i)).collect();
    Ok(a.gather(ri.len(), ci.len(), &idx))
}

/// 列を 1 つ取り出す（for v = A の v）
pub fn column(a: &Array, c: usize) -> Array {
    a.gather(a.rows, 1, &(c * a.rows..(c + 1) * a.rows).collect::<Vec<_>>())
}

/// A(subs) = rhs。a はその場で書き換える。エラーのときは a を変えない（確かめてから書き換える）
/// defined: 代入前から変数があったか（なければ a は空で、型は右辺に合わせる）
pub fn assign(a: &mut Array, defined: bool, subs: &[Sub], rhs: Array) -> Result<()> {
    let subs = normalize(subs)?;
    let deleting = rhs.class == Class::Double && rhs.rows == 0 && rhs.cols == 0;
    if deleting {
        if !defined {
            bail!("未定義の変数からは要素を削除できません。", "Cannot delete elements from an undefined variable.");
        }
        *a = delete(a, subs)?;
        return Ok(());
    }
    // 文字の行列に数値を入れると文字のまま。論理値の行列に数値を入れると数値になる
    let class = match (a.class, rhs.class) {
        _ if !defined => rhs.class,
        (x, y) if x == y => x,
        (Class::Char, _) => Class::Char,
        _ => Class::Double,
    };
    if rhs.is_complex() && class != Class::Double {
        bail!("文字や論理値の行列に、複素数は代入できません。", "Cannot assign complex values to a char or logical matrix.");
    }
    let targets = match subs {
        [] => bail!("添字のない代入はできません。", "Assignment needs an index."),
        [sub] => prepare_linear(a, sub, &rhs)?,
        [r, c] => prepare_2d(a, r, c, &rhs)?,
        _ => unreachable!(),
    };
    // ここからは失敗しない
    if rhs.is_complex() {
        a.make_complex();
    }
    for (k, &i) in targets.iter().enumerate() {
        let source = if rhs.is_scalar() { 0 } else { k };
        a.data[i] = rhs.data[source];
        if let Some(im) = &mut a.imag {
            im[i] = rhs.im(source);
        }
    }
    a.class = class;
    // 複素数の行列に実数を入れて虚部がすべて 0 になったら、実数に戻す
    if a.is_complex() && !rhs.is_complex() {
        let simplified = std::mem::replace(a, Array::empty()).simplify();
        *a = simplified;
    }
    Ok(())
}

fn check_count(targets: usize, rhs: &Array) -> Result<()> {
    if !rhs.is_scalar() && rhs.numel() != targets {
        bail!("代入する要素の数が合いません（左辺は {targets} 個、右辺は {} 個）。", "The numbers of elements do not match in the assignment ({targets} on the left, {} on the right).", rhs.numel());
    }
    Ok(())
}

// 必要なら a を広げ、代入する位置（列優先）を返す
fn prepare_linear(a: &mut Array, sub: &Sub, rhs: &Array) -> Result<Vec<usize>> {
    let idx = positions(sub, a.numel());
    check_count(idx.len(), rhs)?;
    let needed = idx.iter().max().map_or(0, |m| m + 1);
    if needed > a.numel() {
        let (rows, cols) = if a.is_empty() || a.rows == 1 {
            (1, needed)
        } else if a.cols == 1 {
            (needed, 1)
        } else {
            bail!("{} の行列は、線形の添字では広げられません。A(i, j) の形で指定してください。", "A {} matrix cannot be grown with a linear index. Use the form A(i, j).", a.size_text());
        };
        a.rows = rows;
        a.cols = cols;
        a.data.resize(needed, 0.0);
        if let Some(im) = &mut a.imag {
            im.resize(needed, 0.0);
        }
    }
    Ok(idx)
}

fn prepare_2d(a: &mut Array, r: &Sub, c: &Sub, rhs: &Array) -> Result<Vec<usize>> {
    // 空の変数に「:」で代入するときは、右辺から大きさを決める
    let fresh = a.rows == 0 && a.cols == 0;
    let count_for_all = |other: &Sub, own: usize, from_rhs: usize| -> usize {
        if !fresh {
            return own;
        }
        if rhs.is_scalar() {
            return 1;
        }
        match other {
            Sub::Pos { idx, .. } if !idx.is_empty() => rhs.numel() / idx.len(),
            _ => from_rhs,
        }
    };
    let ri = positions(r, count_for_all(c, a.rows, rhs.rows));
    let ci = positions(c, count_for_all(r, a.cols, rhs.cols));
    check_count(ri.len() * ci.len(), rhs)?;
    let rows = a.rows.max(ri.iter().max().map_or(0, |m| m + 1));
    let cols = a.cols.max(ci.iter().max().map_or(0, |m| m + 1));
    if rows != a.rows || cols != a.cols {
        let grow = |old: &[f64]| {
            let mut data = vec![0.0; rows * cols];
            for j in 0..a.cols {
                data[j * rows..j * rows + a.rows].copy_from_slice(&old[j * a.rows..(j + 1) * a.rows]);
            }
            data
        };
        let data = grow(&a.data);
        let imag = a.imag.as_deref().map(grow);
        *a = Array { class: a.class, rows, cols, data, imag };
    }
    Ok(ci.iter().flat_map(|&j| ri.iter().map(move |&i| j * rows + i)).collect())
}

fn delete(a: &Array, subs: &[Sub]) -> Result<Array> {
    match subs {
        [Sub::All] => Ok(Array::new(a.class, 0, 0, Vec::new())),
        [Sub::Pos { idx, .. }] => {
            check_bounds(idx, a.numel(), pick("要素", "elements"))?;
            let removed: HashSet<usize> = idx.iter().copied().collect();
            let keep: Vec<usize> = (0..a.numel()).filter(|i| !removed.contains(i)).collect();
            let k = keep.len();
            let (rows, cols) = if a.cols == 1 && a.rows != 1 { (k, 1) } else { (1, k) };
            Ok(a.gather(rows, cols, &keep))
        }
        [r, c] => {
            let ri = positions(r, a.rows);
            let ci = positions(c, a.cols);
            check_bounds(&ri, a.rows, pick("行", "rows"))?;
            check_bounds(&ci, a.cols, pick("列", "columns"))?;
            let all_rows = ri.iter().copied().collect::<HashSet<_>>().len() == a.rows;
            let all_cols = ci.iter().copied().collect::<HashSet<_>>().len() == a.cols;
            if all_cols {
                let removed: HashSet<usize> = ri.into_iter().collect();
                let keep: Vec<usize> = (0..a.rows).filter(|i| !removed.contains(i)).collect();
                read_2d(a, &Sub::Pos { rows: keep.len(), cols: 1, idx: keep }, &Sub::All)
            } else if all_rows {
                let removed: HashSet<usize> = ci.into_iter().collect();
                let keep: Vec<usize> = (0..a.cols).filter(|j| !removed.contains(j)).collect();
                read_2d(a, &Sub::All, &Sub::Pos { rows: 1, cols: keep.len(), idx: keep })
            } else {
                bail!("削除するときは、行か列の全体を「:」で指定してください（A(2, :) = [] など）。", "To delete, select whole rows or columns with ':' (such as A(2, :) = []).");
            }
        }
        _ => bail!("添字のない削除はできません。", "Deletion needs an index."),
    }
}
