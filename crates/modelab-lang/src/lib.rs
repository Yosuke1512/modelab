// modelab の言語。MATLAB 寄りの文法の行列言語を、字句解析・構文解析・評価する。
// フェーズ 0 では、式・行列・添字・代入と、少しの組み込み関数（plot を含む）だけを持つ。

mod ast;
mod builtins;
mod display;
mod error;
mod figure;
mod index;
mod interp;
mod lexer;
mod ops;
mod parser;
mod value;

pub use display::Format;
pub use error::{Error, Span};
pub use figure::{Figure, FigureEvent, LineStyle, Series};
pub use interp::{EvalOutcome, Interp, Output, VarInfo};
pub use value::{Array, Class, Value};
