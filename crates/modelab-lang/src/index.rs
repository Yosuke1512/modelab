// 添字による読み出し・代入・削除。添字は 1 始まりで、列優先の線形の添字（A(k)）と、
// 行と列の添字（A(i, j)）がある。

use std::collections::HashSet;

use crate::display::fmt_g;
use crate::error::{Result, bail};
use crate::value::{Array, Class};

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
    if a.class == Class::Logical {
        let idx: Vec<usize> = a.data.iter().enumerate().filter(|(_, x)| **x != 0.0).map(|(i, _)| i).collect();
        let k = idx.len();
        let (rows, cols) = if a.rows == 1 { (1, k) } else { (k, 1) };
        return Ok(Sub::Pos { idx, rows, cols });
    }
    let mut idx = Vec::with_capacity(a.numel());
    for &v in &a.data {
        if !(v >= 1.0 && v.fract() == 0.0 && v.is_finite()) {
            bail!("添字は正の整数か論理値にしてください（{}）。", fmt_g(v, 5));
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
        bail!("3 次元以上の添字は使えません。");
    }
    Ok(subs)
}

fn check_bounds(idx: &[usize], n: usize, what: &str) -> Result<()> {
    if let Some(&i) = idx.iter().find(|&&i| i >= n) {
        bail!("{what}の添字が範囲外です: {}（{what}の数は {n}）。", i + 1);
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
        return Ok(Array::new(a.class, n, 1, a.data.clone()));
    };
    check_bounds(idx, n, "要素")?;
    let data: Vec<f64> = idx.iter().map(|&i| a.data[i]).collect();
    let k = data.len();
    // ベクトルをベクトルの添字で読むと、元のベクトルの向きになる
    let index_is_vector = *rows == 1 || *cols == 1;
    let (r, c) = if index_is_vector && a.rows == 1 && a.cols != 1 {
        (1, k)
    } else if index_is_vector && a.cols == 1 && a.rows != 1 {
        (k, 1)
    } else {
        (*rows, *cols)
    };
    Ok(Array::new(a.class, r, c, data))
}

fn read_2d(a: &Array, r: &Sub, c: &Sub) -> Result<Array> {
    let ri = positions(r, a.rows);
    let ci = positions(c, a.cols);
    check_bounds(&ri, a.rows, "行")?;
    check_bounds(&ci, a.cols, "列")?;
    let mut data = Vec::with_capacity(ri.len() * ci.len());
    for &j in &ci {
        for &i in &ri {
            data.push(a.data[j * a.rows + i]);
        }
    }
    Ok(Array::new(a.class, ri.len(), ci.len(), data))
}

/// 列を 1 つ取り出す（for v = A の v）
pub fn column(a: &Array, c: usize) -> Array {
    Array::new(a.class, a.rows, 1, a.data[c * a.rows..(c + 1) * a.rows].to_vec())
}

/// A(subs) = rhs。a はその場で書き換える。エラーのときは a を変えない（確かめてから書き換える）
/// defined: 代入前から変数があったか（なければ a は空で、型は右辺に合わせる）
pub fn assign(a: &mut Array, defined: bool, subs: &[Sub], rhs: Array) -> Result<()> {
    let subs = normalize(subs)?;
    let deleting = rhs.class == Class::Double && rhs.rows == 0 && rhs.cols == 0;
    if deleting {
        if !defined {
            bail!("未定義の変数からは要素を削除できません。");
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
    match subs {
        [] => bail!("添字のない代入はできません。"),
        [sub] => assign_linear(a, sub, class, &rhs),
        [r, c] => assign_2d(a, r, c, class, &rhs),
        _ => unreachable!(),
    }
}

fn check_count(targets: usize, rhs: &Array) -> Result<()> {
    if !rhs.is_scalar() && rhs.numel() != targets {
        bail!("代入する要素の数が合いません（左辺は {targets} 個、右辺は {} 個）。", rhs.numel());
    }
    Ok(())
}

fn rhs_value(rhs: &Array, k: usize) -> f64 {
    if rhs.is_scalar() { rhs.data[0] } else { rhs.data[k] }
}

fn assign_linear(a: &mut Array, sub: &Sub, class: Class, rhs: &Array) -> Result<()> {
    let idx = positions(sub, a.numel());
    check_count(idx.len(), rhs)?;
    let needed = idx.iter().max().map_or(0, |m| m + 1);
    if needed > a.numel() {
        if a.is_empty() {
            *a = Array::new(a.class, 1, needed, vec![0.0; needed]);
        } else if a.rows == 1 {
            a.cols = needed;
            a.data.resize(needed, 0.0);
        } else if a.cols == 1 {
            a.rows = needed;
            a.data.resize(needed, 0.0);
        } else {
            bail!("{} の行列は、線形の添字では広げられません。A(i, j) の形で指定してください。", a.size_text());
        }
    }
    for (k, &i) in idx.iter().enumerate() {
        a.data[i] = rhs_value(rhs, k);
    }
    a.class = class;
    Ok(())
}

fn assign_2d(a: &mut Array, r: &Sub, c: &Sub, class: Class, rhs: &Array) -> Result<()> {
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
        let mut data = vec![0.0; rows * cols];
        for j in 0..a.cols {
            data[j * rows..j * rows + a.rows].copy_from_slice(&a.data[j * a.rows..(j + 1) * a.rows]);
        }
        *a = Array::new(a.class, rows, cols, data);
    }
    let mut k = 0;
    for &j in &ci {
        for &i in &ri {
            a.data[j * rows + i] = rhs_value(rhs, k);
            k += 1;
        }
    }
    a.class = class;
    Ok(())
}

fn delete(a: &Array, subs: &[Sub]) -> Result<Array> {
    match subs {
        [Sub::All] => Ok(Array::new(a.class, 0, 0, Vec::new())),
        [Sub::Pos { idx, .. }] => {
            check_bounds(idx, a.numel(), "要素")?;
            let removed: HashSet<usize> = idx.iter().copied().collect();
            let data: Vec<f64> = a.data.iter().enumerate().filter(|(i, _)| !removed.contains(i)).map(|(_, &x)| x).collect();
            let k = data.len();
            let (rows, cols) = if a.cols == 1 && a.rows != 1 { (k, 1) } else { (1, k) };
            Ok(Array::new(a.class, rows, cols, data))
        }
        [r, c] => {
            let ri = positions(r, a.rows);
            let ci = positions(c, a.cols);
            check_bounds(&ri, a.rows, "行")?;
            check_bounds(&ci, a.cols, "列")?;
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
                bail!("削除するときは、行か列の全体を「:」で指定してください（A(2, :) = [] など）。");
            }
        }
        _ => bail!("添字のない削除はできません。"),
    }
}
