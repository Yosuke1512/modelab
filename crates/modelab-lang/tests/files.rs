// ファイルの入出力のテスト（フェーズ 1 の段階 4）。MAT ファイルは SciPy で作った資料（tests/fixtures）でも確かめる。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use modelab_lang::{Interp, Output};

fn text(output: &[Output]) -> String {
    output
        .iter()
        .map(|o| match o {
            Output::Text(t) | Output::Warning(t) => t.as_str(),
            Output::Clear => "",
        })
        .collect()
}

fn run(interp: &mut Interp, src: &str) -> String {
    let outcome = interp.eval(src);
    assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
    text(&outcome.output)
}

fn holds(interp: &mut Interp, src: &str) {
    assert_eq!(run(interp, &format!("{src};\ndisp(all(all(ans)))")), "   1\n", "{src}");
}

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("modelab-files-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn interp_in(dir: &PathBuf) -> Interp {
    let mut interp = Interp::new();
    interp.set_cwd(dir).unwrap();
    interp
}

fn fixtures() -> Interp {
    interp_in(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"))
}

#[test]
fn reads_scipy_mat_files() {
    for file in ["scipy_v5.mat", "scipy_v5_compressed.mat"] {
        let mut interp = fixtures();
        let output = run(&mut interp, &format!("load {file}"));
        // 構造体の配列とセル配列は飛ばして知らせる
        assert!(output.contains("構造体の配列の変数「sa」は読めない"), "{file}: {output}");
        assert!(output.contains("セル配列の変数「c」は読めない"), "{file}: {output}");
        // 1×1 の構造体は読むだけの構造体、num・den・Ts を持つ構造体は伝達関数として読む
        holds(&mut interp, "s.a == 1 && strcmp(s.b, 'x') && isequal(s.inner.v, [1 2])");
        holds(&mut interp, "strcmp(class(G), 'tf') && isequal(G.num, [1 3]) && isequal(G.den, [1 2 1]) && isct(G)");
        holds(&mut interp, "isequal(A, [1 2 3; 4 5.5 -6])");
        holds(&mut interp, "isequal(z, [1+2i, 3-4i])");
        holds(&mut interp, "islogical(flags) && isequal(flags, [true false true])");
        holds(&mut interp, "ischar(name) && strcmp(name, 'モデル lab')");
        holds(&mut interp, "isequal(counts, [1 2 300]) && isequal(class(counts), 'double')");
        holds(&mut interp, "small == 7");
        holds(&mut interp, "isempty(e)");
        holds(&mut interp, "isequal(column, [1; 2; 3])");
    }
}

#[test]
fn save_and_load() {
    let dir = temp_dir();
    let mut interp = interp_in(&dir);
    run(&mut interp, "A = magic(3); z = [1+2i 3]; msg = 'こんにちは'; ok = true; f = @sin;");
    // 関数ハンドルは保存できないので飛ばす
    assert!(run(&mut interp, "save data").contains("function_handle の変数「f」は保存できない"));
    assert!(dir.join("data.mat").exists());
    run(&mut interp, "clear; load data");
    holds(&mut interp, "isequal(A, magic(3)) && isequal(z, [1+2i 3]) && strcmp(msg, 'こんにちは') && islogical(ok)");
    // 選んだ変数だけを保存・読み込み、-append で足す
    run(&mut interp, "clear; x = 1; y = 2; save('part.mat', 'x'); y2 = 5; save part.mat y2 -append; clear");
    run(&mut interp, "load part.mat y2");
    holds(&mut interp, "y2 == 5 && ~exist('x')");
    run(&mut interp, "load part.mat");
    holds(&mut interp, "x == 1");
    // 引数なしは matlab.mat
    run(&mut interp, "clear; w = 42; save; clear; load");
    holds(&mut interp, "w == 42");
    holds(&mut interp, "exist('matlab.mat') == 2");
    // 伝達関数は伝達関数に戻る
    run(&mut interp, "clear; G = tf([1 3], [1 2 1]); D = tf(0.5, [1 -0.5], 0.1); save sys G D; clear; load sys");
    holds(&mut interp, "isequal(G, tf([1 3], [1 2 1])) && isequal(D, tf(0.5, [1 -0.5], 0.1))");
    let error = interp.eval("load nothing.mat").error.unwrap();
    assert!(error.message.contains("ありません"));
    assert!(interp.eval("S = load('part.mat')").error.unwrap().message.contains("構造体"));
}

#[test]
fn text_tables() {
    let dir = temp_dir();
    std::fs::write(dir.join("data.csv"), "time,value\n0,1.5\n1,2.5\n2,\n").unwrap();
    std::fs::write(dir.join("grid.txt"), "1 2 3\n4 5 6\n").unwrap();
    let mut interp = interp_in(&dir);
    holds(&mut interp, "M = readmatrix('data.csv'); isequal(size(M), [3 2]) && M(2, 2) == 2.5 && isnan(M(3, 2))");
    // MAT でないファイルの load は、ファイル名の変数に読む
    run(&mut interp, "load grid.txt");
    holds(&mut interp, "isequal(grid, [1 2 3; 4 5 6])");
    // 書いて読み戻す（f64 を損なわない）
    run(&mut interp, "B = [pi 1/3; -1e-7 6.02e23]; writematrix(B, 'b.csv');");
    holds(&mut interp, "isequal(readmatrix('b.csv'), B)");
    run(&mut interp, "writematrix([1 2; 3 4], 't.txt', 'Delimiter', 'tab');");
    assert_eq!(std::fs::read_to_string(dir.join("t.txt")).unwrap(), "1\t2\n3\t4\n");
    run(&mut interp, "writematrix([1+2i, 3], 'c.csv');");
    assert_eq!(std::fs::read_to_string(dir.join("c.csv")).unwrap(), "1+2i,3+0i\n");
    // 古い名前の関数
    run(&mut interp, "csvwrite('old.csv', [1 2 3; 4 5 6]);");
    holds(&mut interp, "isequal(csvread('old.csv'), [1 2 3; 4 5 6]) && isequal(csvread('old.csv', 1, 1), [5 6])");
    run(&mut interp, "dlmwrite('d.txt', [7 8], ';');");
    holds(&mut interp, "isequal(dlmread('d.txt', ';'), [7 8])");
    holds(&mut interp, "M = readmatrix('data.csv', 'NumHeaderLines', 2); isequal(size(M), [2 2])");
}

#[test]
fn file_ids() {
    let dir = temp_dir();
    let mut interp = interp_in(&dir);
    run(&mut interp, "fid = fopen('out.txt', 'w'); fprintf(fid, '%d: %.2f\\n', [1 2; 0.5 0.25]); fclose(fid);");
    assert_eq!(std::fs::read_to_string(dir.join("out.txt")).unwrap(), "1: 0.50\n2: 0.25\n");
    run(&mut interp, "fid = fopen('out.txt', 'a'); fprintf(fid, 'end\\n'); fclose(fid);");
    let src = "fid = fopen('out.txt'); n = 0; while ~feof(fid), line = fgetl(fid); n = n + 1; end; fclose(fid); disp(n); disp(line)";
    assert_eq!(run(&mut interp, src), "     3\nend\n");
    holds(&mut interp, "fopen('missing.txt') == -1");
    assert!(interp.eval("fprintf(99, 'x')").error.unwrap().message.contains("開いていません"));
}

// SciPy で読めるかを確かめるために、MAT ファイルを書く（validation/mat/check_written.py で読む）。
// MODELAB_MAT_OUT=<フォルダ> cargo test -p modelab-lang --test files -- --ignored writes_mat_for_scipy
#[test]
#[ignore]
fn writes_mat_for_scipy() {
    let dir = PathBuf::from(std::env::var("MODELAB_MAT_OUT").expect("MODELAB_MAT_OUT に書き出すフォルダを指定してください"));
    let mut interp = interp_in(&dir);
    run(&mut interp, "A = [1 2 3; 4 5.5 -6]; z = [1+2i, 3-4i]; flags = [true false true]; name = 'モデル lab'; e = []; save modelab_v5.mat A z flags name e");
    run(&mut interp, "G = tf([1 3], [1 2 1]); D = tf(0.5, [1 -0.5], 0.1); save modelab_v5.mat G D -append");
    // 構造体は MAT ファイルから読んだものを使う（言語の中では作れない）
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scipy_v5.mat");
    run(&mut interp, &format!("load('{}', 's'); S = s; save modelab_v5.mat S -append", fixture.display()));
}

#[test]
fn open_and_edit() {
    let dir = temp_dir();
    std::fs::write(dir.join("loop.mld"), "{}").unwrap();
    std::fs::write(dir.join("run.m"), "x = 1;").unwrap();
    std::fs::write(dir.join("data.csv"), "1,2").unwrap();
    let mut interp = interp_in(&dir);
    // 開くファイルは、実行の結果で画面に渡す（拡張子を省くと .m、.mld の順に探す）
    let outcome = interp.eval("open loop.mld; open('run'); open loop");
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    let names: Vec<String> = outcome.open.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["loop.mld", "run.m", "loop.mld"]);
    assert!(outcome.open.iter().all(|p| p.is_absolute()));
    assert!(interp.eval("x = 1;").open.is_empty());
    assert!(interp.eval("open none.mld").error.unwrap().message.contains("ありません"));
    assert!(interp.eval("open data.csv").error.unwrap().message.contains("スクリプト（.m）と図（.mld）"));
    // edit はなければ空のファイルを作る
    let outcome = interp.eval("edit newscript");
    assert!(outcome.error.is_none());
    assert_eq!(std::fs::read_to_string(dir.join("newscript.m")).unwrap(), "");
    assert_eq!(outcome.open.len(), 1);
}

