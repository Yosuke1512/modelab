// エラーと、ソースの中の位置。

use serde::Serialize;

/// ソースの中の位置（バイト単位の半開区間）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// エラーが起きた場所（file がなければコンソールの入力）。行と列は 1 から数える
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub file: Option<String>,
    // 関数の中なら、その関数の名前
    pub function: Option<String>,
    pub line: usize,
    pub column: usize,
}

impl Location {
    pub fn new(file: Option<String>, function: Option<String>, text: &str, at: usize) -> Self {
        let before = &text[..at.min(text.len())];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |s| s.chars().count()) + 1;
        Self { file, function, line, column }
    }
}

/// エラー。中身は Box に入れて、Result を小さく保つ（式を評価するたびに Result を返すので）
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Error(Box<ErrorInfo>);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInfo {
    pub message: String,
    // error('modelab:id', …) の識別子
    pub identifier: String,
    // 場所のソースの中の位置
    pub span: Option<Span>,
    pub location: Option<Location>,
    // 呼び出しの経路（内側から外側へ）
    pub stack: Vec<Location>,
    // Ctrl+C での中断と exit（try では受けない）
    #[serde(skip)]
    pub interrupted: bool,
    // exit・quit で、アプリの終了を頼まれた（エラーとしては見せない）
    #[serde(skip)]
    pub exit: bool,
    // 場所を付けたときの呼び出しの深さ（呼び出し元で経路を足すのに使う）
    #[serde(skip)]
    pub(crate) depth: Option<usize>,
}

impl std::ops::Deref for Error {
    type Target = ErrorInfo;

    fn deref(&self) -> &ErrorInfo {
        &self.0
    }
}

impl std::ops::DerefMut for Error {
    fn deref_mut(&mut self) -> &mut ErrorInfo {
        &mut self.0
    }
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self(Box::new(ErrorInfo {
            message: message.into(),
            identifier: String::new(),
            span: None,
            location: None,
            stack: Vec::new(),
            interrupted: false,
            exit: false,
            depth: None,
        }))
    }

    pub fn at(message: impl Into<String>, span: Span) -> Self {
        let mut error = Self::new(message);
        error.span = Some(span);
        error
    }

    pub fn with_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = identifier.into();
        self
    }

    /// exit・quit。その後ろの文は実行せず（try でも受けない）、画面にアプリの終了を頼む
    pub fn exit() -> Self {
        let mut error = Self::new("exit");
        error.interrupted = true;
        error.exit = true;
        error
    }

    pub fn interrupted() -> Self {
        let mut error = Self::new(crate::lang::pick("中断しました。", "Interrupted."));
        error.interrupted = true;
        error
    }

    pub fn into_info(self) -> ErrorInfo {
        *self.0
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// エラーを返して関数を抜ける。文は日本語と英語を並べて書く（bail!("「{name}」がありません。", "'{name}' does not exist.")。tr! と同じ）
macro_rules! bail {
    ($($arg:tt)+) => {
        return Err($crate::error::Error::new($crate::tr!($($arg)+)))
    };
}

pub(crate) use bail;
