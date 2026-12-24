// ブロック線図（仕様書 11 章）。図のファイルを読み、メイソンの公式で伝達関数を記号の形で導き（derive）、
// ブロックの式を基本のワークスペースで評価して数値の形にする（numeric）。
// 中身を別の図で設計したブロック（サブシステム。ref に同じフォルダの図のファイル名を持つ）は、その図の入力から出力への
// 伝達関数を、そのつど同じワークスペースで評価して値にする（ブロックの式は使わない）。中身の図の端子がいくつもあれば、
// 入力と出力の組ごとの伝達関数（G_{2,1} など）を求める。

mod derive;
mod model;
mod poly;
mod simulate;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub use derive::{Derivation, Derived, DerivedPath, DerivedTerm, Elements, Issue, NonTouching, SignalRef, derive};
pub use model::{BlockPorts, Diagram, Node, Point, PortRef, Side, Sign, SumInput, Terminal, Wire, label_key, parse, variable_name};
pub use poly::{Poly, Term, fraction_text};
pub use simulate::simulate;

use serde::Serialize;

use crate::control::Tf;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::polynomial;
use crate::value::Value;
use crate::lang::pick;
use crate::tr;

/// 図のファイルの場所（中身の図（ref）を探すフォルダと、循環を見つけるための自分のファイル。まだ保存していない図は file なし）
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub dir: PathBuf,
    pub file: Option<PathBuf>,
}

impl Place {
    pub fn of_file(path: &Path) -> Self {
        Self { dir: path.parent().map(Path::to_path_buf).unwrap_or_default(), file: Some(path.to_path_buf()) }
    }

    pub fn in_dir(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf(), file: None }
    }
}