// cd は Linux のシェルと同じ（引数なしでホームへ、cd - で前にいたフォルダへ、リンクはたどらない）。値を受けるときは MATLAB と同じ
#[test]
fn cd_like_the_shell() {
    let base = std::env::temp_dir().join(format!("modelab-cd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("a").join("b")).unwrap();
    let mut interp = Interp::new();
    interp.set_cwd(&base).unwrap();
    let text = |interp: &mut Interp, src: &str| -> String {
        let outcome = interp.eval(src);
        assert!(outcome.error.is_none(), "{src}: {:?}", outcome.error);
        outcome.output.iter().map(|o| match o { Output::Text(t) | Output::Warning(t) => t.clone(), Output::Clear => String::new() }).collect()
    };
    // cd フォルダ、cd ..（何も表示しない）
    assert_eq!(text(&mut interp, "cd a/b"), "");
    assert_eq!(interp.cwd(), base.join("a").join("b"));
    assert_eq!(text(&mut interp, "cd ../.."), "");
    assert_eq!(interp.cwd(), base);
    // cd - は前にいたフォルダへ戻り、移った先を表示する。もう一度で元に戻る
    text(&mut interp, "cd a");
    assert_eq!(text(&mut interp, "cd -"), format!("{}\n", base.display()));
    assert_eq!(text(&mut interp, "cd -"), format!("{}\n", base.join("a").display()));
    // p = cd は今のフォルダ（変えない）、old = cd(フォルダ) は移る前のフォルダ
    text(&mut interp, "p = cd;");
    assert_eq!(interp.cwd(), base.join("a"));
    text(&mut interp, &format!("old = cd('{}');", base.display()));
    assert_eq!(text(&mut interp, "disp(strcmp(p, old))"), "   1\n");
    // ない・フォルダでないところには移らない
    assert!(interp.eval("cd nosuchfolder").error.unwrap().message.contains("ありません"));
    assert_eq!(interp.cwd(), base);
    // cd だけならホームのフォルダへ（HOME か USERPROFILE）
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).filter(|h| h.is_dir()) {
        text(&mut interp, "cd");
        assert_eq!(interp.cwd(), home);
        text(&mut interp, "cd -");
        assert_eq!(interp.cwd(), base);
    }
    // リンクのフォルダに入って cd .. すると、リンクの親に戻る（リンク先の親ではない）
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.join("a").join("b"), base.join("link")).unwrap();
        text(&mut interp, "cd link");
        assert_eq!(interp.cwd(), base.join("link"));
        text(&mut interp, "cd ..");
        assert_eq!(interp.cwd(), base);
    }
    std::fs::remove_dir_all(&base).unwrap();
}

