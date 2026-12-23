// ブロック線図（仕様書 11 章）。図のファイルを読み、メイソンの公式で伝達関数を記号の形で導き（derive）、
// ブロックの式を基本のワークスペースで評価して数値の形にする（numeric）。

mod derive;
mod model;
mod poly;

use std::collections::HashMap;

pub use derive::{Derivation, Derived, DerivedPath, DerivedTerm, Elements, Issue, NonTouching, SignalRef, derive};
pub use model::{Diagram, Node, Point, PortRef, Side, Sign, SumInput, Wire, label_key, parse, variable_name};
pub use poly::{Poly, Term, fraction_text};

use serde::Serialize;

use crate::control::Tf;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::polynomial;
use crate::value::Value;

/// 図の中の、記号ごとのブロックの値の求め方
enum Source<'a> {
    Expr(&'a str),
    Variable(String),
}

fn source_of<'a>(diagram: &'a Diagram, symbol: &str) -> std::result::Result<Source<'a>, String> {
    let blocks: Vec<(&Option<String>, &Option<String>)> = diagram
        .nodes
        .iter()
        .filter_map(|n| match n {
            Node::Block { symbol: s, expr, reference, .. } if s == symbol => Some((expr, reference)),
            _ => None,
        })
        .collect();
    let mut exprs: Vec<&str> = blocks.iter().filter_map(|(e, _)| e.as_deref().map(str::trim).filter(|e| !e.is_empty())).collect();
    exprs.dedup();
    if exprs.len() > 1 {
        return Err("同じ記号のブロックに、違う式があります".into());
    }
    if let Some(expr) = exprs.first() {
        return Ok(Source::Expr(expr));
    }
    if blocks.iter().any(|(_, r)| r.is_some()) {
        return Err("中身を別の図で設計したブロック（サブシステム）は、まだ使えません".into());
    }
    match variable_name(symbol) {
        Some(name) => Ok(Source::Variable(name)),
        None => Err("記号から変数の名前を作れません。式を入れてください".into()),
    }
}

/// ブロックの値を伝達関数にする（スカラーは定数のゲイン）。図の連続・離散と合わなければエラー
fn as_tf(value: Value, ts: Option<f64>) -> std::result::Result<Tf, String> {
    match value {
        Value::Tf(g) => {
            if g.ts != ts {
                return Err(match ts {
                    None => "連続時間の図に、離散時間の伝達関数は使えません".into(),
                    Some(_) if g.ts.is_none() => "離散時間の図に、連続時間の伝達関数は使えません".into(),
                    Some(t) => format!("サンプル時間が図（{t}）と違います"),
                });
            }
            Ok((*g).clone())
        }
        Value::Array(a) if a.is_scalar() && !a.is_complex() && a.data[0].is_finite() => Ok(Tf::gain(a.data[0], ts)),
        other => Err(format!("値は伝達関数かスカラーにしてください（{} {}）", other.size_text(), other.class_name())),
    }
}

/// 値の求められないブロック（画面では、その記号のブロックを強調する）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockProblem {
    pub symbol: String,
    pub message: String,
}

/// 数値の形を求められなかった理由
#[derive(Debug, Clone, PartialEq)]
pub enum NumericError {
    Blocks(Vec<BlockProblem>),
    Failed(String),
}

impl NumericError {
    pub fn message(&self) -> String {
        match self {
            NumericError::Blocks(problems) => problems.iter().map(|p| format!("ブロック「{}」: {}。", p.symbol, p.message)).collect::<Vec<_>>().join("\n"),
            NumericError::Failed(message) => message.clone(),
        }
    }
}

/// 記号ごとのブロックの値。求められないブロックがあれば、そのすべて
pub fn block_values(interp: &mut Interp, diagram: &Diagram, symbols: &[String]) -> std::result::Result<HashMap<String, Tf>, NumericError> {
    let ts = diagram.ts;
    let variable = if ts.is_some() { "z" } else { "s" };
    let laplace = Value::from(Tf::new(vec![1.0, 0.0], vec![1.0], ts).map_err(|e| NumericError::Failed(e.message.clone()))?);
    let mut values = HashMap::new();
    let mut problems = Vec::new();
    for symbol in symbols {
        let value = match source_of(diagram, symbol) {
            Err(reason) => Err(reason),
            Ok(Source::Expr(expr)) => interp.eval_in_base(expr, &[(variable, laplace.clone())]).map_err(|e| e.message.trim_end_matches('。').to_string()),
            Ok(Source::Variable(name)) => match interp.variable(&name) {
                Some(v) => Ok(v.clone()),
                None => Err(format!("{name} が定義されていません")),
            },
        };
        match value.and_then(|v| as_tf(v, ts)) {
            Ok(g) => {
                values.insert(symbol.clone(), g);
            }
            Err(message) => problems.push(BlockProblem { symbol: symbol.clone(), message }),
        }
    }
    if !problems.is_empty() {
        return Err(NumericError::Blocks(problems));
    }
    Ok(values)
}

// 記号の多項式に、ブロックの値 Nᵢ/Dᵢ を代入して、L = Π Dᵢ^(最大の指数) を掛けた多項式にする。
// 分子と分母に同じ L を掛けるので比は変わらず、伝達関数の割り算でできる余分な因子（重根で打ち消しにくい）を作らない
fn expand(p: &Poly, values: &HashMap<String, Tf>, highest: &[(String, u32)]) -> Vec<f64> {
    let mut sum = vec![0.0];
    for term in &p.0 {
        let mut t = vec![term.coef as f64];
        for (symbol, top) in highest {
            let e = term.factors.iter().find(|(s, _)| s == symbol).map_or(0, |(_, e)| *e);
            let g = &values[symbol];
            for _ in 0..e {
                t = polynomial::multiply(&t, &g.num);
            }
            for _ in e..*top {
                t = polynomial::multiply(&t, &g.den);
            }
        }
        sum = polynomial::add(&sum, &t, 1.0);
    }
    sum
}

