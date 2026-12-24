// 設定ファイル（ホームのフォルダの .modelab。Linux は /home/<名前>/.modelab、Windows は C:\Users\<名前>\.modelab）。
// 形は TOML。書いていない項目は None にして、画面が既定の値を使う。画面への反映は app/src/settings.ts。
// ファイルがなければ、説明つきのひな形（すべての項目がコメント）を作る。あるファイルは書き換えない。

use std::path::PathBuf;

use modelab_lang::lang::{self, Lang};
use modelab_lang::tr;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = ".modelab";
const TEMPLATE_JA: &str = include_str!("settings/ja.toml");
const TEMPLATE_EN: &str = include_str!("settings/en.toml");

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    appearance: Appearance,
    colors: Colors,
    editor: Editor,
    console: Console,
    plot: Plot,
    startup: Startup,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Language {
    Ja,
    En,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Appearance {
    theme: Option<Theme>,
    language: Option<Language>,
    font: Option<String>,
    #[serde(deserialize_with = "font_size")]
    font_size: Option<f64>,
    ui_font: Option<String>,
    #[serde(deserialize_with = "zoom")]
    zoom: Option<f64>,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Colors {
    light: Palette,
    dark: Palette,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Palette {
    background: Option<Color>,
    surface: Option<Color>,
    panel: Option<Color>,
    border: Option<Color>,
    text: Option<Color>,
    muted: Option<Color>,
    accent: Option<Color>,
    selection: Option<Color>,
    error: Option<Color>,
    warning: Option<Color>,
    keyword: Option<Color>,
    comment: Option<Color>,
    string: Option<Color>,
    number: Option<Color>,
    operator: Option<Color>,
}

/// #rgb・#rrggbb・#rrggbbaa の色
#[derive(Debug, PartialEq, Serialize)]
struct Color(String);

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let valid = text.strip_prefix('#').is_some_and(|hex| matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()));
        if valid {
            Ok(Self(text))
        } else {
            Err(D::Error::custom(tr!("色「{text}」は使えません。\"#2563eb\" の形で書いてください", "'{text}' is not a color. Write it like \"#2563eb\"")))
        }
    }
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Editor {
    vim: Option<bool>,
    #[serde(deserialize_with = "tab_size")]
    tab_size: Option<f64>,
    line_wrap: Option<bool>,
    auto_close: Option<bool>,
    completion: Option<bool>,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Console {
    auto_close: Option<bool>,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Plot {
    #[serde(deserialize_with = "digits")]
    digits: Option<f64>,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Startup {
    folder: Option<String>,
    path: Vec<String>,
    commands: Vec<String>,
}

fn in_range<'de, D: Deserializer<'de>>(deserializer: D, min: f64, max: f64) -> Result<Option<f64>, D::Error> {
    let value = f64::deserialize(deserializer)?;
    if (min..=max).contains(&value) {
        Ok(Some(value))
    } else {
        Err(D::Error::custom(tr!("{value} は使えません。{min} から {max} までの数で書いてください", "{value} is out of range. Use a number from {min} to {max}")))
    }
}

fn font_size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    in_range(deserializer, 8.0, 40.0)
}

fn zoom<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    in_range(deserializer, 0.5, 3.0)
}

fn tab_size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    whole_in_range(deserializer, 1.0, 8.0)
}

fn digits<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    whole_in_range(deserializer, 1.0, 8.0)
}

fn whole_in_range<'de, D: Deserializer<'de>>(deserializer: D, min: f64, max: f64) -> Result<Option<f64>, D::Error> {
    let value = in_range(deserializer, min, max)?;
    match value {
        Some(v) if v.fract() != 0.0 => Err(D::Error::custom(tr!("{v} は使えません。整数で書いてください", "{v} is not a whole number"))),
        _ => Ok(value),
    }
}

/// 設定ファイルの誤り。行と列は 1 から
#[derive(Debug, PartialEq, Serialize)]
pub struct SettingsError {
    message: String,
    line: usize,
    column: usize,
}

