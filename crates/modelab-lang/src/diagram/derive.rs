// ブロック線図 → 信号流れ線図 → メイソンの公式で、入力から出力への伝達関数を記号の形で求める（loop-canvas から移したもの）。
//
// 信号は「その信号を出しているノード」（入力端子・From Workspace・ブロック・加え合わせ点）の ID で表す。引き出し点は信号をそのまま通すだけなので、
// さかのぼって元の信号を探す。
// 多入力多出力のブロック（中身の図の端子が 1 つずつではないもの）は、出力のポートごとに信号を分け、入力 i から出力 j への枝に
// G_{j,i} という記号を付ける（伝達関数の行列の j 行 i 列）。
// メイソンの公式: T = Σ Pₖ Δₖ / Δ。Δ = 1 − ΣLᵢ + ΣLᵢLⱼ − …（互いに接しないループの組についての和）、Δₖ は前向き経路 Pₖ に接しない
// ループだけで計算した Δ。

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::model::{Diagram, Node, PortRef, Sign};
use super::poly::Poly;
use crate::lang::pick;
use crate::tr;

/// 図の上で強調表示する要素
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Elements {
    pub nodes: Vec<String>,
    pub wires: Vec<String>,
}

fn merge(list: &[&Elements]) -> Elements {
    let mut out = Elements::default();
    for e in list {
        for n in &e.nodes {
            if !out.nodes.contains(n) {
                out.nodes.push(n.clone());
            }
        }
        for w in &e.wires {
            if !out.wires.contains(w) {
                out.wires.push(w.clone());
            }
        }
    }
    out
}

/// 図の問題。subject と label（数式として表示する記号やラベル）のあとに message が続く（例:「ブロック」「G_1」「の入力が未接続です」）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub message: String,
    pub elements: Elements,
}

#[derive(Debug, Clone)]
struct Edge {
    from: String,
    to: String,
    gain: Poly,
    elements: Elements,
}

// 入力ポートに届く信号と、そこまでにたどった線・引き出し点
struct Trace {
    signal: Option<String>,
    elements: Elements,
    cycle: bool,
}

/// 多入力多出力のブロックの、1 つの入力から 1 つの出力への伝達関数
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    // 導出に使う記号（G_{2,1}）と、ブロックの記号（G）
    pub symbol: String,
    pub block: String,
    // 中身の図の端子の ID
    pub input: String,
    pub output: String,
}

// 記号に、行と列の添字を付ける（G → G_{2,1}、G_1 → G_{1;2,1}）
fn entry_symbol(block: &str, row: usize, col: usize) -> String {
    let index = format!("{row},{col}");
    match block.split_once('_') {
        None => format!("{block}_{{{index}}}"),
        Some((base, sub)) => {
            let inner = sub.strip_prefix('{').and_then(|s| s.strip_suffix('}')).unwrap_or(sub);
            if inner.contains(['{', '}', '_', '(', '^']) { format!("{{{block}}}_{{{index}}}") } else { format!("{base}_{{{inner};{index}}}") }
        }
    }
}

/// 図の多入力多出力のブロックの、すべての入力と出力の組
pub fn entries(diagram: &Diagram) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for node in &diagram.nodes {
        let Node::Block { symbol: block, ports: Some(ports), .. } = node else { continue };
        for (j, output) in ports.outputs.iter().enumerate() {
            for (i, input) in ports.inputs.iter().enumerate() {
                if out.iter().any(|e| e.block == *block && e.input == input.id && e.output == output.id) {
                    continue;
                }
                let mut symbol = entry_symbol(block, j + 1, i + 1);
                // ほかのブロックの記号と重なったら、別の記号にする
                while out.iter().any(|e| e.symbol == symbol) || diagram.nodes.iter().any(|n| matches!(n, Node::Block { symbol: s, .. } if *s == symbol)) {
                    symbol.push('\'');
                }
                out.push(Entry { symbol, block: block.clone(), input: input.id.clone(), output: output.id.clone() });
            }
        }
    }
    out
}

// ノードの出力のポートが出す信号の名前
fn signal_of(node: &Node, port: &str) -> String {
    match node {
        Node::Block { id, ports: Some(_), .. } => format!("{id}\u{0}{port}"),
        _ => node.id().to_string(),
    }
}

struct Sfg<'a> {
    diagram: &'a Diagram,
    signals: Vec<String>,
    edges: Vec<Edge>,
    issues: Vec<Issue>,
    wire_into: HashMap<PortRef, usize>,
}

