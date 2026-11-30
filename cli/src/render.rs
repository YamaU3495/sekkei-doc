//! `sekkei render`：シートをPNGにし、見た目チェックの結果を返す。
//! アプリと同じ描画コード（dist-render/render.js）を、ヘッドレスのEdge（またはChrome）で動かす。

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const RENDER_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist-render/render.js"));

/// 1枚の画像に入れるシートの大きさ（見出しを除く、px）。AIが読みやすい大きさにする
const TILE_W: f64 = 1400.0;
const TILE_H: f64 = 1000.0;
const HEADER_W: f64 = 40.0;
const HEADER_H: f64 = 20.0;

#[derive(Debug, Deserialize)]
struct CheckResult {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    height: f64,
    #[serde(default, rename = "colX")]
    col_x: Vec<f64>,
    #[serde(default, rename = "rowY")]
    row_y: Vec<f64>,
    #[serde(default)]
    issues: Vec<Value>,
}

#[derive(Debug, Serialize)]
pub struct Tile {
    pub file: PathBuf,
    /// この画像に写っているセルの範囲（"A1:AD40"）
    pub range: String,
}

#[derive(Debug, Serialize)]
pub struct SheetResult {
    pub sheet: String,
    pub width: f64,
    pub height: f64,
    pub tiles: Vec<Tile>,
    pub issues: Vec<Value>,
}

/// Edge か Chrome の場所を探す。SEKKEI_BROWSER で指定もできる
pub fn find_browser() -> Result<PathBuf> {
    if let Ok(p) = std::env::var("SEKKEI_BROWSER") {
        return Ok(PathBuf::from(p));
    }
    let mut candidates = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(var) {
            candidates.push(Path::new(&base).join(r"Microsoft\Edge\Application\msedge.exe"));
            candidates.push(Path::new(&base).join(r"Google\Chrome\Application\chrome.exe"));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("Microsoft Edge（または Google Chrome）が見つかりません。環境変数 SEKKEI_BROWSER にブラウザのパスを指定してください"))
}

struct Workspace {
    dir: PathBuf,
    browser: PathBuf,
}

