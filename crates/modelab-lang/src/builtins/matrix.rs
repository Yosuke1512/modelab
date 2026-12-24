// 行列を作る・調べる・並べ替える組み込み関数。

use super::{Builtin, array, arity, count, dim_arg, dims, is_text, lane_positions, lanes_c, number, one, text};
use crate::error::{Result, bail};
use crate::interp::{Interp, Rng, concat_h, concat_v};
use crate::ops;
use crate::value::{Array, C64, Class, Value};
use crate::lang::pick;

pub(super) const TABLE: &[(&str, Builtin)] = &[
    ("zeros", zeros),
    ("ones", ones),
    ("eye", eye),
    ("rand", rand),
    ("randn", randn),
    ("rng", rng),
    ("linspace", linspace),
    ("logspace", logspace),
    ("colon", colon),
    ("magic", magic),
    ("diag", diag),
    ("repmat", repmat),
    ("reshape", reshape),
    ("fliplr", fliplr),
    ("flipud", flipud),
    ("circshift", circshift),
    ("cat", cat),
    ("horzcat", horzcat),
    ("vertcat", vertcat),
    ("size", size),
    ("numel", numel),
    ("length", length),
    ("ndims", ndims),
    ("find", find),
    ("any", any),
    ("all", all),
    ("cumsum", cumsum),
    ("cumprod", cumprod),
    ("sort", sort),
    ("unique", unique),
    ("double", double),
    ("logical", logical),
    ("char", char),
    ("transpose", transpose),
];

fn zeros(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let (r, c) = dims("zeros", &args)?;
    one(Array::zeros(r, c))
}

fn ones(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let (r, c) = dims("ones", &args)?;
    one(Array::num(r, c, vec![1.0; r * c]))
}

fn eye(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let (r, c) = dims("eye", &args)?;
    let mut m = Array::zeros(r, c);
    for i in 0..r.min(c) {
        m.data[i * r + i] = 1.0;
    }
    one(m)
}

fn rand(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let (r, c) = dims("rand", &args)?;
    one(Array::num(r, c, (0..r * c).map(|_| interp.rng.uniform()).collect()))
}

fn randn(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    let (r, c) = dims("randn", &args)?;
    one(Array::num(r, c, (0..r * c).map(|_| interp.rng.normal()).collect()))
}

// rng(seed) か rng('default') で乱数の種を決める
fn rng(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("rng", &args, 1, 2)?;
    let seed = if is_text(&args[0]) {
        match text(&args[0], "")?.as_str() {
            "default" => 0,
            "shuffle" => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64),
            other => bail!("rng の「{other}」は使えません（数値、'default'、'shuffle'）。", "Unknown option '{other}' for rng (a number, 'default', 'shuffle')."),
        }
    } else {
        count(array(&args, 0)?, pick("rng の種", "the seed in rng"))? as u64
    };
    interp.rng = Rng::new(seed);
    Ok(Vec::new())
}

fn linear_points(a: f64, b: f64, n: usize) -> Vec<f64> {
    match n {
        0 => Vec::new(),
        1 => vec![b],
        _ => (0..n).map(|k| if k == n - 1 { b } else { a + (b - a) * k as f64 / (n - 1) as f64 }).collect(),
    }
}

fn linspace(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("linspace", &args, 2, 3)?;
    let a = number(array(&args, 0)?, pick("linspace の始め", "the start in linspace"))?;
    let b = number(array(&args, 1)?, pick("linspace の終わり", "the end in linspace"))?;
    let n = match args.get(2) {
        Some(n) => count(n.array()?, pick("linspace の点の数", "the number of points in linspace"))?,
        None => 100,
    };
    one(Array::row(linear_points(a, b, n)))
}

fn logspace(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("logspace", &args, 2, 3)?;
    let a = number(array(&args, 0)?, pick("logspace の始め", "the start in logspace"))?;
    let b = number(array(&args, 1)?, pick("logspace の終わり", "the end in logspace"))?;
    let n = match args.get(2) {
        Some(n) => count(n.array()?, pick("logspace の点の数", "the number of points in logspace"))?,
        None => 50,
    };
    one(Array::row(linear_points(a, b, n).into_iter().map(|e| 10_f64.powf(e)).collect()))
}

