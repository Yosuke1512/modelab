// 図（plot などで描くグラフ）のデータ。描くのは画面側で、ここではデータと書式だけを持つ。
// 1 つの図は subplot で rows×cols に分けられ、それぞれの位置に軸（Axes）を 1 つ持つ。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::error::{Result, bail};
use crate::value::Array;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Figure {
    pub id: u32,
    // subplot の分け方
    pub rows: usize,
    pub cols: usize,
    pub axes: Vec<Axes>,
    // 今の軸（axes の添字）
    pub current: usize,
    // 目盛りの数値の有効数字（figdigits。None なら設定ファイルの値）
    pub digits: Option<u32>,
    // figdigits を実行した回数。画面のツールバーで選んだ桁数より、後から実行した figdigits を優先するのに使う
    pub digits_set: u32,
}

/// 画像の形式（saveas・exportgraphics）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageFormat {
    Png,
    Svg,
}

/// 図を画像にする依頼。描くのは画面側
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FigureExport {
    pub figure: Figure,
    pub format: ImageFormat,
    // PNG の解像度 [dpi]
    pub resolution: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Scale {
    Linear,
    Log,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Axes {
    // subplot の位置（1 から、行ごとに左から右）
    pub position: usize,
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub series: Vec<Series>,
    // hold on のとき、plot は線を足す（off なら描き直す）
    pub hold: bool,
    pub xscale: Scale,
    pub yscale: Scale,
    pub grid: bool,
    // 凡例を出すか（文字は series の label）
    pub legend: bool,
    // 表示の範囲（None なら自動）
    pub xlim: Option<[f64; 2]>,
    pub ylim: Option<[f64; 2]>,
    // 同じ番号の軸は、横軸の拡大・移動を連動させる（ボード線図のゲインと位相）
    pub xlink: Option<u32>,
    // 縦軸の目盛りを角度向き（15・30・45・90・180° の倍数）にする（ボード線図の位相）
    pub ytick_degrees: bool,
    // 目盛りの数値の書式（xtickformat・ytickformat。'%.2f' など）
    pub xtick_format: Option<String>,
    pub ytick_format: Option<String>,
    // 縦と横の 1 目盛りの長さをそろえる（axis equal。ナイキスト線図、極と零点）
    pub equal: bool,
    // 特性値の点（ステップ応答の最大値・立ち上がり・整定・定常値）。図のウィンドウの「特性値」で出し入れする
    pub marks: Vec<Mark>,
}

/// 特性値の点。series は色をそろえる線の番号（axes.series の添字）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub x: f64,
    pub y: f64,
    pub label: String,
    pub series: usize,
}

impl Axes {
    fn new(position: usize) -> Self {
        Self {
            position,
            title: String::new(),
            xlabel: String::new(),
            ylabel: String::new(),
            series: Vec::new(),
            hold: false,
            xscale: Scale::Linear,
            yscale: Scale::Linear,
            grid: false,
            legend: false,
            xlim: None,
            ylim: None,
            xlink: None,
            ytick_degrees: false,
            xtick_format: None,
            ytick_format: None,
            equal: false,
            marks: Vec::new(),
        }
    }

    /// hold off の plot で描き直す（軸の書式も元に戻す）
    pub fn reset(&mut self) {
        let position = self.position;
        *self = Self::new(position);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SeriesKind {
    Line,
    // 縦の線と印（離散時間の信号）
    Stem,
    // 階段（次の点まで値を保つ）
    Stairs,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub style: LineStyle,
    pub kind: SeriesKind,
    // 凡例の文字
    pub label: Option<String>,
}

/// MATLAB の既定の色の順番（画面側の COLOR_ORDER と同じ）。系ごとに色をそろえたいときに使う
pub const COLOR_ORDER: [&str; 7] = ["#0072BD", "#D95319", "#EDB120", "#7E2F8E", "#77AC30", "#4DBEEE", "#A2142F"];

/// 線の書式（'r--o' など）。色は MATLAB の 1 文字の名前（r, g, b, c, m, y, k, w）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineStyle {
    // なければ色の順番で決める。#RRGGBB でもよい（言語からは 1 文字の名前だけ）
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
            _ => bail!("線の書式「{spec}」の「{c}」は使えません。", "Invalid character '{c}' in the line style '{spec}'."),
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
pub fn series_of(x: Option<&Array>, y: &Array, style: &LineStyle, kind: SeriesKind) -> Result<Vec<Series>> {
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
                bail!("x と y の長さが合いません（{} と {}）。", "The lengths of x and y differ ({} and {}).", x.numel(), n);
            }
            vec![x.data.clone(); ys.len()]
        }
        Some(x) if x.rows == y.rows && x.cols == y.cols => columns(x),
        Some(x) => bail!("x と y の大きさが合いません（{} と {}）。", "The sizes of x and y differ ({} and {}).", x.size_text(), y.size_text()),
    };
    Ok(xs.into_iter().zip(ys).map(|(x, y)| Series { x, y, style: style.clone(), kind, label: None }).collect())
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

impl Figure {
    fn new(id: u32) -> Self {
        Self { id, rows: 1, cols: 1, axes: vec![Axes::new(1)], current: 0, digits: None, digits_set: 0 }
    }

    pub fn current_axes(&self) -> &Axes {
        &self.axes[self.current]
    }

    pub fn current_axes_mut(&mut self) -> &mut Axes {
        &mut self.axes[self.current]
    }

    /// subplot(rows, cols, position)。分け方が変われば、ほかの軸は消す（MATLAB と同じ）
    pub fn subplot(&mut self, rows: usize, cols: usize, position: usize) -> Result<()> {
        if rows == 0 || cols == 0 || position == 0 || position > rows * cols {
            bail!("subplot の位置 {position} は、{rows}×{cols} の中にありません。", "The subplot position {position} is outside the {rows}×{cols} grid.");
        }
        if (rows, cols) != (self.rows, self.cols) {
            let single_empty = self.rows * self.cols == 1 && self.axes.iter().all(|a| a.series.is_empty());
            if !single_empty {
                self.axes.clear();
            } else {
                self.axes.retain(|a| !a.series.is_empty());
            }
            self.rows = rows;
            self.cols = cols;
        }
        self.current = match self.axes.iter().position(|a| a.position == position) {
            Some(k) => k,
            None => {
                self.axes.push(Axes::new(position));
                self.axes.sort_by_key(|a| a.position);
                self.axes.iter().position(|a| a.position == position).expect("足した軸がある")
            }
        };
        Ok(())
    }

    /// clf: 図を空にする
    pub fn clear(&mut self) {
        let digits_set = self.digits_set + 1;
        *self = Self { digits_set, ..Self::new(self.id) };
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

    #[test]
    fn subplots() {
        let mut f = Figure::new(1);
        f.subplot(2, 1, 2).unwrap();
        assert_eq!((f.rows, f.cols, f.axes.len(), f.current_axes().position), (2, 1, 1, 2));
        f.subplot(2, 1, 1).unwrap();
        assert_eq!((f.axes.len(), f.current_axes().position), (2, 1));
        assert!(f.subplot(2, 1, 3).is_err());
    }
}