impl Workspace {
    fn new() -> Result<Self> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
        let dir = std::env::temp_dir().join(format!("sekkei-render-{}-{nanos}", std::process::id()));
        // 既にあるフォルダは使わない（新しく作れたときだけ使う）
        std::fs::create_dir(&dir)?;
        Ok(Self { dir, browser: find_browser()? })
    }

    /// 設計書と指示を埋め込んだHTMLを書き、file:/// のURLを返す
    fn write_page(&self, name: &str, job: &Value) -> Result<String> {
        // </script> で途切れないようにする
        // < をすべて < にして、</script> や <!-- でスクリプトが途切れないようにする（JSONとしての意味は同じ）
        let job_js = serde_json::to_string(job)?.replace('<', "\\u003c");
        let html = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"></head><body><script>window.__SEKKEI__={job_js};</script><script>{RENDER_JS}</script></body></html>"
        );
        let path = self.dir.join(name);
        std::fs::write(&path, html)?;
        Ok(url::Url::from_file_path(&path).map_err(|_| anyhow!("URLに変換できません: {}", path.display()))?.to_string())
    }

    fn browser(&self) -> Command {
        let mut c = Command::new(&self.browser);
        c.args([
            "--headless=new",
            "--disable-gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--allow-file-access-from-files",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            "--default-background-color=FFFFFFFF",
            "--virtual-time-budget=10000",
        ]);
        c.arg(format!("--user-data-dir={}", self.dir.join("profile").display()));
        c.stdin(Stdio::null());
        c
    }

    fn check(&self, job: &Value) -> Result<CheckResult> {
        let url = self.write_page("check.html", job)?;
        let out = self.browser().arg("--dump-dom").arg(&url).stderr(Stdio::null()).output().context("ブラウザを起動できません")?;
        let dom = String::from_utf8_lossy(&out.stdout);
        let start = dom.find("<pre id=\"sekkei-result\">").ok_or_else(|| anyhow!("描画用ページの結果が取得できません（ブラウザの出力: {} バイト）", dom.len()))?;
        let body = &dom[start + "<pre id=\"sekkei-result\">".len()..];
        let body = &body[..body.find("</pre>").unwrap_or(body.len())];
        let text = html_unescape(body);
        Ok(serde_json::from_str(&text).context("見た目チェックの結果を読めません")?)
    }

    fn screenshot(&self, job: &Value, png: &Path, w: f64, h: f64) -> Result<()> {
        let url = self.write_page("tile.html", job)?;
        let status = self
            .browser()
            .arg(format!("--screenshot={}", png.display()))
            .arg(format!("--window-size={},{}", w.ceil() as u32, h.ceil() as u32))
            .arg(&url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("ブラウザを起動できません")?;
        if !status.success() || !png.is_file() {
            bail!("スクリーンショットを作れませんでした: {}", png.display());
        }
        Ok(())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn html_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// 区切りの位置（昇順）を、1区間が max を超えないようにまとめる。戻り値は (開始index, 終了index（含む）)
fn split_spans(edges: &[f64], max: f64) -> Vec<(usize, usize)> {
    let n = edges.len().saturating_sub(1);
    let mut out = Vec::new();
    let mut start = 0;
    while start < n {
        let mut end = start;
        while end + 1 < n && edges[end + 2] - edges[start] <= max {
            end += 1;
        }
        out.push((start, end));
        start = end + 1;
    }
    out
}

fn safe_file_name(s: &str) -> String {
    s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).collect()
}

/// 設計書の各シート（または指定のシート）を画像にする
pub fn render(file: &Path, sheet_filter: Option<&str>, out_dir: &Path, headers: bool) -> Result<Vec<SheetResult>> {
    let text = std::fs::read_to_string(file).with_context(|| format!("読み込めません: {}", file.display()))?;
    let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).context("JSONとして読めません（先に sekkei validate で確認してください）")?;
    let names: Vec<String> = doc["sheets"].as_array().map(|a| a.iter().filter_map(|s| s["name"].as_str().map(str::to_string)).collect()).unwrap_or_default();
    let targets: Vec<String> = match sheet_filter {
        Some(s) if names.iter().any(|n| n == s) => vec![s.to_string()],
        Some(s) => bail!("シート「{s}」がありません（あるのは {}）", names.join(", ")),
        None => names,
    };
    let abs = std::fs::canonicalize(file)?;
    let dir = abs.parent().unwrap_or(Path::new("."));
    let base_url = url::Url::from_directory_path(strip_verbatim(dir)).map_err(|_| anyhow!("URLに変換できません"))?.to_string();
    std::fs::create_dir_all(out_dir)?;
    // ブラウザは相対パスを別の場所基準で解釈するため、絶対パスにする
    let out_dir = &strip_verbatim(&std::fs::canonicalize(out_dir)?);
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();

    let ws = Workspace::new()?;
    let mut results = Vec::new();
    for name in targets {
        let check = ws.check(&json!({ "doc": doc, "sheet": name, "mode": "check", "baseUrl": base_url }))?;
        if let Some(e) = check.error {
            bail!(e);
        }
        let cols = split_spans(&check.col_x, TILE_W);
        let rows = split_spans(&check.row_y, TILE_H);
        let single = cols.len() <= 1 && rows.len() <= 1;
        let mut tiles = Vec::new();
        for (ri, &(r0, r1)) in rows.iter().enumerate() {
            for (ci, &(c0, c1)) in cols.iter().enumerate() {
                let (x, y) = (check.col_x[c0], check.row_y[r0]);
                let (mut w, mut h) = (check.col_x[c1 + 1] - x, check.row_y[r1 + 1] - y);
                // 右端・下端の罫線（境界線の位置に描く）が切れないよう 1px 広げる
                if c1 + 2 == check.col_x.len() {
                    w += 1.0;
                }
                if r1 + 2 == check.row_y.len() {
                    h += 1.0;
                }
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                let fname = if single {
                    format!("{}_{}.png", safe_file_name(&stem), safe_file_name(&name))
                } else {
                    format!("{}_{}_{}-{}.png", safe_file_name(&stem), safe_file_name(&name), ri + 1, ci + 1)
                };
                let png = out_dir.join(fname);
                let view = json!({ "x": x, "y": y, "w": w, "h": h });
                let job = json!({ "doc": doc, "sheet": name, "mode": "tile", "view": view, "headers": headers, "baseUrl": base_url });
                let (hw, hh) = if headers { (HEADER_W, HEADER_H) } else { (0.0, 0.0) };
                ws.screenshot(&job, &png, w + hw, h + hh)?;
                let range = format!(
                    "{}{}:{}{}",
                    sekkei_core::address::col_name(c0 as u32),
                    r0 + 1,
                    sekkei_core::address::col_name(c1 as u32),
                    r1 + 1
                );
                tiles.push(Tile { file: png, range });
            }
        }
        results.push(SheetResult { sheet: name, width: check.width, height: check.height, tiles, issues: check.issues });
    }
    Ok(results)
}

/// canonicalize が付ける \\?\ を外す（URLに変換するため）
fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn タイルの分け方() {
        assert_eq!(split_spans(&[0.0, 10.0, 20.0, 30.0], 25.0), vec![(0, 1), (2, 2)]);
        assert_eq!(split_spans(&[0.0, 50.0, 60.0], 25.0), vec![(0, 0), (1, 1)]);
        assert_eq!(split_spans(&[0.0], 25.0), vec![]);
    }
}