fn colon(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("colon", &args, 2, 3)?;
    let values: Vec<f64> = (0..args.len()).map(|k| number(array(&args, k)?, pick("colon の引数", "the arguments of colon"))).collect::<Result<_>>()?;
    let (start, step, stop) = match values.as_slice() {
        [a, b] => (*a, 1.0, *b),
        [a, s, b] => (*a, *s, *b),
        _ => unreachable!(),
    };
    one(ops::range(start, step, stop))
}

// 魔方陣（MATLAB と同じ作り方）
fn magic(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("magic", &args, 1, 1)?;
    let n = count(array(&args, 0)?, pick("magic の大きさ", "the size in magic"))?;
    let m = magic_square(n);
    let mut data = Vec::with_capacity(n * n);
    for j in 0..n {
        for row in &m {
            data.push(row[j]);
        }
    }
    one(Array::num(n, n, data))
}

fn magic_square(n: usize) -> Vec<Vec<f64>> {
    let mut m = vec![vec![0.0; n]; n];
    if n % 2 == 1 {
        // M(i, j) = n·mod(i + j − (n + 3)/2, n) + mod(i + 2j − 2, n) + 1（i, j は 1 から）
        let n_i = n as i64;
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let (i1, j1) = (i as i64 + 1, j as i64 + 1);
                let a = (i1 + j1 - (n_i + 3) / 2).rem_euclid(n_i);
                let b = (i1 + 2 * j1 - 2).rem_euclid(n_i);
                *cell = (n_i * a + b + 1) as f64;
            }
        }
    } else if n.is_multiple_of(4) {
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let k = (i * n + j + 1) as f64;
                let flip = ((i + 1) % 4) / 2 == ((j + 1) % 4) / 2;
                *cell = if flip { (n * n + 1) as f64 - k } else { k };
            }
        }
    } else if n > 0 {
        // n = 4k + 2: 4 つの奇数次の魔方陣を並べ、一部の行を入れ替える
        let p = n / 2;
        let a = magic_square(p);
        let pp = (p * p) as f64;
        for i in 0..p {
            for j in 0..p {
                m[i][j] = a[i][j];
                m[i][j + p] = a[i][j] + 2.0 * pp;
                m[i + p][j] = a[i][j] + 3.0 * pp;
                m[i + p][j + p] = a[i][j] + pp;
            }
        }
        if n == 2 {
            return m;
        }
        let k = (n - 2) / 4;
        let swap = |m: &mut Vec<Vec<f64>>, i: usize, j: usize| {
            let top = m[i][j];
            m[i][j] = m[i + p][j];
            m[i + p][j] = top;
        };
        for i in 0..p {
            for j in (0..k).chain(n - k + 1..n) {
                swap(&mut m, i, j);
            }
        }
        for j in [0, k] {
            swap(&mut m, k, j);
        }
    }
    m
}

fn diag(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("diag", &args, 1, 2)?;
    let a = array(&args, 0)?;
    let k = match args.get(1) {
        Some(k) => number(k.array()?, pick("diag の位置", "the diagonal in diag"))? as isize,
        None => 0,
    };
    if a.is_vector() && !a.is_empty() {
        let n = a.numel() + k.unsigned_abs();
        let mut values = vec![C64::new(0.0, 0.0); n * n];
        for i in 0..a.numel() {
            let (r, c) = if k >= 0 { (i, i + k as usize) } else { (i + k.unsigned_abs(), i) };
            values[c * n + r] = a.c(i);
        }
        return one(Array::from_complex(n, n, values).with_class(a.class));
    }
    let mut positions = Vec::new();
    let (mut r, mut c) = if k >= 0 { (0, k as usize) } else { (k.unsigned_abs(), 0) };
    while r < a.rows && c < a.cols {
        positions.push(c * a.rows + r);
        r += 1;
        c += 1;
    }
    one(a.gather(positions.len(), 1, &positions))
}

// repmat(A, m, n)、repmat(A, [m n])、repmat(A, n)
fn repmat(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("repmat", &args, 2, 3)?;
    let a = array(&args, 0)?;
    let (m, n) = dims("repmat", &args[1..])?;
    let (rows, cols) = (a.rows * m, a.cols * n);
    let mut idx = Vec::with_capacity(rows * cols);
    for c in 0..cols {
        for r in 0..rows {
            idx.push((c % a.cols) * a.rows + r % a.rows);
        }
    }
    one(a.gather(rows, cols, &idx))
}

