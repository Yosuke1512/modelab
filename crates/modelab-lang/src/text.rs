// ファイルの文字コード。UTF-8 として読めなければ Shift_JIS として読む（日本語のコメントを書いた古い MATLAB のファイル）。

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TextEncoding {
    Utf8,
    ShiftJis,
}

/// バイト列を文字列にする。先頭の BOM は除く
pub fn decode_text(bytes: &[u8]) -> (String, TextEncoding) {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_string(), TextEncoding::Utf8),
        Err(_) => {
            let (text, _, _) = encoding_rs::SHIFT_JIS.decode(bytes);
            (text.into_owned(), TextEncoding::ShiftJis)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_and_shift_jis() {
        assert_eq!(decode_text("% 日本語".as_bytes()), ("% 日本語".to_string(), TextEncoding::Utf8));
        let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode("% 日本語のコメント");
        assert_eq!(decode_text(&sjis), ("% 日本語のコメント".to_string(), TextEncoding::ShiftJis));
        assert_eq!(decode_text(b"\xEF\xBB\xBFx = 1").0, "x = 1");
    }
}