// コンソールの Tab のパスの補完（Linux のシェルと同じく、フォルダには / を付け、「.」で始まる名前は「.」を打ったときだけ）
#[test]
fn path_completions() {
    let base = std::env::temp_dir().join(format!("modelab-complete-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for dir in ["Documents", "Downloads", "sub"] {
        std::fs::create_dir_all(base.join(dir)).unwrap();
    }
    for file in ["data.csv", ".hidden", "sub/inner.m"] {
        std::fs::write(base.join(file), "").unwrap();
    }
    let mut interp = Interp::new();
    interp.set_cwd(&base).unwrap();
    assert_eq!(interp.path_completions("", false), ["Documents/", "Downloads/", "data.csv", "sub/"]);
    assert_eq!(interp.path_completions("Do", true), ["Documents/", "Downloads/"]);
    assert_eq!(interp.path_completions("da", false), ["data.csv"]);
    assert!(interp.path_completions("da", true).is_empty());
    assert_eq!(interp.path_completions("sub/in", false), ["sub/inner.m"]);
    assert_eq!(interp.path_completions(".h", false), [".hidden"]);
    assert_eq!(interp.path_completions("~", true), ["~/"]);
    interp.set_cwd(base.join("sub")).unwrap();
    assert_eq!(interp.path_completions("../Doc", true), ["../Documents/"]);
    // Windows では \ も区切り。フォルダの後ろにも \ を付ける
    if cfg!(windows) {
        assert_eq!(interp.path_completions("..\\Doc", true), ["..\\Documents\\"]);
    }
    assert!(interp.path_completions("nosuch/x", false).is_empty());
    std::fs::remove_dir_all(&base).unwrap();
}

// mv のテスト用のフォルダ。中身は「名前」（フォルダ）か「名前=中身」
fn mv_dir(entries: &[&str]) -> (PathBuf, Interp) {
    let dir = std::fs::canonicalize(temp_dir()).unwrap();
    for entry in entries {
        match entry.split_once('=') {
            Some((name, text)) => std::fs::write(dir.join(name), text).unwrap(),
            None => std::fs::create_dir_all(dir.join(entry)).unwrap(),
        }
    }
    let interp = interp_in(&dir);
    (dir, interp)
}

fn mv_error(interp: &mut Interp, src: &str) -> String {
    interp.eval(src).error.unwrap_or_else(|| panic!("{src} がエラーにならない")).message.clone()
}

fn tree(dir: &std::path::Path) -> Vec<String> {
    fn walk(dir: &std::path::Path, prefix: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()) {
            let name = format!("{prefix}{}", e.file_name().to_string_lossy());
            if e.file_type().unwrap().is_dir() {
                out.push(format!("{name}/"));
                walk(&e.path(), &format!("{name}/"), out);
            } else {
                out.push(format!("{name}={}", std::fs::read_to_string(e.path()).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out.sort();
    out
}

#[test]
fn mv_moves_and_renames() {
    let (dir, mut i) = mv_dir(&["a.csv=1", "b.csv=2", "c d.txt=3", "sub", "x=9"]);
    assert_eq!(run(&mut i, "mv a.csv z.csv"), "");
    assert_eq!(run(&mut i, "mv -v *.csv \"c d.txt\" sub"), "'b.csv' -> 'sub/b.csv' に移しました\n'z.csv' -> 'sub/z.csv' に移しました\n'c d.txt' -> 'sub/c d.txt' に移しました\n");
    assert_eq!(tree(&dir), ["sub/", "sub/b.csv=2", "sub/c d.txt=3", "sub/z.csv=1", "x=9"]);
    // 上のフォルダへ。変数の名前、-t、上書き
    run(&mut i, "cd sub; f = 'z.csv'; mv(f, '..'); mv -t .. b.csv; mv 'c d.txt' ../x");
    assert_eq!(tree(&dir), ["b.csv=2", "sub/", "x=3", "z.csv=1"]);
    // 現在のフォルダを移すと、付いていく。移したものは画面に知らせる
    let outcome = i.eval("mv ../sub ../new; mv ../* .");
    assert_eq!(i.cwd(), dir.join("new"));
    assert_eq!(outcome.moved[0], (dir.join("sub"), dir.join("new")));
    assert_eq!(outcome.moved.len(), 4);
    assert!(outcome.error.unwrap().message.contains("その中の './new' には移せません"));
    // * は式ではなくパターン
    run(&mut i, "mv * ..");
    assert_eq!(tree(&dir), ["b.csv=2", "new/", "x=3", "z.csv=1"]);
}

#[test]
fn mv_overwrites_like_linux() {
    let (dir, mut i) = mv_dir(&["a=1", "b=2"]);
    assert!(run(&mut i, "mv -n a b").contains("移しませんでした"));
    assert!(run(&mut i, "mv -i a b").contains("聞けません"));
    assert_eq!(tree(&dir), ["a=1", "b=2"]);
    // 最後の -f・-i・-n が効く
    run(&mut i, "mv -nf a b");
    assert_eq!(tree(&dir), ["b=1"]);
    let (dir, mut i) = mv_dir(&["a=1", "b=2", "c=3"]);
    run(&mut i, "mv -b a b; mv --backup=numbered c b");
    assert_eq!(tree(&dir), ["b.~1~=1", "b=3", "b~=2"]);
    // -u は、元が新しいときだけ
    let (dir, mut i) = mv_dir(&["old=1", "new=2"]);
    std::fs::File::options().write(true).open(dir.join("old")).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
    assert_eq!(run(&mut i, "mv -u old new"), "");
    assert_eq!(tree(&dir), ["new=2", "old=1"]);
    run(&mut i, "mv -u new old");
    assert_eq!(tree(&dir), ["old=2"]);
}

#[test]
fn mv_errors() {
    let (dir, mut i) = mv_dir(&["d/a", "d/a/x=1", "a", "f=2", "p", "q", "p/s=3", "q/s=4"]);
    let before = tree(&dir);
    for (src, message) in [
        ("mv", "移すファイル"),
        ("mv f", "'f' の移す先"),
        ("mv zz d", "'zz' を調べられません"),
        ("mv *.none d", "'*.none' を調べられません"),
        ("mv f f", "同じファイル"),
        ("mv f .", "同じファイル"),
        ("mv f no/", "フォルダではありません"),
        ("mv f/ g", "フォルダではありません"),
        ("mv f no/x", "そのような"),
        ("mv f a no", "移す先 'no'"),
        ("mv a d", "空ではありません"),
        ("mv -T f a", "フォルダでない 'f'"),
        ("mv -T a f", "フォルダ 'a'"),
        ("mv d d/a", "その中の"),
        ("mv . d", "使用中"),
        ("mv -q f g", "'-q'"),
        ("mv --foo f g", "'--foo'"),
        ("mv -bn f g", "同時に"),
        ("mv -T f a g", "余分な引数"),
    ] {
        let got = mv_error(&mut i, src);
        assert!(got.contains(message), "{src}: {got}");
        assert_eq!(tree(&dir), before, "{src}");
    }
    // 1 つが失敗しても、残りは移す。同じ名前のものを続けて移しても、上書きしない
    assert!(mv_error(&mut i, "mv p/s zz q/s a").contains("移したばかりの 'a/s'"));
    assert_eq!(tree(&dir), ["a/", "a/s=3", "d/", "d/a/", "d/a/x=1", "f=2", "p/", "q/", "q/s=4"]);
}
