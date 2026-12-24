// 図のファイル（.mld）の形。loop-canvas の形式（version 1）に、サンプル時間 ts（なければ連続時間）を足した version 2。
// loop-canvas の図（version 1）も読める。キーの名前は loop-canvas と同じ（camelCase）。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sign {
    #[serde(rename = "+")]
    Plus,
    #[serde(rename = "-")]
    Minus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SumInput {
    pub side: Side,
    pub sign: Sign,
}

/// ブロックのポート。id と label は、中身の図の端子のもの
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Terminal {
    pub id: String,
    pub label: String,
}

/// 中身の図の端子が 1 入力 1 出力でないブロックの、ポートの並び（上から）。ポートの名前は in_<端子の ID>・out_<端子の ID>
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockPorts {
    pub inputs: Vec<Terminal>,
    pub outputs: Vec<Terminal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Node {
    Input {
        id: String,
        label: String,
        position: Point,
    },
    Output {
        id: String,
        label: String,
        position: Point,
    },
    Block {
        id: String,
        symbol: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expr: Option<String>,
        // 中身を設計した子の図のファイル名（同じフォルダ）
        #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        // なければ 1 入力 1 出力（ポートは in と out）
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ports: Option<BlockPorts>,
        flipped: bool,
        position: Point,
    },
    Sum {
        id: String,
        inputs: Vec<SumInput>,
        #[serde(rename = "outputSide")]
        output_side: Side,
        position: Point,
    },
    Branch {
        id: String,
        position: Point,
    },
    // ワークスペースの [時刻 値] の行列を、信号として出す。variable は変数の名前か式
    #[serde(rename = "fromWorkspace")]
    FromWorkspace {
        id: String,
        variable: String,
        // 図での信号の名前（R(s) など）。なければ変数の名前で呼ぶ
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        position: Point,
    },
    // 信号を、ワークスペースの変数（[時刻 値] の行列）に入れる
    #[serde(rename = "toWorkspace")]
    ToWorkspace {
        id: String,
        variable: String,
        // 図での信号の名前（R(s) など）。なければ変数の名前で呼ぶ
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        position: Point,
    },
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Node::Input { id, .. }
            | Node::Output { id, .. }
            | Node::Block { id, .. }
            | Node::Sum { id, .. }
            | Node::Branch { id, .. }
            | Node::FromWorkspace { id, .. }
            | Node::ToWorkspace { id, .. } => id,
        }
    }

    /// 入力のポートの名前（入力端子と From Workspace にはない。加え合わせ点は in0, in1, …）
    pub fn input_ports(&self) -> Vec<String> {
        match self {
            Node::Input { .. } | Node::FromWorkspace { .. } => Vec::new(),
            Node::Block { ports: Some(ports), .. } => ports.inputs.iter().map(|t| format!("in_{}", t.id)).collect(),
            Node::Output { .. } | Node::ToWorkspace { .. } | Node::Block { .. } | Node::Branch { .. } => vec!["in".into()],
            Node::Sum { inputs, .. } => (0..inputs.len()).map(|i| format!("in{i}")).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortRef {
    #[serde(rename = "nodeId")]
    pub node_id: String,
    pub port: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub id: String,
    pub from: PortRef,
    pub to: PortRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waypoints: Option<Vec<Point>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagram {
    pub version: u32,
    // サンプル時間。なければ連続時間の図
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts: Option<f64>,
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    // loop-canvas の文字パラメータの値（modelab ではワークスペースの変数を使うので、読むだけ）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<BTreeMap<String, f64>>,
}

impl Diagram {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id() == id)
    }
}

/// 図のファイルの中身を読む
pub fn parse(text: &str) -> Result<Diagram> {
    let diagram: Diagram = match serde_json::from_str(text) {
        Ok(d) => d,
        Err(e) => bail!("図のファイルとして読み込めません（{e}）。", "Cannot read this as a diagram file ({e})."),
    };
    if !(1..=2).contains(&diagram.version) {
        bail!("図のファイルの版 {} は読めません（1 か 2）。", "Cannot read diagram file version {} (1 or 2).", diagram.version);
    }
    if let Some(ts) = diagram.ts
        && !(ts > 0.0 && ts.is_finite())
    {
        bail!("図のサンプル時間は正の数にしてください（{ts}）。", "The sample time of the diagram must be positive ({ts}).");
    }
    let mut ids = std::collections::HashSet::new();
    for node in &diagram.nodes {
        if !ids.insert(node.id()) {
            bail!("図のファイルに、同じ ID「{}」のノードが 2 つあります。", "The diagram file has two nodes with the same ID '{}'.", node.id());
        }
    }
    Ok(diagram)
}

/// ブロックの記号から変数の名前を作る（`\` と波括弧を除く: G_{12} → G_12、\omega_n → omega_n）。名前にならなければ None
pub fn variable_name(symbol: &str) -> Option<String> {
    let name: String = symbol.chars().filter(|c| !matches!(c, '\\' | '{' | '}')).collect();
    let mut chars = name.chars();
    let first = chars.next()?;
    (first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
}

/// 端子のラベルを、名前で探すときの形にする（"R(s)" → "R"、"\theta_{ref}(s)" → "theta_ref"）
pub fn label_key(label: &str) -> String {
    let plain: String = label.chars().filter(|c| !matches!(c, '\\' | '{' | '}' | ' ')).collect();
    for suffix in ["(s)", "(z)", "(t)", "[k]"] {
        if let Some(stripped) = plain.strip_suffix(suffix) {
            return stripped.to_string();
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(variable_name("G_1").as_deref(), Some("G_1"));
        assert_eq!(variable_name("G_{12}").as_deref(), Some("G_12"));
        assert_eq!(variable_name("\\omega_n").as_deref(), Some("omega_n"));
        assert_eq!(variable_name("1/s"), None);
        assert_eq!(label_key("R(s)"), "R");
        assert_eq!(label_key("\\theta_{ref}(s)"), "theta_ref");
        assert_eq!(label_key("Y"), "Y");
    }
}
