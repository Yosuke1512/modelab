// 図（plot などで描くグラフ）のデータ。描くのは画面側で、ここではデータと線の書式だけを持つ。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::error::{Result, bail};
use crate::value::Array;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Figure {
    pub id: u32,
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub series: Vec<Series>,
    // hold on のとき、plot は線を足す（off なら描き直す）
    pub hold: bool,
}

impl Figure {
    fn new(id: u32) -> Self {
        Self { id, title: String::new(), xlabel: String::new(), ylabel: String::new(), series: Vec::new(), hold: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Series {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub style: LineStyle,
}

/// 線の書式（'r--o' など）。色は MATLAB の 1 文字の名前（r, g, b, c, m, y, k, w）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineStyle {
    // なければ色の順番で決める
    pub color: Option<String>,
    // "-", "--", ":", "-."。None は線を引かない
    pub line: Option<String>,
    pub marker: Option<String>,
}

impl Default for LineStyle {
    fn default() -> Self {
        Self { color: None, line: Some("-".into()), marker: None }
    }
}

pub fn parse_style(spec: &str) -> Result<LineStyle> {
    let (mut color, mut line, mut marker) = (None, None, None);
    let mut rest = spec;
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix("--").or_else(|| rest.strip_prefix("-.")) {
            line = Some(rest[..2].to_string());
            rest = r;
            continue;
        }
        rest = &rest[c.len_utf8()..];
        match c {
            '-' | ':' => line = Some(c.to_string()),
            'r' | 'g' | 'b' | 'c' | 'm' | 'y' | 'k' | 'w' => color = Some(c.to_string()),
            'o' | '+' | '*' | '.' | 'x' | 's' | 'd' | '^' | 'v' | '>' | '<' | 'p' | 'h' => marker = Some(c.to_string()),
            _ => bail!("線の書式「{spec}」の「{c}」は使えません。"),
        }
    }
    // 印だけを指定したら、線は引かない
    let line = match (line, &marker) {
        (Some(l), _) => Some(l),
        (None, Some(_)) => None,
        (None, None) => Some("-".to_string()),
    };
    Ok(LineStyle { color, line, marker })
}

/// plot(x, y) の 1 組を線にする。y が行列なら列ごとに 1 本
pub fn series_of(x: Option<&Array>, y: &Array, style: &LineStyle) -> Result<Vec<Series>> {
    if y.is_empty() {
        return Ok(Vec::new());
    }
    let columns = |m: &Array| -> Vec<Vec<f64>> { (0..m.cols).map(|c| m.data[c * m.rows..(c + 1) * m.rows].to_vec()).collect() };
    let ys: Vec<Vec<f64>> = if y.is_vector() {
        vec![y.data.clone()]
    } else if x.is_some_and(|x| x.is_vector() && x.numel() == y.cols && x.numel() != y.rows) {
        columns(&y.transpose())
    } else {
        columns(y)
    };
    let n = ys[0].len();
    let xs: Vec<Vec<f64>> = match x {
        None => vec![(1..=n).map(|k| k as f64).collect(); ys.len()],
        Some(x) if x.is_vector() => {
            if x.numel() != n {
                bail!("plot の x と y の長さが合いません（{} と {}）。", x.numel(), n);
            }
            vec![x.data.clone(); ys.len()]
        }
        Some(x) if x.rows == y.rows && x.cols == y.cols => columns(x),
        Some(x) => bail!("plot の x と y の大きさが合いません（{} と {}）。", x.size_text(), y.size_text()),
    };
    Ok(xs.into_iter().zip(ys).map(|(x, y)| Series { x, y, style: style.clone() }).collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FigureEvent {
    Updated { id: u32 },
    Closed { id: u32 },
}

impl FigureEvent {
    pub fn id(self) -> u32 {
        match self {
            FigureEvent::Updated { id } | FigureEvent::Closed { id } => id,
        }
    }
}

#[derive(Debug, Default)]
pub struct Figures {
    map: BTreeMap<u32, Figure>,
    current: Option<u32>,
}

impl Figures {
    pub fn get(&self, id: u32) -> Option<&Figure> {
        self.map.get(&id)
    }

    /// 今の図（なければ 1 番を作る）
    pub fn current(&mut self) -> &mut Figure {
        let id = self.current.unwrap_or(1);
        self.select(id)
    }

    pub fn select(&mut self, id: u32) -> &mut Figure {
        self.current = Some(id);
        self.map.entry(id).or_insert_with(|| Figure::new(id))
    }

    pub fn next_id(&self) -> u32 {
        self.map.keys().next_back().map_or(1, |id| id + 1)
    }

    pub fn current_id(&self) -> Option<u32> {
        self.current
    }

    pub fn ids(&self) -> Vec<u32> {
        self.map.keys().copied().collect()
    }

    pub fn close(&mut self, id: u32) -> bool {
        let closed = self.map.remove(&id).is_some();
        if self.current == Some(id) {
            self.current = self.map.keys().next_back().copied();
        }
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles() {
        let s = parse_style("r--o").unwrap();
        assert_eq!((s.color.as_deref(), s.line.as_deref(), s.marker.as_deref()), (Some("r"), Some("--"), Some("o")));
        assert_eq!(parse_style("bo").unwrap().line, None);
        assert_eq!(parse_style("").unwrap().line.as_deref(), Some("-"));
        assert!(parse_style("q").is_err());
    }
}