impl<'a> Sfg<'a> {
    fn trace(&self, port: &PortRef) -> Trace {
        let mut elements = Elements::default();
        let mut visited = HashSet::new();
        let mut current = port.clone();
        loop {
            let Some(&w) = self.wire_into.get(&current) else { return Trace { signal: None, elements, cycle: false } };
            let wire = &self.diagram.wires[w];
            let Some(from) = self.diagram.node(&wire.from.node_id) else { return Trace { signal: None, elements, cycle: false } };
            elements.wires.push(wire.id.clone());
            if !matches!(from, Node::Branch { .. }) {
                return Trace { signal: Some(signal_of(from, &wire.from.port)), elements, cycle: false };
            }
            if !visited.insert(from.id().to_string()) {
                return Trace { signal: None, elements, cycle: true };
            }
            elements.nodes.push(from.id().to_string());
            current = PortRef { node_id: from.id().to_string(), port: "in".into() };
        }
    }

    fn build(diagram: &'a Diagram) -> Self {
        let wire_into = diagram.wires.iter().enumerate().map(|(i, w)| (w.to.clone(), i)).collect();
        let mut sfg = Sfg { diagram, signals: Vec::new(), edges: Vec::new(), issues: Vec::new(), wire_into };
        let describe = |node: &Node| -> (String, Option<String>) {
            match node {
                Node::Input { label, .. } => (pick("入力端子", "Input terminal").into(), Some(label.clone())),
                Node::Output { label, .. } => (pick("出力端子", "Output terminal").into(), Some(label.clone())),
                Node::Block { symbol, .. } => (pick("ブロック", "Block").into(), Some(symbol.clone())),
                Node::Sum { .. } => (pick("加え合わせ点", "Summing point").into(), None),
                Node::Branch { .. } => (pick("引き出し点", "Branch point").into(), None),
                Node::FromWorkspace { variable, label, .. } => ("From Workspace".into(), Some(label.as_ref().unwrap_or(variable).clone())),
                Node::ToWorkspace { variable, label, .. } => ("To Workspace".into(), Some(label.as_ref().unwrap_or(variable).clone())),
            }
        };
        let mut branch_cycle = false;
        let mut issues = Vec::new();
        for node in &diagram.nodes {
            for port in node.input_ports() {
                let port = PortRef { node_id: node.id().to_string(), port };
                let t = sfg.trace(&port);
                if t.cycle && !branch_cycle {
                    branch_cycle = true;
                    issues.push(Issue { subject: pick("引き出し点", "Branch points").into(), label: None, message: pick("だけでつながった閉路があります", "form a closed loop by themselves").into(), elements: t.elements });
                }
                if !sfg.wire_into.contains_key(&port) {
                    let (subject, label) = describe(node);
                    let message = match node {
                        Node::Block { ports: Some(ports), .. } => {
                            let name = ports.inputs.iter().find(|t| port.port == format!("in_{}", t.id)).map(|t| t.label.as_str()).unwrap_or_default();
                            tr!("の入力 {name} が未接続です", "has an unconnected input {name}")
                        }
                        _ => pick("の入力が未接続です", "has an unconnected input").into(),
                    };
                    let elements = Elements { nodes: vec![node.id().to_string()], wires: Vec::new() };
                    issues.push(Issue { subject, label, message, elements });
                }
            }
        }
        let entries = entries(diagram);
        let mut edges = Vec::new();
        for node in &diagram.nodes {
            let mut add = |port: String, to: String, gain: Poly| {
                let t = sfg.trace(&PortRef { node_id: node.id().to_string(), port });
                if let Some(signal) = t.signal {
                    let mut nodes = t.elements.nodes;
                    nodes.push(node.id().to_string());
                    edges.push(Edge { from: signal, to, gain, elements: Elements { nodes, wires: t.elements.wires } });
                }
            };
            match node {
                Node::Block { symbol, ports: Some(_), .. } => {
                    for e in entries.iter().filter(|e| e.block == *symbol) {
                        add(format!("in_{}", e.input), signal_of(node, &format!("out_{}", e.output)), Poly::symbol(&e.symbol));
                    }
                }
                Node::Block { symbol, .. } => add("in".into(), node.id().to_string(), Poly::symbol(symbol)),
                Node::Sum { inputs, .. } => {
                    for (i, input) in inputs.iter().enumerate() {
                        add(format!("in{i}"), node.id().to_string(), Poly::constant(if input.sign == Sign::Plus { 1 } else { -1 }));
                    }
                }
                _ => {}
            }
        }
        sfg.signals = diagram
            .nodes
            .iter()
            .flat_map(|n| match n {
                Node::Block { ports: Some(ports), .. } => ports.outputs.iter().map(|t| signal_of(n, &format!("out_{}", t.id))).collect(),
                Node::Input { .. } | Node::FromWorkspace { .. } | Node::Block { .. } | Node::Sum { .. } => vec![n.id().to_string()],
                Node::Output { .. } | Node::ToWorkspace { .. } | Node::Branch { .. } => Vec::new(),
            })
            .collect();
        sfg.edges = edges;
        sfg.issues = issues;
        sfg
    }