// reshape(A, m, n)、reshape(A, [m n])。どちらか一方は [] にでき、要素の数から決める
fn reshape(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("reshape", &args, 2, 3)?;
    let a = array(&args, 0)?;
    let n = a.numel();
    let (rows, cols) = if args.len() == 2 {
        let shape = array(&args, 1)?;
        if shape.numel() != 2 {
            bail!("reshape の大きさは [行 列] の形で指定してください。", "Give the size in reshape as [rows cols].");
        }
        (Some(shape.data[0] as usize), Some(shape.data[1] as usize))
    } else {
        let side = |v: &Value| -> Result<Option<usize>> {
            let x = v.array()?;
            if x.is_empty() { Ok(None) } else { Ok(Some(count(x, pick("reshape の大きさ", "the size in reshape"))?)) }
        };
        (side(&args[1])?, side(&args[2])?)
    };
    let (rows, cols) = match (rows, cols) {
        (Some(r), Some(c)) => (r, c),
        (Some(r), None) if r > 0 && n % r == 0 => (r, n / r),
        (None, Some(c)) if c > 0 && n % c == 0 => (n / c, c),
        _ => bail!("reshape の大きさを、要素の数 {n} から決められません。", "Cannot determine the size in reshape from the number of elements {n}."),
    };
    if rows * cols != n {
        bail!("reshape で要素の数を変えることはできません（{n} 個を {rows}×{cols} に）。", "reshape cannot change the number of elements ({n} into {rows}×{cols}).");
    }
    let mut reshaped = a.clone();
    reshaped.rows = rows;
    reshaped.cols = cols;
    one(reshaped)
}

fn fliplr(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("fliplr", &args, 1, 1)?;
    let a = array(&args, 0)?;
    let idx: Vec<usize> = (0..a.cols).rev().flat_map(|c| c * a.rows..(c + 1) * a.rows).collect();
    one(a.gather(a.rows, a.cols, &idx))
}

fn flipud(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("flipud", &args, 1, 1)?;
    let a = array(&args, 0)?;
    let idx: Vec<usize> = (0..a.cols).flat_map(|c| (0..a.rows).rev().map(move |r| c * a.rows + r)).collect();
    one(a.gather(a.rows, a.cols, &idx))
}

fn circshift(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("circshift", &args, 2, 3)?;
    let a = array(&args, 0)?;
    let k = number(array(&args, 1)?, pick("circshift の量", "the shift in circshift"))? as isize;
    let dim = dim_arg("circshift", a, args.get(2))?;
    let mut idx: Vec<usize> = (0..a.numel()).collect();
    for lane in lane_positions(a, dim) {
        let n = lane.len() as isize;
        for (i, &target) in lane.iter().enumerate() {
            idx[target] = lane[(i as isize - k).rem_euclid(n) as usize];
        }
    }
    one(a.gather(a.rows, a.cols, &idx))
}

fn arrays(args: &[Value]) -> Result<Vec<Array>> {
    args.iter().map(|v| v.array().cloned()).collect()
}

fn cat(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("cat", &args, 1, usize::MAX)?;
    let dim = count(array(&args, 0)?, pick("cat の次元", "the dimension in cat"))?;
    let items = arrays(&args[1..])?;
    match dim {
        1 => one(concat_v(items)?),
        2 => one(concat_h(items)?),
        _ => bail!("cat の次元は 1 か 2 にしてください（{dim}）。", "The dimension in cat must be 1 or 2 ({dim})."),
    }
}

fn horzcat(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    one(concat_h(arrays(&args)?)?)
}

fn vertcat(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    one(concat_v(arrays(&args)?)?)
}

fn size(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("size", &args, 1, 2)?;
    let (rows, cols) = args[0].size();
    let dims = [rows, cols];
    if let Some(d) = args.get(1) {
        let d = count(d.array()?, pick("size の次元", "the dimension in size"))?;
        if d == 0 {
            bail!("size の次元は 1 以上にしてください。", "The dimension in size must be 1 or more.");
        }
        return one(Array::scalar(dims.get(d - 1).copied().unwrap_or(1) as f64));
    }
    if nargout <= 1 {
        return one(Array::row(dims.iter().map(|&n| n as f64).collect()));
    }
    Ok((0..nargout).map(|k| Array::scalar(dims.get(k).copied().unwrap_or(1) as f64).into()).collect())
}

