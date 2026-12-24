// modelab の言語。MATLAB 寄りの文法の行列言語を、字句解析・構文解析・評価する。

pub mod analysis;
mod ast;
mod builtins;
mod control;
pub mod diagram;
mod discretize;
mod display;
mod error;
mod figure;
mod freq;
pub mod fsmove;
pub mod help;
mod index;
mod interp;
pub mod lang;
mod lexer;
mod linalg;
mod matfile;
mod ops;
mod parser;
mod polynomial;
mod text;
mod time;
mod value;

pub use display::{Format, disp as value_text, fmt_g, preview as value_preview};
pub use builtins::names as builtin_names;
pub use control::{StateSpace, Tf};
pub use error::{Error, ErrorInfo, Location, Span};
pub use figure::{Axes, Figure, FigureEvent, FigureExport, ImageFormat, LineStyle, Mark, Scale, Series, SeriesKind};
pub use interp::{EvalOutcome, FigureExporter, FigureSink, FigureUpdate, Interp, Output, OutputSink, VarInfo, check_syntax};
pub use text::{TextEncoding, decode_text};
pub use value::{Array, Class, Exception, FuncHandle, Record, Source, Value};
