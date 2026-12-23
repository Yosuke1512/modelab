// 整数係数の多変数多項式。変数はブロックの記号（"G_1"、"H" など）。
// メイソンの公式に出てくる量は、どれも「ブロックの記号の積 × 整数」の和なので、この範囲で閉じる（loop-canvas と同じ）。
// 正規化: 同類項はまとめ、係数 0 の項は除き、次数の低い順（同じ次数なら記号の自然順）に並べる。

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Term {
    pub coef: i64,
    // (記号, 指数)。記号の自然順
    pub factors: Vec<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(transparent)]
pub struct Poly(pub Vec<Term>);

// 数字の部分は数として比べる自然順（G_2 < G_10。loop-canvas の localeCompare(…, { numeric: true }) に近い）
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((d, text)) if *d == digit => text.push(c),
                _ => out.push((digit, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let order = match (p.0, q.0) {
            (true, true) => {
                let (m, n) = (p.1.trim_start_matches('0'), q.1.trim_start_matches('0'));
                m.len().cmp(&n.len()).then_with(|| m.cmp(n))
            }
            _ => p.1.to_lowercase().cmp(&q.1.to_lowercase()).then_with(|| p.1.cmp(&q.1)),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    x.len().cmp(&y.len())
}

fn key(factors: &[(String, u32)]) -> String {
    factors.iter().map(|(s, e)| format!("{s}^{e}")).collect::<Vec<_>>().join("\u{0}")
}

fn degree(term: &Term) -> u32 {
    term.factors.iter().map(|(_, e)| e).sum()
}

impl Poly {
    fn normalize(terms: impl IntoIterator<Item = Term>) -> Poly {
        let mut by_key: BTreeMap<String, Term> = BTreeMap::new();
        for term in terms {
            by_key.entry(key(&term.factors)).and_modify(|t| t.coef += term.coef).or_insert(term);
        }
        let mut terms: Vec<Term> = by_key.into_values().filter(|t| t.coef != 0).collect();
        terms.sort_by(|a, b| degree(a).cmp(&degree(b)).then_with(|| natural_cmp(&key(&a.factors), &key(&b.factors))));
        Poly(terms)
    }

    pub fn constant(c: i64) -> Poly {
        Poly::normalize([Term { coef: c, factors: Vec::new() }])
    }

    pub fn symbol(name: &str) -> Poly {
        Poly(vec![Term { coef: 1, factors: vec![(name.to_string(), 1)] }])
    }

    pub fn add(polys: &[Poly]) -> Poly {
        Poly::normalize(polys.iter().flat_map(|p| p.0.iter().cloned()))
    }

    pub fn neg(&self) -> Poly {
        Poly(self.0.iter().map(|t| Term { coef: -t.coef, factors: t.factors.clone() }).collect())
    }

    pub fn mul(&self, other: &Poly) -> Poly {
        let terms = self.0.iter().flat_map(|x| {
            other.0.iter().map(move |y| {
                let mut exponents: BTreeMap<String, u32> = BTreeMap::new();
                for (s, e) in x.factors.iter().chain(&y.factors) {
                    *exponents.entry(s.clone()).or_insert(0) += e;
                }
                let mut factors: Vec<(String, u32)> = exponents.into_iter().collect();
                factors.sort_by(|a, b| natural_cmp(&a.0, &b.0));
                Term { coef: x.coef * y.coef, factors }
            })
        });
        Poly::normalize(terms)
    }

    pub fn product(polys: &[Poly]) -> Poly {
        polys.iter().fold(Poly::constant(1), |acc, p| acc.mul(p))
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub fn is_one(&self) -> bool {
        self.0.len() == 1 && self.0[0].coef == 1 && self.0[0].factors.is_empty()
    }

    /// 使っている記号（重ならないように、出てきた順）
    pub fn symbols(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (s, _) in self.0.iter().flat_map(|t| &t.factors) {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        out
    }

    /// 文字の形（G_1*G_2 + 2*H^2）。記号は変数の名前にできればその形にする
    pub fn text(&self) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut s = String::new();
        for (i, term) in self.0.iter().enumerate() {
            let body: Vec<String> = term
                .factors
                .iter()
                .map(|(sym, e)| {
                    let name = super::model::variable_name(sym).unwrap_or_else(|| sym.clone());
                    if *e > 1 { format!("{name}^{e}") } else { name }
                })
                .collect();
            let magnitude = term.coef.unsigned_abs();
            let text = match (body.is_empty(), magnitude) {
                (true, m) => m.to_string(),
                (false, 1) => body.join("*"),
                (false, m) => format!("{m}*{}", body.join("*")),
            };
            match (i, term.coef < 0) {
                (0, true) => s.push_str(&format!("-{text}")),
                (0, false) => s.push_str(&text),
                (_, true) => s.push_str(&format!(" - {text}")),
                (_, false) => s.push_str(&format!(" + {text}")),
            }
        }
        s
    }
}

/// 分数の文字の形（G/(1 + G*H)）
pub fn fraction_text(numerator: &Poly, denominator: &Poly) -> String {
    if numerator.is_zero() {
        return "0".into();
    }
    if denominator.is_one() {
        return numerator.text();
    }
    let wrap = |p: &Poly| {
        let single = p.0.len() == 1 && (p.0[0].factors.len() <= 1 || p.0[0].coef == 1);
        if single && p.0[0].coef > 0 { p.text() } else { format!("({})", p.text()) }
    };
    format!("{}/{}", wrap(numerator), wrap(denominator))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_text() {
        let g = Poly::symbol("G");
        let h = Poly::symbol("H");
        let delta = Poly::add(&[Poly::constant(1), g.mul(&h)]);
        assert_eq!(delta.text(), "1 + G*H");
        assert_eq!(fraction_text(&g, &delta), "G/(1 + G*H)");
        assert_eq!(Poly::add(&[g.clone(), g.clone()]).text(), "2*G");
        assert_eq!(g.mul(&g).neg().text(), "-G^2");
        assert!(Poly::add(&[g.clone(), g.neg()]).is_zero());
        assert_eq!(natural_cmp("G_2", "G_10"), Ordering::Less);
        assert_eq!(Poly::symbol("\\omega_n").text(), "omega_n");
    }
}