fn parse(text: &str) -> Result<Settings, SettingsError> {
    // メモ帳などが付ける BOM は除く
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    toml::from_str(text).map_err(|error| {
        let before = error.span().and_then(|span| text.get(..span.start)).unwrap_or("");
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        SettingsError {
            message: error.message().to_string(),
            line: before.matches('\n').count() + 1,
            column: before[line_start..].encode_utf16().count() + 1,
        }
    })
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().home_dir().map(|home| home.join(FILE_NAME)).map_err(|e| e.to_string())
}

#[derive(Debug, Serialize)]
pub struct LoadedSettings {
    path: String,
    // 誤りがあれば None（画面は前の設定のまま）
    settings: Option<Settings>,
    error: Option<SettingsError>,
}

/// 設定ファイルを読む。なければ、ひな形を作る
#[tauri::command]
pub fn load_settings(app: AppHandle) -> Result<LoadedSettings, String> {
    let path = settings_path(&app)?;
    let shown = path.display().to_string();
    let text = match std::fs::read(&path) {
        Ok(bytes) => modelab_lang::decode_text(&bytes).0,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let template = match lang::language() {
                Lang::Ja => TEMPLATE_JA,
                Lang::En => TEMPLATE_EN,
            };
            // create_new: 読んでから作るまでの間にできたファイルも、上書きしない
            let created = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).and_then(|mut file| std::io::Write::write_all(&mut file, template.as_bytes()));
            created.map_err(|e| tr!("設定ファイルを作れません「{shown}」: {e}", "Cannot create the settings file '{shown}': {e}"))?;
            template.to_string()
        }
        Err(e) => return Err(tr!("設定ファイルを読めません「{shown}」: {e}", "Cannot read the settings file '{shown}': {e}")),
    };
    Ok(match parse(&text) {
        Ok(settings) => LoadedSettings { path: shown, settings: Some(settings), error: None },
        Err(error) => LoadedSettings { path: shown, settings: None, error: Some(error) },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // ひな形の「# 項目 = 値」の行のコメントを外したもの
    fn uncommented(template: &str) -> String {
        template
            .lines()
            .map(|line| line.strip_prefix("# ").filter(|rest| rest.split_once(" = ").is_some_and(|(key, _)| key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))).unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn templates() {
        for template in [TEMPLATE_JA, TEMPLATE_EN] {
            // そのままなら、何も変えない
            assert_eq!(parse(template), Ok(Settings::default()));
            // コメントを外せば、どの項目も読める（すべての項目が載っている）
            let all = serde_json::to_string(&parse(&uncommented(template)).unwrap()).unwrap();
            assert!(!all.contains("null") && !all.contains("[]"), "{all}");
        }
        let (ja, en) = (parse(&uncommented(TEMPLATE_JA)), parse(&uncommented(TEMPLATE_EN)));
        assert_eq!(ja.unwrap().colors, en.unwrap().colors);
    }

    #[test]
    fn values() {
        let settings = parse("\u{feff}[appearance]\ntheme = \"dark\"\nfont_size = 15\n[startup]\npath = ['~/lib']\n").unwrap();
        assert_eq!(settings.appearance.theme, Some(Theme::Dark));
        assert_eq!(settings.appearance.font_size, Some(15.0));
        assert_eq!(settings.startup.path, ["~/lib"]);
    }

    #[test]
    fn errors_have_positions() {
        let at = |text: &str| parse(text).map_err(|e| (e.line, e.column)).unwrap_err();
        assert_eq!(at("[editor]\nvim = \"yes\"\n"), (2, 7));
        assert_eq!(at("[editor]\ntab_size = 20\n"), (2, 12));
        assert_eq!(at("[editor]\ntab_size = 2.5\n"), (2, 12));
        assert_eq!(at("[plot]\ndigits = 0\n"), (2, 10));
        assert_eq!(at("[editor]\nvimm = true\n"), (2, 1));
        assert_eq!(at("[colors.dark]\n# 色\naccent = \"red\"\n"), (3, 10));
        assert_eq!(at("[editor]\nvim = \n").0, 2);
    }
}