fn numel(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("numel", &args, 1, 1)?;
    let (r, c) = args[0].size();
    one(Array::scalar((r * c) as f64))
}

fn length(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("length", &args, 1, 1)?;
    let (r, c) = args[0].size();
    one(Array::scalar(if r * c == 0 { 0.0 } else { r.max(c) as f64 }))
}

fn ndims(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("ndims", &args, 1, 1)?;
    one(Array::scalar(2.0))
}

// find(X)、find(X, n)、[r, c] = find(X)、[r, c, v] = find(X)
fn find(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("find", &args, 1, 2)?;
    let a = array(&args, 0)?;
    let limit = match args.get(1) {
        Some(n) => count(n.array()?, pick("find の数", "the count in find"))?,
        None => usize::MAX,
    };
    let found: Vec<usize> = (0..a.numel()).filter(|&i| a.data[i] != 0.0 || a.im(i) != 0.0).take(limit).collect();
    let k = found.len();
    let row = a.rows == 1 && a.cols != 1;
    let shape = |values: Vec<f64>| if row { Array::row(values) } else { Array::num(k, 1, values) };
    if nargout <= 1 {
        return one(shape(found.iter().map(|&i| (i + 1) as f64).collect()));
    }
    let rows = shape(found.iter().map(|&i| (i % a.rows.max(1) + 1) as f64).collect());
    let cols = shape(found.iter().map(|&i| (i / a.rows.max(1) + 1) as f64).collect());
    let mut out = vec![rows.into(), cols.into()];
    if nargout >= 3 {
        out.push(if row { a.gather(1, k, &found) } else { a.gather(k, 1, &found) }.into());
    }
    Ok(out)
}

fn any_all(name: &str, args: &[Value], all: bool) -> Result<Vec<Value>> {
    arity(name, args, 1, 2)?;
    let a = array(args, 0)?;
    // any は NaN を無視する。all では NaN は 0 でないので真
    let test = |lane: &[C64]| {
        if all {
            lane.iter().all(|z| z.re != 0.0 || z.im != 0.0)
        } else {
            lane.iter().any(|z| (z.re != 0.0 && !z.re.is_nan()) || (z.im != 0.0 && !z.im.is_nan()))
        }
    };
    if a.is_empty() && args.len() == 1 {
        return one(Array::logical(all));
    }
    if a.is_vector() && args.len() == 1 {
        return one(Array::logical(test(&a.complex_values())));
    }
    let dim = dim_arg(name, a, args.get(1))?;
    let values: Vec<f64> = lanes_c(a, dim).iter().map(|lane| if test(lane) { 1.0 } else { 0.0 }).collect();
    one(super::from_lane_values(a, dim, values).with_class(Class::Logical))
}

fn any(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    any_all("any", &args, false)
}

fn all(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    any_all("all", &args, true)
}

fn cumulative(name: &str, args: &[Value], f: fn(C64, C64) -> C64) -> Result<Vec<Value>> {
    arity(name, args, 1, 2)?;
    let a = array(args, 0)?;
    let dim = dim_arg(name, a, args.get(1))?;
    let mut values = vec![C64::new(0.0, 0.0); a.numel()];
    for lane in lane_positions(a, dim) {
        let mut acc: Option<C64> = None;
        for p in lane {
            let next = acc.map_or(a.c(p), |s| f(s, a.c(p)));
            values[p] = next;
            acc = Some(next);
        }
    }
    one(Array::from_complex(a.rows, a.cols, values))
}

fn cumsum(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    cumulative("cumsum", &args, |a, x| a + x)
}

fn cumprod(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    cumulative("cumprod", &args, |a, x| a * x)
}

// 昇順では NaN を最後に、降順では最初に置く（MATLAB と同じ）。同じ値の順は保つ
fn sort_order(values: &[f64], descend: bool) -> Vec<usize> {
    let keys: Vec<(f64, f64)> = values.iter().map(|&x| (x, 0.0)).collect();
    sort_order_by(&keys, descend)
}