    fn outgoing(&self) -> HashMap<&str, Vec<usize>> {
        let mut out: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, e) in self.edges.iter().enumerate() {
            out.entry(e.from.as_str()).or_default().push(i);
        }
        out
    }
}

// 枝の列。前向き経路なら signals は通る信号すべて、ループなら一周分の信号
#[derive(Debug, Clone)]
struct Chain {
    edges: Vec<usize>,
    signals: Vec<String>,
    gain: Poly,
}

fn gain_of(sfg: &Sfg, edges: &[usize]) -> Poly {
    Poly::product(&edges.iter().map(|&i| sfg.edges[i].gain.clone()).collect::<Vec<_>>())
}

// 同じ信号を 2 度通らない、source から target への経路
fn forward_paths(sfg: &Sfg, source: &str, target: &str) -> Vec<Chain> {
    let out = sfg.outgoing();
    let mut paths = Vec::new();
    fn visit(sfg: &Sfg, out: &HashMap<&str, Vec<usize>>, target: &str, v: &str, edges: Vec<usize>, signals: Vec<String>, paths: &mut Vec<Chain>) {
        if v == target {
            let gain = gain_of(sfg, &edges);
            paths.push(Chain { edges, signals, gain });
            return;
        }
        for &e in out.get(v).map(Vec::as_slice).unwrap_or(&[]) {
            let to = &sfg.edges[e].to;
            if !signals.contains(to) {
                let mut edges = edges.clone();
                edges.push(e);
                let mut signals = signals.clone();
                signals.push(to.clone());
                visit(sfg, out, target, to, edges, signals, paths);
            }
        }
    }
    visit(sfg, &out, target, source, Vec::new(), vec![source.to_string()], &mut paths);
    paths
}

// 単純閉路をすべて列挙する。各閉路は、その中で番号が最小の信号から 1 回だけ数える。並列な枝も区別できるよう、枝の列として扱う
struct LoopSearch<'s, 'a> {
    sfg: &'s Sfg<'a>,
    out: HashMap<&'s str, Vec<usize>>,
    order: HashMap<&'s str, usize>,
    loops: Vec<Chain>,
}

impl<'s, 'a> LoopSearch<'s, 'a> {
    fn visit(&mut self, start: &str, min: usize, v: &str, edges: Vec<usize>, signals: Vec<String>) {
        let next_edges = self.out.get(v).cloned().unwrap_or_default();
        for e in next_edges {
            let to = self.sfg.edges[e].to.clone();
            let mut next = edges.clone();
            next.push(e);
            if to == start {
                let gain = gain_of(self.sfg, &next);
                self.loops.push(Chain { edges: next, signals: signals.clone(), gain });
            } else if self.order.get(to.as_str()).is_some_and(|&k| k > min) && !signals.contains(&to) {
                let mut signals = signals.clone();
                signals.push(to.clone());
                self.visit(start, min, &to, next, signals);
            }
        }
    }
}

fn find_loops(sfg: &Sfg) -> Vec<Chain> {
    let order = sfg.signals.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut search = LoopSearch { sfg, out: sfg.outgoing(), order, loops: Vec::new() };
    for (min, start) in sfg.signals.iter().enumerate() {
        search.visit(start, min, start, Vec::new(), vec![start.clone()]);
    }
    search.loops
}

// candidates に含まれるループだけで Δ を計算する。互いに接しないループの組（2 個以上）も返す
struct Determinant<'a> {
    loops: &'a [Chain],
    candidates: &'a [usize],
    terms: Vec<Poly>,
    combos: Vec<Vec<usize>>,
}

impl Determinant<'_> {
    fn visit(&mut self, from: usize, used: &HashSet<String>, gain: &Poly, chosen: &[usize]) {
        for k in from..self.candidates.len() {
            let i = self.candidates[k];
            if self.loops[i].signals.iter().any(|s| used.contains(s)) {
                continue;
            }
            let g = gain.mul(&self.loops[i].gain);
            let mut next = chosen.to_vec();
            next.push(i);
            self.terms.push(if next.len() % 2 == 1 { g.neg() } else { g.clone() });
            if next.len() >= 2 {
                self.combos.push(next.clone());
            }
            let mut used = used.clone();
            used.extend(self.loops[i].signals.iter().cloned());
            self.visit(k + 1, &used, &g, &next);
        }
    }
}

fn graph_determinant(loops: &[Chain], candidates: &[usize]) -> (Poly, Vec<Vec<usize>>) {
    let mut d = Determinant { loops, candidates, terms: vec![Poly::constant(1)], combos: Vec::new() };
    d.visit(0, &HashSet::new(), &Poly::constant(1), &[]);
    (Poly::add(&d.terms), d.combos)
}