// 循環を見つけるための、図のファイルの正規化したパス
fn key_of(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// 図の中の、記号ごとのブロックの値の求め方
enum Source<'a> {
    Expr(&'a str),
    Variable(String),
    // 中身の図のファイル名
    Subsystem(&'a str),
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
    // 中身の図があれば、式より優先する（loop-canvas の図は、中身の図の伝達関数を書き出した式も持っている）
    let mut refs: Vec<&str> = blocks.iter().filter_map(|(_, r)| r.as_deref().map(str::trim).filter(|r| !r.is_empty())).collect();
    refs.dedup();
    if refs.len() > 1 {
        return Err(pick("同じ記号のブロックに、違う中身の図があります", "Blocks with the same symbol have different inner diagrams").into());
    }
    if let Some(file) = refs.first() {
        return Ok(Source::Subsystem(file));
    }
    let mut exprs: Vec<&str> = blocks.iter().filter_map(|(e, _)| e.as_deref().map(str::trim).filter(|e| !e.is_empty())).collect();
    exprs.dedup();
    if exprs.len() > 1 {
        return Err(pick("同じ記号のブロックに、違う式があります", "Blocks with the same symbol have different expressions").into());
    }
    if let Some(expr) = exprs.first() {
        return Ok(Source::Expr(expr));
    }
    match variable_name(symbol) {
        Some(name) => Ok(Source::Variable(name)),
        None => Err(pick("記号から変数の名前を作れません。式を入れてください", "Cannot make a variable name from the symbol. Enter an expression").into()),
    }
}

/// ブロックの値を伝達関数にする（スカラーは定数のゲイン）。図の連続・離散と合わなければエラー
fn as_tf(value: Value, ts: Option<f64>) -> std::result::Result<Tf, String> {
    match value {
        Value::Tf(g) => {
            if g.ts != ts {
                return Err(match ts {
                    None => pick("連続時間の図に、離散時間の伝達関数は使えません", "A discrete-time transfer function cannot be used in a continuous-time diagram").into(),
                    Some(_) if g.ts.is_none() => pick("離散時間の図に、連続時間の伝達関数は使えません", "A continuous-time transfer function cannot be used in a discrete-time diagram").into(),
                    Some(t) => tr!("サンプル時間が図（{t}）と違います", "The sample time differs from the diagram ({t})"),
                });
            }
            Ok((*g).clone())
        }
        Value::Array(a) if a.is_scalar() && !a.is_complex() && a.data[0].is_finite() => Ok(Tf::gain(a.data[0], ts)),
        other => Err(tr!("値は伝達関数かスカラーにしてください（{} {}）", "The value must be a transfer function or a scalar ({} {})", other.size_text(), other.class_name())),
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
            NumericError::Blocks(problems) => problems.iter().map(|p| tr!("ブロック「{}」: {}。", "Block '{}': {}.", p.symbol, p.message)).collect::<Vec<_>>().join("\n"),
            NumericError::Failed(message) => message.clone(),
        }
    }
}

// 読んだ中身の図
struct Child {
    diagram: Diagram,
    path: PathBuf,
    // 循環を見つけるための鍵
    key: PathBuf,
}

fn load_child(file: &str, ts: Option<f64>, place: &Place, visiting: &[PathBuf]) -> std::result::Result<Child, String> {
    let path = place.dir.join(file);
    let key = key_of(&path);
    if visiting.contains(&key) {
        return Err(tr!("中身の図 {file} が、それを含む図を中身に持っています（循環）", "The inner diagram {file} contains a diagram that contains it (a cycle)"));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| tr!("中身の図 {file} を読めません（{e}）", "Cannot read the inner diagram {file} ({e})"))?;
    let diagram = parse(&text).map_err(|e| tr!("中身の図 {file}: {}", "Inner diagram {file}: {}", e.message.trim_end_matches(['。', '.'])))?;
    if diagram.ts != ts {
        return Err(tr!("中身の図 {file} の連続時間・離散時間（サンプル時間）が、この図と違います", "The inner diagram {file} differs from this diagram in continuous or discrete time (sample time)"));
    }
    Ok(Child { diagram, path, key })
}

impl Child {
    fn terminals(&self, input: bool) -> Vec<&str> {
        let wanted = |n: &&Node| if input { matches!(n, Node::Input { .. }) } else { matches!(n, Node::Output { .. }) };
        self.diagram.nodes.iter().filter(wanted).map(Node::id).collect()
    }

    // ブロックのポート（in・in_<ID>・out・out_<ID>）に当たる、中身の図の端子の ID
    fn terminal(&self, file: &str, port: &str) -> std::result::Result<String, String> {
        let input = port.starts_with("in");
        let terminals = self.terminals(input);
        match port.split_once('_') {
            Some((_, id)) if terminals.contains(&id) => Ok(id.to_string()),
            None if terminals.len() == 1 => Ok(terminals[0].to_string()),
            _ => Err(tr!(
                "中身の図 {file} の端子と、ブロックのポートが合いません（この図を開いて保存し直すと合います）",
                "The terminals of the inner diagram {file} do not match the ports of the block (open and save this diagram to update them)"
            )),
        }
    }
}

// 中身の図での問題を、それを含むブロックの問題の文にする
fn inner_message(file: &str, error: NumericError) -> String {
    match error {
        NumericError::Blocks(problems) => {
            problems.iter().map(|p| tr!("中身の図 {file} のブロック「{}」: {}", "Inner diagram {file}, block '{}': {}", p.symbol, p.message)).collect::<Vec<_>>().join(pick("、", "; "))
        }
        NumericError::Failed(message) => tr!("中身の図 {file}: {}", "Inner diagram {file}: {}", message.trim_end_matches(['。', '.'])),
    }
}

// 中身の図の、入力端子から出力端子への伝達関数（数値の形）。ports はブロックの入力と出力のポート。visiting はたどってきた図（循環を見つける）
fn subsystem(interp: &mut Interp, file: &str, ports: (&str, &str), ts: Option<f64>, place: &Place, visiting: &mut Vec<PathBuf>) -> std::result::Result<Tf, String> {
    let child = load_child(file, ts, place, visiting)?;
    let (input, output) = (child.terminal(file, ports.0)?, child.terminal(file, ports.1)?);
    let derivation = derive(&child.diagram, &input, &SignalRef::Output { node_id: output });
    let Some(derived) = derivation.result else {
        return Err(tr!("中身の図 {file}: {}", "Inner diagram {file}: {}", derivation.error.unwrap_or_default()));
    };
    visiting.push(child.key);
    let result = numeric_inner(interp, &child.diagram, &derived, &Place::of_file(&child.path), visiting);
    visiting.pop();
    result.map_err(|e| inner_message(file, e))
}

/// 記号ごとのブロックの値。求められないブロックがあれば、そのすべて
pub fn block_values(interp: &mut Interp, diagram: &Diagram, symbols: &[String], place: &Place) -> std::result::Result<HashMap<String, Tf>, NumericError> {
    block_values_inner(interp, diagram, symbols, place, &mut start_visiting(place))
}

fn start_visiting(place: &Place) -> Vec<PathBuf> {
    place.file.as_deref().map(key_of).into_iter().collect()
}

fn block_values_inner(
    interp: &mut Interp,
    diagram: &Diagram,
    symbols: &[String],
    place: &Place,
    visiting: &mut Vec<PathBuf>,
) -> std::result::Result<HashMap<String, Tf>, NumericError> {
    let ts = diagram.ts;
    let variable = if ts.is_some() { "z" } else { "s" };
    let laplace = Value::from(Tf::new(vec![1.0, 0.0], vec![1.0], ts).map_err(|e| NumericError::Failed(e.message.clone()))?);
    let mut values = HashMap::new();
    let mut problems: Vec<BlockProblem> = Vec::new();
    let entries = derive::entries(diagram);
    for symbol in symbols {
        // 多入力多出力のブロックの G_{2,1} なら、ブロック G の中身の図の、その入力から出力まで
        let entry = entries.iter().find(|e| e.symbol == *symbol);
        let block = entry.map_or(symbol, |e| &e.block);
        let ports = entry.map_or(("in".to_string(), "out".to_string()), |e| (format!("in_{}", e.input), format!("out_{}", e.output)));
        let value = match source_of(diagram, block) {
            Err(reason) => Err(reason),
            Ok(Source::Expr(expr)) => interp.eval_in_base(expr, &[(variable, laplace.clone())]).map_err(|e| e.message.trim_end_matches('。').to_string()),
            Ok(Source::Variable(name)) => match interp.variable(&name) {
                Some(v) => Ok(v.clone()),
                None => Err(tr!("{name} が定義されていません", "{name} is undefined")),
            },
            Ok(Source::Subsystem(file)) => subsystem(interp, file, (&ports.0, &ports.1), ts, place, visiting).map(Value::from),
        };
        match value.and_then(|v| as_tf(v, ts)) {
            Ok(g) => {
                values.insert(symbol.clone(), g);
            }
            Err(message) => {
                let problem = BlockProblem { symbol: block.clone(), message };
                if !problems.contains(&problem) {
                    problems.push(problem);
                }
            }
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
pub fn numeric(interp: &mut Interp, diagram: &Diagram, derived: &Derived, place: &Place) -> Result<Tf> {
    match numeric_checked(interp, diagram, derived, place) {
        Ok(g) => Ok(g),
        Err(e) => bail!("{}", "{}", e.message()),
    }
}

/// numeric と同じ。求められなかった理由を、ブロックごとに返す
pub fn numeric_checked(interp: &mut Interp, diagram: &Diagram, derived: &Derived, place: &Place) -> std::result::Result<Tf, NumericError> {
    numeric_inner(interp, diagram, derived, place, &mut start_visiting(place))
}

fn numeric_inner(interp: &mut Interp, diagram: &Diagram, derived: &Derived, place: &Place, visiting: &mut Vec<PathBuf>) -> std::result::Result<Tf, NumericError> {
    let values = block_values_inner(interp, diagram, &symbols_of(derived), place, visiting)?;
    assemble(derived, &values, diagram.ts)
}

// 記号ごとの、分子と分母に出てくる最大の指数
fn highest_exponents(derived: &Derived) -> Vec<(String, u32)> {
    let mut highest: Vec<(String, u32)> = Vec::new();
    for (s, e) in derived.numerator.0.iter().chain(&derived.denominator.0).flat_map(|t| &t.factors) {
        match highest.iter_mut().find(|(name, _)| name == s) {
            Some((_, top)) => *top = (*top).max(*e),
            None => highest.push((s.clone(), *e)),
        }
    }
    highest
}

fn symbols_of(derived: &Derived) -> Vec<String> {
    highest_exponents(derived).into_iter().map(|(s, _)| s).collect()
}

// 記号の形にブロックの値を代入して、約分した伝達関数にする
fn assemble(derived: &Derived, values: &HashMap<String, Tf>, ts: Option<f64>) -> std::result::Result<Tf, NumericError> {
    let highest = highest_exponents(derived);
    let num = expand(&derived.numerator, values, &highest);
    let den = expand(&derived.denominator, values, &highest);
    if polynomial::is_zero(&den) {
        return Err(NumericError::Failed(pick("ブロックの値を代入すると分母（Δ）が 0 になるので、伝達関数が定まりません。", "With the block values substituted, the denominator (Δ) is 0, so the transfer function is undefined.").into()));
    }
    let failed = |e: crate::error::Error| NumericError::Failed(e.message.clone());
    Tf::new(num, den, ts).map_err(failed)?.minreal(None).map_err(failed)
}

// 端子の ID と名前。From Workspace と To Workspace はラベル（なければ変数の名前）
fn terminals(diagram: &Diagram, input: bool) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    for n in &diagram.nodes {
        match n {
            Node::Input { id, label, .. } if input => out.push((id.as_str(), label.as_str())),
            Node::Output { id, label, .. } if !input => out.push((id.as_str(), label.as_str())),
            Node::FromWorkspace { id, variable, label, .. } if input => out.push((id.as_str(), label.as_ref().unwrap_or(variable).as_str())),
            Node::ToWorkspace { id, variable, label, .. } if !input => out.push((id.as_str(), label.as_ref().unwrap_or(variable).as_str())),
            _ => {}
        }
    }
    out
}

fn same_name(label: &str, name: &str) -> bool {
    label == name || label_key(label) == label_key(name)
}

// ラベルのある From Workspace・To Workspace は、変数の名前でも探せる
fn find_variable<'a>(diagram: &'a Diagram, name: &str, input: bool) -> Option<&'a str> {
    diagram.nodes.iter().find_map(|n| match n {
        Node::FromWorkspace { id, variable, .. } if input && variable == name => Some(id.as_str()),
        Node::ToWorkspace { id, variable, .. } if !input && variable == name => Some(id.as_str()),
        _ => None,
    })
}

/// 端子を名前で探す（ID、ラベルそのもの、"(s)" などを除いたラベル、ワークスペースの変数の名前）。出力は信号線のラベルでもよい
pub fn find_input(diagram: &Diagram, name: &str) -> Result<String> {
    let inputs = terminals(diagram, true);
    if let Some((id, _)) = inputs.iter().find(|(id, label)| same_name(label, name) || *id == name) {
        return Ok(id.to_string());
    }
    if let Some(id) = find_variable(diagram, name, true) {
        return Ok(id.to_string());
    }
    let names: Vec<String> = inputs.iter().map(|(_, l)| label_key(l)).collect();
    bail!("図に入力端子「{name}」がありません（{}）。", "The diagram has no input terminal '{name}' ({}).", if names.is_empty() { pick("入力端子がありません", "there are no input terminals").into() } else { names.join(pick("、", ", ")) })
}

pub fn find_output(diagram: &Diagram, name: &str) -> Result<SignalRef> {
    let outputs = terminals(diagram, false);
    if let Some((id, _)) = outputs.iter().find(|(id, label)| same_name(label, name) || *id == name) {
        return Ok(SignalRef::Output { node_id: id.to_string() });
    }
    if let Some(w) = diagram.wires.iter().find(|w| w.label.as_deref().is_some_and(|l| same_name(l, name))) {
        return Ok(SignalRef::Wire { wire_id: w.id.clone() });
    }
    if let Some(id) = find_variable(diagram, name, false) {
        return Ok(SignalRef::Output { node_id: id.to_string() });
    }
    let mut names: Vec<String> = outputs.iter().map(|(_, l)| label_key(l)).collect();
    names.extend(diagram.wires.iter().filter_map(|w| w.label.as_deref().map(label_key)));
    bail!("図に出力端子かラベル付きの信号線「{name}」がありません（{}）。", "The diagram has no output terminal or labeled signal '{name}' ({}).", if names.is_empty() { pick("出力がありません", "there are no outputs").into() } else { names.join(pick("、", ", ")) })
}

/// 応答パネルで値を変えられる変数（ブロックの式に出てくる名前と、式のないブロックの記号の変数）。value がなければまだ決まっていない
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagramVariable {
    pub name: String,
    pub value: Option<f64>,
}

/// 図の変数のうち、実数のスカラーか、まだ決まっていないもの（式に出てくる順）。式のないブロックの変数は、スカラーのときだけ。
/// 中身の図の変数も、その図のブロックの位置に並べる（読めない中身の図は飛ばす）
pub fn variables(interp: &mut Interp, diagram: &Diagram, place: &Place) -> Vec<DiagramVariable> {
    let mut out = Vec::new();
    collect_variables(interp, diagram, place, &mut start_visiting(place), &mut out);
    out
}

fn collect_variables(interp: &mut Interp, diagram: &Diagram, place: &Place, visiting: &mut Vec<PathBuf>, out: &mut Vec<DiagramVariable>) {
    let laplace = if diagram.ts.is_some() { "z" } else { "s" };
    let scalar = |interp: &Interp, name: &str| match interp.variable(name) {
        Some(Value::Array(a)) if a.is_scalar() && !a.is_complex() => Some(Some(a.data[0])),
        Some(_) => None,
        None => Some(None),
    };
    for node in &diagram.nodes {
        let Node::Block { symbol, expr, reference, .. } = node else { continue };
        if let Some(file) = reference.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            let path = place.dir.join(file);
            let key = key_of(&path);
            if visiting.contains(&key) {
                continue;
            }
            if let Some(child) = std::fs::read_to_string(&path).ok().and_then(|text| parse(&text).ok()) {
                visiting.push(key);
                collect_variables(interp, &child, &Place::of_file(&path), visiting, out);
                visiting.pop();
            }
            continue;
        }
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
}
