// リリースビルドで余分なコンソール窓を出さない（削除しないこと）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    sekkei_editor_lib::run()
}
