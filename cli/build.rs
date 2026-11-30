// 画像出力用のスクリプト（dist-render/render.js）を sekkei.exe に取り込むための確認。
fn main() {
    let js = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../dist-render/render.js");
    println!("cargo:rerun-if-changed={}", js.display());
    if !js.exists() {
        panic!("dist-render/render.js がありません。先に `npm run build:render` を実行してください");
    }
}
