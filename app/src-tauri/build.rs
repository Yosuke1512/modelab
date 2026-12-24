fn main() {
    // crt-static（.cargo/config.toml）のとき、Tauri はアプリのリンカーに「vcruntime は入れ込み、UCRT（Windows 10 以降に入っている
    // C ランタイムの本体）は OS のものを使う」と指示する。ただ、その指示の並びだと、LLVM のリンカー（WSL でのクロスビルドで使う
    // lld-link）は UCRT を丸ごと除いてしまい、数学関数（ceil、cos など）が見つからなくなる。そこで UCRT の取り込み用のライブラリ
    // （ucrt.lib）を、このパッケージのリンクにだけ入力として足す（MSVC のリンカーでも結果は同じ）。
    // ほかのパッケージ（modelab-lang のテストなど）は静的な UCRT を使うので、そちらに足すと同じ関数が 2 つになってリンクできない
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") && std::env::var("CARGO_CFG_TARGET_FEATURE").is_ok_and(|f| f.split(',').any(|f| f == "crt-static")) {
        println!("cargo:rustc-link-arg=ucrt.lib");
    }
    tauri_build::build()
}
