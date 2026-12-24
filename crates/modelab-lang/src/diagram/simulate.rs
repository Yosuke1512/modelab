// ブロック線図のシミュレーション（sim）。From Workspace の信号を入れたときの応答を計算し、To Workspace の変数に入れる。
// 系は線形なので、From Workspace ごとの応答を足し合わせる。はじめは静止しているとし、入力端子（R(s) など）の信号は 0 とする。
// 中身の図の中にも From Workspace と To Workspace を置けるように、中身の図は、はじめに 1 つの図に開く（端子は引き出し点にする）。

use std::collections::HashMap;
use std::path::PathBuf;

use super::{BlockProblem, Diagram, Node, NumericError, Place, PortRef, SignalRef, Source, Wire, assemble, block_values_inner, derive, inner_message, load_child, source_of, start_visiting, variable_name};
use crate::control::Tf;
use crate::error::{Result, bail};
use crate::interp::Interp;
use crate::time;
use crate::value::{Array, Class, Value};

struct Flat {
    diagram: Diagram,
    // 開いた図での記号ごとの値
    values: HashMap<String, Tf>,
}

// diagram を、ID と記号に prefix を付けて flat に足す。inner は中身の図か
fn flatten(interp: &mut Interp, diagram: &Diagram, place: &Place, prefix: &str, visiting: &mut Vec<PathBuf>, flat: &mut Flat) -> std::result::Result<(), NumericError> {
    let inner = !prefix.is_empty();
    let mut symbols: Vec<String> = Vec::new();
    let mut problems = Vec::new();
    // 中身の図を開いたブロックの ID → そのブロックのポートに当たる端子
    let mut opened = HashMap::new();
    for node in &diagram.nodes {
        let id = format!("{prefix}{}", node.id());
        let mut node = node.clone();
        match &mut node {
            Node::Input { position, .. } | Node::Output { position, .. } if inner => {
                let position = *position;
                node = Node::Branch { id, position };
            }
            Node::Block { id: node_id, symbol, .. } => {
                if let Ok(Source::Subsystem(file)) = source_of(diagram, symbol) {
                    let child = match load_child(file, diagram.ts, place, visiting) {
                        Ok(child) => child,
                        Err(message) => {
                            problems.push(BlockProblem { symbol: symbol.clone(), message });
                            continue;
                        }
                    };
                    let child_prefix = format!("{id}\u{1}");
                    visiting.push(child.key.clone());
                    let result = flatten(interp, &child.diagram, &Place::of_file(&child.path), &child_prefix, visiting, flat);
                    visiting.pop();
                    if let Err(e) = result {
                        problems.push(BlockProblem { symbol: symbol.clone(), message: inner_message(file, e) });
                    }
                    opened.insert(node_id.clone(), (symbol.clone(), file.to_string(), child, child_prefix));
                    continue;
                }
                if !symbols.contains(symbol) {
                    symbols.push(symbol.clone());
                }
                *symbol = format!("{prefix}{symbol}");
                *node_id = id;
            }
            Node::Input { id: node_id, .. }
            | Node::Output { id: node_id, .. }
            | Node::Sum { id: node_id, .. }
            | Node::Branch { id: node_id, .. }
            | Node::FromWorkspace { id: node_id, .. }
            | Node::ToWorkspace { id: node_id, .. } => *node_id = id,
        }
        flat.diagram.nodes.push(node);
    }
    match block_values_inner(interp, diagram, &symbols, place, visiting) {
        Ok(values) => flat.values.extend(values.into_iter().map(|(symbol, g)| (format!("{prefix}{symbol}"), g))),
        Err(NumericError::Blocks(more)) => problems.extend(more),
        Err(e) => return Err(e),
    }
    for wire in &diagram.wires {
        let mut port = |p: &PortRef| match opened.get(&p.node_id) {
            None => Some(PortRef { node_id: format!("{prefix}{}", p.node_id), port: p.port.clone() }),
            Some((symbol, file, child, child_prefix)) => match child.terminal(file, &p.port) {
                Ok(id) => Some(PortRef { node_id: format!("{child_prefix}{id}"), port: if p.port.starts_with("in") { "in" } else { "out" }.into() }),
                Err(message) => {
                    let problem = BlockProblem { symbol: symbol.clone(), message };
                    if !problems.contains(&problem) {
                        problems.push(problem);
                    }
                    None
                }
            },
        };
        if let (Some(from), Some(to)) = (port(&wire.from), port(&wire.to)) {
            flat.diagram.wires.push(Wire { id: format!("{prefix}{}", wire.id), from, to, label: None, waypoints: None });
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(NumericError::Blocks(problems)) }
}

// From Workspace の信号（時刻と値）
struct Signal {
    t: Vec<f64>,
    u: Vec<f64>,
}

impl Signal {
    // 時刻 x での値。サンプルの間は直線でつなぎ、終わったあとは最後の値のまま
    fn at(&self, x: f64) -> f64 {
        let k = self.t.partition_point(|t| *t <= x);
        if k == 0 {
            return self.u[0];
        }
        if k == self.t.len() {
            return self.u[k - 1];
        }
        let (t0, t1) = (self.t[k - 1], self.t[k]);
        self.u[k - 1] + (self.u[k] - self.u[k - 1]) * (x - t0) / (t1 - t0)
    }
}

fn read_signal(interp: &mut Interp, variable: &str) -> Result<Signal> {
    let value = match interp.eval_in_base(variable, &[]) {
        Ok(v) => v,
        Err(e) => bail!("From Workspace「{variable}」: {}", "From Workspace '{variable}': {}", e.message),
    };
    let array = match &value {
        Value::Array(a) if a.cols == 2 && a.rows >= 2 && !a.is_complex() && a.class != Class::Char => a,
        other => bail!(
            "From Workspace「{variable}」は、1 列目が時刻、2 列目が値の行列にしてください（例: [t' u']）。今は {} {} です。",
            "From Workspace '{variable}' must be a matrix with times in column 1 and values in column 2 (e.g. [t' u']). It is {} {}.",
            other.size_text(),
            other.class_name()
        ),
    };
    let (t, u) = array.data.split_at(array.rows);
    if let Err(e) = time::check_times(t) {
        bail!("From Workspace「{variable}」: {}", "From Workspace '{variable}': {}", e.message);
    }
    if u.iter().any(|v| !v.is_finite()) {
        bail!("From Workspace「{variable}」の値に、NaN か Inf があります。", "From Workspace '{variable}' has NaN or Inf values.");
    }
    Ok(Signal { t: t.to_vec(), u: u.to_vec() })
}

// 応答を計算する時刻。すべての信号の時刻を合わせたもの（離散時間なら、いちばん長い信号の時刻）
fn time_grid(signals: &[Signal], ts: Option<f64>) -> Result<Vec<f64>> {
    let start = signals[0].t[0];
    let end = signals.iter().map(|s| *s.t.last().expect("2 行以上ある")).fold(f64::MIN, f64::max);
    let tolerance = 1e-9 * end.abs().max(1e-300);
    if signals.iter().any(|s| (s.t[0] - start).abs() > tolerance) {
        bail!("From Workspace の信号は、すべて同じ時刻から始めてください。", "All From Workspace signals must start at the same time.");
    }
    if let Some(ts) = ts {
        if signals.iter().any(|s| s.t.windows(2).any(|w| ((w[1] - w[0]) - ts).abs() > 1e-6 * ts)) {
            bail!("離散時間の図では、From Workspace の時刻をサンプル時間 {ts} おきにしてください。", "In a discrete-time diagram, the times of From Workspace must be spaced by the sample time {ts}.");
        }
        return Ok(signals.iter().max_by_key(|s| s.t.len()).expect("1 つ以上ある").t.clone());
    }
    let mut t: Vec<f64> = signals.iter().flat_map(|s| s.t.iter().copied()).collect();
    t.sort_by(f64::total_cmp);
    t.dedup_by(|b, a| *b - *a <= tolerance);
    Ok(t)
}

/// 図をシミュレーションして、To Workspace の変数（[時刻 値] の行列）を基本のワークスペースに入れる。入れた変数の名前を返す
pub fn simulate(interp: &mut Interp, diagram: &Diagram, place: &Place) -> Result<Vec<String>> {
    let mut flat = Flat { diagram: Diagram { nodes: Vec::new(), wires: Vec::new(), ..diagram.clone() }, values: HashMap::new() };
    if let Err(e) = flatten(interp, diagram, place, "", &mut start_visiting(place), &mut flat) {
        bail!("{}", "{}", e.message());
    }
    let mut sources = Vec::new();
    let mut sinks: Vec<(String, String)> = Vec::new();
    for node in &flat.diagram.nodes {
        match node {
            Node::FromWorkspace { id, variable, .. } => sources.push((id.clone(), variable.trim().to_string())),
            Node::ToWorkspace { id, variable, .. } => {
                let name = variable.trim();
                if variable_name(name).as_deref() != Some(name) || crate::lexer::is_keyword(name) {
                    bail!("To Workspace の「{name}」は、変数の名前に使えません。", "'{name}' in To Workspace cannot be a variable name.");
                }
                if sinks.iter().any(|(_, n)| n == name) {
                    bail!("変数「{name}」に書き出す To Workspace が 2 つあります。", "Two To Workspace blocks write to the variable '{name}'.");
                }
                sinks.push((id.clone(), name.to_string()));
            }
            _ => {}
        }
    }
    if sources.is_empty() || sinks.is_empty() {
        bail!("シミュレーションには、From Workspace と To Workspace のブロックが 1 つ以上ずつ要ります。", "A simulation needs at least one From Workspace block and one To Workspace block.");
    }
    let signals = sources.iter().map(|(_, variable)| read_signal(interp, variable)).collect::<Result<Vec<_>>>()?;
    let t = time_grid(&signals, diagram.ts)?;
    let inputs: Vec<Vec<f64>> = signals.iter().map(|s| t.iter().map(|x| s.at(*x)).collect()).collect();
    let mut results = Vec::new();
    for (sink, name) in &sinks {
        let mut y = vec![0.0; t.len()];
        for ((source, _), u) in sources.iter().zip(&inputs) {
            interp.check_interrupt()?;
            let derivation = derive(&flat.diagram, source, &SignalRef::Output { node_id: sink.clone() });
            let Some(derived) = derivation.result else {
                bail!("To Workspace「{name}」: {}。", "To Workspace '{name}': {}.", derivation.error.unwrap_or_default());
            };
            if derived.numerator.is_zero() {
                continue;
            }
            let g = match assemble(&derived, &flat.values, diagram.ts) {
                Ok(g) => g,
                Err(e) => bail!("To Workspace「{name}」: {}", "To Workspace '{name}': {}", e.message()),
            };
            let response = if g.is_discrete() { time::discrete_input_checked(&g, u, &|| interp.check_interrupt()) } else { time::simulate_checked(&g, &t, u, &|| interp.check_interrupt()) };
            match response {
                Ok(response) => y.iter_mut().zip(response).for_each(|(sum, v)| *sum += v),
                Err(e) if e.interrupted => return Err(e),
                Err(e) => bail!("To Workspace「{name}」: {}", "To Workspace '{name}': {}", e.message),
            }
        }
        results.push((name.clone(), y));
    }
    // すべて計算できてから書き出す（途中のエラーで、一部だけ新しくならないように）
    for (name, y) in &results {
        interp.set_base_variable(name, Array::num(t.len(), 2, t.iter().chain(y).copied().collect()).into());
    }
    Ok(results.into_iter().map(|(name, _)| name).collect())
}
