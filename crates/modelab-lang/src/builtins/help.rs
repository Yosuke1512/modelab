// help・doc・lookfor。説明は crate::help（組み込み関数は help/ja.txt、自分で書いた関数はファイルの先頭のコメント）。

use super::{Builtin, arity, none, texts};
use crate::error::{Result, bail};
use crate::help;
use crate::interp::Interp;
use crate::value::Value;
use crate::tr;

pub(super) const TABLE: &[(&str, Builtin)] = &[("help", help_), ("doc", help_), ("lookfor", lookfor)];

// help、help 名前。自分で書いた関数（.m）があれば、組み込み関数より優先する（名前の探し方と同じ）
fn help_(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("help", &args, 0, 1)?;
    let names = texts("help", &args)?;
    let Some(name) = names.first() else {
        interp.print(help::index_text());
        return none();
    };
    let name = name.trim().trim_end_matches(".m");
    if let Some(text) = interp.user_file_text(name) {
        match help::file_help(&text) {
            Some(body) => interp.print(body),
            None => interp.print(tr!("{name} には説明のコメントがありません（function の行のすぐ後に % で書くと、help で出ます）。\n", "{name} has no help comments (comments with % right after the function line are shown by help).\n")),
        }
        return none();
    }
    match help::lookup(name) {
        Some(entry) => interp.print(help::entry_text(entry)),
        None => bail!("「{name}」の説明はありません。「help」で関数の一覧、「lookfor 言葉」で探せます。", "No help for '{name}'. Type help for a list of functions, or lookfor word to search."),
    }
    none()
}

// lookfor 言葉
fn lookfor(interp: &mut Interp, args: Vec<Value>, _: usize) -> Result<Vec<Value>> {
    arity("lookfor", &args, 1, 1)?;
    let keyword = texts("lookfor", &args)?.remove(0);
    interp.print(help::search_text(&keyword));
    none()
}