// 並べ替えの順。キーは (主, 副)。複素数は (絶対値, 偏角) で並べる（MATLAB と同じ）
fn sort_order_by(keys: &[(f64, f64)], descend: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&i, &j| {
        let ((x, x2), (y, y2)) = (keys[i], keys[j]);
        let ordering = match (x.is_nan(), y.is_nan()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => x.partial_cmp(&y).expect("NaN は除いてある").then(x2.partial_cmp(&y2).unwrap_or(std::cmp::Ordering::Equal)),
        };
        if descend { ordering.reverse() } else { ordering }
    });
    order
}

// sort(X)、sort(X, dim)、sort(X, 'descend')、[B, I] = sort(…)
fn sort(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("sort", &args, 1, 3)?;
    let a = array(&args, 0)?;
    let mut descend = false;
    let mut dim_value = None;
    for arg in &args[1..] {
        if is_text(arg) {
            descend = match text(arg, "")?.to_lowercase().as_str() {
                "ascend" => false,
                "descend" => true,
                other => bail!("sort の「{other}」は使えません（'ascend' か 'descend'）。", "Unknown option '{other}' for sort ('ascend' or 'descend')."),
            };
        } else {
            dim_value = Some(arg);
        }
    }
    let dim = dim_arg("sort", a, dim_value)?;
    let mut idx: Vec<usize> = (0..a.numel()).collect();
    let mut indices = vec![0.0; a.numel()];
    for lane in lane_positions(a, dim) {
        let keys: Vec<(f64, f64)> =
            lane.iter().map(|&p| if a.is_complex() { (a.c(p).norm(), a.c(p).arg()) } else { (a.data[p], 0.0) }).collect();
        for (k, &i) in sort_order_by(&keys, descend).iter().enumerate() {
            idx[lane[k]] = lane[i];
            indices[lane[k]] = (i + 1) as f64;
        }
    }
    let mut out = vec![a.gather(a.rows, a.cols, &idx).into()];
    if nargout >= 2 {
        out.push(Array::num(a.rows, a.cols, indices).into());
    }
    Ok(out)
}

// unique(X)。並べ替えた重複のない値。[C, ia, ic] = unique(X) で C = X(ia)、X = C(ic)
fn unique(_: &mut Interp, args: Vec<Value>, nargout: usize) -> Result<Vec<Value>> {
    arity("unique", &args, 1, 1)?;
    let a = array(&args, 0)?;
    let order = sort_order(&a.data, false);
    let mut values: Vec<f64> = Vec::new();
    let mut first: Vec<f64> = Vec::new();
    let mut ic = vec![0.0; a.numel()];
    for &i in &order {
        let x = a.data[i];
        // NaN はそれぞれ別の値とみなす（MATLAB と同じ）
        if values.last().is_none_or(|&last| last != x || x.is_nan()) {
            values.push(x);
            first.push((i + 1) as f64);
        } else if let Some(f) = first.last_mut() {
            *f = f.min((i + 1) as f64);
        }
        ic[i] = values.len() as f64;
    }
    let row = a.rows == 1 && a.cols != 1;
    let shape = |v: Vec<f64>, class: Class| {
        let n = v.len();
        if row { Array::new(class, 1, n, v) } else { Array::new(class, n, 1, v) }
    };
    let mut out = vec![shape(values, a.class).into()];
    if nargout >= 2 {
        out.push(shape(first, Class::Double).into());
    }
    if nargout >= 3 {
        out.push(shape(ic, Class::Double).into());
    }
    Ok(out)
}

fn convert(name: &str, args: &[Value], class: Class) -> Result<Vec<Value>> {
    arity(name, args, 1, 1)?;
    let a = array(args, 0)?;
    if class == Class::Logical && a.data.iter().any(|x| x.is_nan()) {
        bail!("NaN は論理値に変換できません。", "NaN cannot be converted to a logical value.");
    }
    let data = match class {
        Class::Logical => a.data.iter().map(|&x| if x != 0.0 { 1.0 } else { 0.0 }).collect(),
        Class::Char => a.data.iter().map(|&x| x.max(0.0).round()).collect(),
        Class::Double => a.data.clone(),
    };
    one(Array::new(class, a.rows, a.cols, data))
}

fn double(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("double", &args, 1, 1)?;
    one(array(&args, 0)?.clone().with_class(Class::Double))
}

fn logical(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    convert("logical", &args, Class::Logical)
}

fn char(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    convert("char", &args, Class::Char)
}

fn transpose(_: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("transpose", &args, 1, 1)?;
    one(array(&args, 0)?.transpose())
}