/// 数値の形: 各ブロックの値を、記号の形（分子 / 分母）に代入して組み立て、minreal で約分する
pub fn numeric(interp: &mut Interp, diagram: &Diagram, derived: &Derived) -> Result<Tf> {
    match numeric_checked(interp, diagram, derived) {
        Ok(g) => Ok(g),
        Err(e) => bail!("{}", e.message()),
    }
}

/// numeric と同じ。求められなかった理由を、ブロックごとに返す
pub fn numeric_checked(interp: &mut Interp, diagram: &Diagram, derived: &Derived) -> std::result::Result<Tf, NumericError> {
    // 記号ごとの、分子と分母に出てくる最大の指数
    let mut highest: Vec<(String, u32)> = Vec::new();
    for (s, e) in derived.numerator.0.iter().chain(&derived.denominator.0).flat_map(|t| &t.factors) {
        match highest.iter_mut().find(|(name, _)| name == s) {
            Some((_, top)) => *top = (*top).max(*e),
            None => highest.push((s.clone(), *e)),
        }
    }
    let symbols: Vec<String> = highest.iter().map(|(s, _)| s.clone()).collect();
    let values = block_values(interp, diagram, &symbols)?;
    let num = expand(&derived.numerator, &values, &highest);
    let den = expand(&derived.denominator, &values, &highest);
    if polynomial::is_zero(&den) {
        return Err(NumericError::Failed("ブロックの値を代入すると分母（Δ）が 0 になるので、伝達関数が定まりません。".into()));
    }
    let failed = |e: crate::error::Error| NumericError::Failed(e.message.clone());
    Tf::new(num, den, diagram.ts).map_err(failed)?.minreal(None).map_err(failed)
}

/// 端子を名前で探す（ID、ラベルそのもの、"(s)" などを除いたラベル）。出力は信号線のラベルでもよい
pub fn find_input(diagram: &Diagram, name: &str) -> Result<String> {
    let inputs: Vec<(&str, &str)> = diagram
        .nodes
        .iter()
        .filter_map(|n| match n {
            Node::Input { id, label, .. } => Some((id.as_str(), label.as_str())),
            _ => None,
        })
        .collect();
    match inputs.iter().find(|(id, label)| *label == name || label_key(label) == label_key(name) || *id == name) {
        Some((id, _)) => Ok(id.to_string()),
        None => {
            let names: Vec<String> = inputs.iter().map(|(_, l)| label_key(l)).collect();
            bail!("図に入力端子「{name}」がありません（{}）。", if names.is_empty() { "入力端子がありません".into() } else { names.join("、") })
        }
    }
}

pub fn find_output(diagram: &Diagram, name: &str) -> Result<SignalRef> {
    let matches = |label: &str| label == name || label_key(label) == label_key(name);
    for n in &diagram.nodes {
        if let Node::Output { id, label, .. } = n
            && (matches(label) || id == name)
        {
            return Ok(SignalRef::Output { node_id: id.clone() });
        }
    }
    if let Some(w) = diagram.wires.iter().find(|w| w.label.as_deref().is_some_and(matches)) {
        return Ok(SignalRef::Wire { wire_id: w.id.clone() });
    }
    let mut names: Vec<String> = diagram
        .nodes
        .iter()
        .filter_map(|n| match n {
            Node::Output { label, .. } => Some(label_key(label)),
            _ => None,
        })
        .collect();
    names.extend(diagram.wires.iter().filter_map(|w| w.label.as_deref().map(label_key)));
    bail!("図に出力端子かラベル付きの信号線「{name}」がありません（{}）。", if names.is_empty() { "出力がありません".into() } else { names.join("、") })
}

/// 応答パネルで値を変えられる変数（ブロックの式に出てくる名前と、式のないブロックの記号の変数）。value がなければまだ決まっていない
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagramVariable {
    pub name: String,
    pub value: Option<f64>,
}

/// 図の変数のうち、実数のスカラーか、まだ決まっていないもの（式に出てくる順）。式のないブロックの変数は、スカラーのときだけ
pub fn variables(interp: &mut Interp, diagram: &Diagram) -> Vec<DiagramVariable> {
    let laplace = if diagram.ts.is_some() { "z" } else { "s" };
    let scalar = |interp: &Interp, name: &str| match interp.variable(name) {
        Some(Value::Array(a)) if a.is_scalar() && !a.is_complex() => Some(Some(a.data[0])),
        Some(_) => None,
        None => Some(None),
    };
    let mut out: Vec<DiagramVariable> = Vec::new();
    for node in &diagram.nodes {
        let Node::Block { symbol, expr, .. } = node else { continue };
        let names = match expr.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
            Some(expr) => interp.expression_names(expr).into_iter().filter(|n| n != laplace).collect(),
            None => variable_name(symbol).filter(|name| matches!(scalar(interp, name), Some(Some(_)))).into_iter().collect::<Vec<_>>(),
        };
        for name in names {
            if out.iter().any(|v| v.name == name) {
                continue;
            }
            if let Some(value) = scalar(interp, &name) {
                out.push(DiagramVariable { name, value });
            }
        }
    }
    out
}
