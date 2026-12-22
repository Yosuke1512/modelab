// modelab の言語。MATLAB 寄りの文法の行列言語を、字句解析・構文解析・評価する。

mod ast;
mod builtins;
mod display;
mod error;
mod figure;
mod index;
mod interp;
mod lexer;
mod linalg;
mod ops;
mod parser;
mod value;

pub use display::Format;
pub use builtins::names as builtin_names;
pub use error::{Error, ErrorInfo, Location, Span};
pub use figure::{Figure, FigureEvent, LineStyle, Series};
pub use interp::{EvalOutcome, Interp, Output, VarInfo};
pub use value::{Array, Class, Exception, FuncHandle, Source, Value};
