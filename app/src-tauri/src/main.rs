// リリース版の Windows で、コンソールのウィンドウを出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    modelab_app_lib::run()
}