/// 出力として選べる信号: 出力端子（To Workspace も）か、信号線
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SignalRef {
    Output {
        #[serde(rename = "nodeId")]
        node_id: String,
    },
    Wire {
        #[serde(rename = "wireId")]
        wire_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DerivedTerm {
    pub gain: Poly,
    pub elements: Elements,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DerivedPath {
    pub gain: Poly,
    pub cofactor: Poly,
    pub elements: Elements,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NonTouching {
    pub loops: Vec<usize>,
    pub elements: Elements,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Derived {
    pub numerator: Poly,
    pub denominator: Poly,
    pub paths: Vec<DerivedPath>,
    pub loops: Vec<DerivedTerm>,
    pub non_touching: Vec<NonTouching>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Derivation {
    pub issues: Vec<Issue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Derived>,
}

// 指定した出力の信号と、その信号を出すノードから出力までの線・引き出し点
fn resolve_target(sfg: &Sfg, target: &SignalRef) -> (Option<String>, Elements) {
    match target {
        SignalRef::Output { node_id } => {
            let t = sfg.trace(&PortRef { node_id: node_id.clone(), port: "in".into() });
            (t.signal, merge(&[&t.elements, &Elements { nodes: vec![node_id.clone()], wires: Vec::new() }]))
        }
        SignalRef::Wire { wire_id } => {
            let Some(wire) = sfg.diagram.wires.iter().find(|w| &w.id == wire_id) else { return (None, Elements::default()) };
            match sfg.diagram.node(&wire.from.node_id) {
                Some(Node::Branch { id, .. }) => {
                    let t = sfg.trace(&PortRef { node_id: id.clone(), port: "in".into() });
                    (t.signal, merge(&[&t.elements, &Elements { nodes: vec![id.clone()], wires: vec![wire.id.clone()] }]))
                }
                from => (from.map(|n| signal_of(n, &wire.from.port)), Elements { nodes: Vec::new(), wires: vec![wire.id.clone()] }),
            }
        }
    }
}

/// 図の、入力端子 input_id から target への伝達関数（記号の形）と途中経過
pub fn derive(diagram: &Diagram, input_id: &str, target: &SignalRef) -> Derivation {
    let sfg = Sfg::build(diagram);
    let issues = sfg.issues.clone();
    if !matches!(diagram.node(input_id), Some(Node::Input { .. } | Node::FromWorkspace { .. })) {
        return Derivation { issues, error: Some(pick("入力端子が見つかりません", "No input terminal found").into()), result: None };
    }
    let (signal, target_elements) = resolve_target(&sfg, target);
    let Some(signal) = signal else {
        return Derivation { issues, error: Some(pick("出力の信号がどこにもつながっていません", "The output signal is not connected to anything").into()), result: None };
    };
    let loops = find_loops(&sfg);
    let all: Vec<usize> = (0..loops.len()).collect();
    let (delta, combos) = graph_determinant(&loops, &all);
    if delta.is_zero() {
        let error = pick("Δ = 0 になるため、伝達関数が定まりません（ループゲインがちょうど 1 の代数ループ）", "Δ = 0, so the transfer function is undefined (an algebraic loop with a loop gain of exactly 1)");
        return Derivation { issues, error: Some(error.into()), result: None };
    }
    let elements_of = |chain: &Chain| merge(&chain.edges.iter().map(|&e| &sfg.edges[e].elements).collect::<Vec<_>>());
    let loop_terms: Vec<DerivedTerm> = loops.iter().map(|l| DerivedTerm { gain: l.gain.clone(), elements: elements_of(l) }).collect();
    let input_elements = Elements { nodes: vec![input_id.to_string()], wires: Vec::new() };
    let paths: Vec<DerivedPath> = forward_paths(&sfg, input_id, &signal)
        .into_iter()
        .map(|path| {
            let touched: HashSet<&String> = path.signals.iter().collect();
            let untouched: Vec<usize> = all.iter().copied().filter(|&i| !loops[i].signals.iter().any(|s| touched.contains(s))).collect();
            let cofactor = graph_determinant(&loops, &untouched).0;
            let elements = merge(&[&elements_of(&path), &input_elements, &target_elements]);
            DerivedPath { gain: path.gain, cofactor, elements }
        })
        .collect();
    let numerator = Poly::add(&paths.iter().map(|p| p.gain.mul(&p.cofactor)).collect::<Vec<_>>());
    let non_touching = combos
        .into_iter()
        .map(|combo| {
            let elements = merge(&combo.iter().map(|&i| &loop_terms[i].elements).collect::<Vec<_>>());
            NonTouching { loops: combo, elements }
        })
        .collect();
    Derivation { issues, error: None, result: Some(Derived { numerator, denominator: delta, paths, loops: loop_terms, non_touching }) }
}
