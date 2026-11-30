//! 設計書JSONの形式チェック。
//! AIが作ったJSONを、アプリで開く前・Excelに出力する前に検査する。

use crate::address::{Addr, Range, parse_col};
use crate::format::*;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    pub level: Level,
    /// 機械向けの種類（"merge-overlap" など）
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// 番地や項目の場所（"D3"、"styles[2].color" など）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    pub issues: Vec<Issue>,
}

impl Report {
    pub fn errors(&self) -> usize {
        self.issues.iter().filter(|i| i.level == Level::Error).count()
    }
    pub fn warnings(&self) -> usize {
        self.issues.iter().filter(|i| i.level == Level::Warning).count()
    }
    /// 0 = 問題なし / 1 = エラーあり / 2 = 警告のみ
    pub fn exit_code(&self) -> i32 {
        if self.errors() > 0 { 1 } else if self.warnings() > 0 { 2 } else { 0 }
    }
    fn push(&mut self, level: Level, code: &'static str, sheet: Option<&str>, at: Option<String>, message: String) {
        self.issues.push(Issue { level, code, sheet: sheet.map(str::to_string), at, message });
    }
    fn err(&mut self, code: &'static str, sheet: Option<&str>, at: Option<String>, message: String) {
        self.push(Level::Error, code, sheet, at, message);
    }
    fn warn(&mut self, code: &'static str, sheet: Option<&str>, at: Option<String>, message: String) {
        self.push(Level::Warning, code, sheet, at, message);
    }
}

/// ファイルを読み込んで検査する。画像の存在確認はファイルのあるフォルダを基準にする
pub fn validate_file(path: &Path) -> Report {
    let mut r = Report::default();
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            r.err("read", None, None, format!("ファイルを読み込めません: {e}"));
            return r;
        }
    };
    validate_str(&text, path.parent())
}

pub fn validate_str(text: &str, base_dir: Option<&Path>) -> Report {
    let mut r = Report::default();
    let raw: Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(e) => {
            r.err("json-syntax", None, Some(format!("{}行{}列", e.line(), e.column())), format!("JSONとして読めません: {e}"));
            return r;
        }
    };
    validate_value(&raw, base_dir)
}

pub fn validate_value(raw: &Value, base_dir: Option<&Path>) -> Report {
    let mut r = Report::default();
    let Some(obj) = raw.as_object() else {
        r.err("not-object", None, None, "最上位はオブジェクト（{ ... }）にしてください".into());
        return r;
    };
    match obj.get("format").and_then(Value::as_str) {
        None => {
            r.err("format-missing", None, Some("format".into()), format!("\"format\": \"{}\" がありません", crate::FORMAT_VERSION));
            return r;
        }
        Some(f) if !f.starts_with(crate::FORMAT_PREFIX) => {
            r.err("format-unknown", None, Some("format".into()), format!("format が \"{f}\" です。\"{}\" にしてください", crate::FORMAT_VERSION));
            return r;
        }
        Some(f) if f != crate::FORMAT_VERSION => {
            r.warn("format-version", None, Some("format".into()), format!("このツールは {} 用です（ファイルは {f}）", crate::FORMAT_VERSION));
        }
        _ => {}
    }

    unknown_keys(raw, &mut r);

    // 型として読めるか（場所付きでエラーを出す）
    let doc: Doc = match serde_path_to_error::deserialize(raw) {
        Ok(d) => d,
        Err(e) => {
            r.err("type", None, Some(e.path().to_string()), format!("型が正しくありません: {}", e.inner()));
            return r;
        }
    };
    check_doc(&doc, base_dir, &mut r);
    r
}

/// 知らないキーは警告にする（綴りの間違いを見つけるため）
fn unknown_keys(raw: &Value, r: &mut Report) {
    const TOP: &[&str] = &["format", "meta", "review", "sheets"];
    const REVIEW: &[&str] = &["status", "unsure", "baseline"];
    const SHEET: &[&str] = &["name", "colWidth", "rowHeight", "colWidths", "rowHeights", "hiddenCols", "hiddenRows", "gridlines", "cells", "styles", "merges", "images"];
    const CELL: &[&str] = &["v", "s"];
    const STYLE: &[&str] = &["b", "i", "u", "strike", "color", "bg", "size", "font", "align", "valign", "wrap", "border"];
    const BORDER: &[&str] = &["t", "b", "l", "r"];
    const SIDE: &[&str] = &["style", "color"];
    const IMAGE: &[&str] = &["src", "anchor", "dx", "dy", "w", "h"];

    fn check(v: &Value, allowed: &[&str], sheet: Option<&str>, at: &str, r: &mut Report) {
        if let Some(o) = v.as_object() {
            for k in o.keys() {
                if !allowed.contains(&k.as_str()) {
                    let place = if at.is_empty() { k.clone() } else { format!("{at}.{k}") };
                    r.warn("unknown-key", sheet, Some(place), format!("知らないキー \"{k}\" です（使えるのは {}）", allowed.join(", ")));
                }
            }
        }
    }

    check(raw, TOP, None, "", r);
    if let Some(rv) = raw.get("review") {
        check(rv, REVIEW, None, "review", r);
    }
    for sh in raw.get("sheets").and_then(Value::as_array).into_iter().flatten() {
        let name = sh.get("name").and_then(Value::as_str);
        check(sh, SHEET, name, "", r);
        for (addr, c) in sh.get("cells").and_then(Value::as_object).into_iter().flatten() {
            if c.is_object() {
                check(c, CELL, name, addr, r);
            }
        }
        for (i, st) in sh.get("styles").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let at = format!("styles[{i}]");
            check(st, STYLE, name, &at, r);
            if let Some(b) = st.get("border") {
                check(b, BORDER, name, &format!("{at}.border"), r);
                for side in ["t", "b", "l", "r"] {
                    if let Some(sv) = b.get(side).filter(|x| x.is_object()) {
                        check(sv, SIDE, name, &format!("{at}.border.{side}"), r);
                    }
                }
            }
        }
        for (i, im) in sh.get("images").and_then(Value::as_array).into_iter().flatten().enumerate() {
            check(im, IMAGE, name, &format!("images[{i}]"), r);
        }
    }
}

fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn check_doc(doc: &Doc, base_dir: Option<&Path>, r: &mut Report) {
    if doc.sheets.is_empty() {
        r.err("no-sheets", None, Some("sheets".into()), "シートが1枚もありません".into());
    }
    for (k, v) in &doc.meta {
        if v.is_object() || v.is_array() {
            r.warn("meta-nested", None, Some(format!("meta.{k}")), "meta の値は文字列・数値・真偽値にしてください（入れ子は表示できません）".into());
        }
    }

    let mut names = HashSet::new();
    for sh in &doc.sheets {
        check_sheet(sh, base_dir, r);
        if !names.insert(sh.name.as_str()) {
            r.err("sheet-duplicate", Some(&sh.name), None, format!("シート名「{}」が重複しています", sh.name));
        }
    }

    if let Some(rv) = &doc.review {
        if let Some(st) = &rv.status {
            if !REVIEW_STATUSES.contains(&st.as_str()) {
                r.warn("review-status", None, Some("review.status".into()), format!("状態「{st}」は使えません（{}）", REVIEW_STATUSES.join(" / ")));
            }
        }
        for key in rv.unsure.keys() {
            let ok = key.split_once('!').is_some_and(|(s, a)| names.contains(s) && Addr::parse(a).is_some());
            if !ok {
                r.warn("review-unsure", None, Some(format!("review.unsure.{key}")), "要確認の場所は「シート名!番地」で、実在するシートを指定してください".into());
            }
        }
        for s in rv.baseline.iter().flat_map(|b| b.keys()) {
            if !names.contains(s.as_str()) {
                r.warn("review-baseline", None, Some(format!("review.baseline.{s}")), format!("baseline のシート「{s}」がありません"));
            }
        }
    }
}

fn check_sheet(sh: &Sheet, base_dir: Option<&Path>, r: &mut Report) {
    let name = Some(sh.name.as_str());
    // Excelのシート名の制約
    if sh.name.is_empty() || sh.name.chars().count() > 31 || sh.name.contains(['[', ']', ':', '*', '?', '/', '\\']) {
        r.err("sheet-name", name, None, "シート名は1〜31文字で、[ ] : * ? / \\ を含めないでください（Excelの制約）".into());
    }
    for (label, v) in [("colWidth", sh.col_width), ("rowHeight", sh.row_height)] {
        if v.is_some_and(|x| !(x > 0.0 && x < 2000.0)) {
            r.err("size", name, Some(label.into()), format!("{label} は 0 より大きい値（px）にしてください"));
        }
    }
    for (c, w) in &sh.col_widths {
        if parse_col(c).is_none() {
            r.err("col-name", name, Some(format!("colWidths.{c}")), format!("列名「{c}」が正しくありません（\"A\"〜\"XFD\"）"));
        }
        if !(*w >= 0.0 && *w < 2000.0) {
            r.err("size", name, Some(format!("colWidths.{c}")), "列幅は 0 以上の値（px）にしてください".into());
        }
    }
    for (row, h) in &sh.row_heights {
        if crate::address::parse_row(row).is_none() {
            r.err("row-number", name, Some(format!("rowHeights.{row}")), format!("行番号「{row}」が正しくありません（\"1\" 始まり）"));
        }
        if !(*h >= 0.0 && *h < 2000.0) {
            r.err("size", name, Some(format!("rowHeights.{row}")), "行高は 0 以上の値（px）にしてください".into());
        }
    }
    for c in &sh.hidden_cols {
        if parse_col(c).is_none() {
            r.err("col-name", name, Some(format!("hiddenCols.{c}")), format!("列名「{c}」が正しくありません"));
        }
    }

    // 書式
    for (i, st) in sh.styles.iter().enumerate() {
        let at = |f: &str| Some(format!("styles[{i}].{f}"));
        for (f, c) in [("color", &st.color), ("bg", &st.bg)] {
            if let Some(c) = c.as_deref().filter(|c| !is_color(c)) {
                r.err("color", name, at(f), format!("色「{c}」は \"#RRGGBB\" の形で書いてください"));
            }
        }
        if let Some(a) = st.align.as_deref().filter(|a| !ALIGNS.contains(a)) {
            r.err("align", name, at("align"), format!("align「{a}」は使えません（{}）", ALIGNS.join(" / ")));
        }
        if let Some(a) = st.valign.as_deref().filter(|a| !VALIGNS.contains(a)) {
            r.err("valign", name, at("valign"), format!("valign「{a}」は使えません（{}）", VALIGNS.join(" / ")));
        }
        if st.size.is_some_and(|s| !(s >= 1.0 && s <= 409.0)) {
            r.err("font-size", name, at("size"), "文字の大きさは 1〜409（pt）にしてください".into());
        }
        if let Some(b) = &st.border {
            for (side, v) in [("t", &b.t), ("b", &b.b), ("l", &b.l), ("r", &b.r)] {
                let Some(v) = v else { continue };
                if !BORDER_STYLES.contains(&v.style()) {
                    r.err("border-style", name, at(&format!("border.{side}")), format!("罫線の種類「{}」は使えません（{}）", v.style(), BORDER_STYLES.join(" / ")));
                }
                if let Some(c) = v.color().filter(|c| !is_color(c)) {
                    r.err("color", name, at(&format!("border.{side}.color")), format!("色「{c}」は \"#RRGGBB\" の形で書いてください"));
                }
            }
        }
    }

    // セル
    for (a, cell) in &sh.cells {
        if Addr::parse(a).is_none() {
            r.err("address", name, Some(a.clone()), format!("番地「{a}」が正しくありません（\"A1\" の形。$ は付けない）"));
            continue;
        }
        if let Some(v) = cell.value().filter(|v| v.is_object() || v.is_array()) {
            let _ = v;
            r.err("cell-value", name, Some(a.clone()), "セルの値は文字列・数値・真偽値にしてください（書式を付けるときは {\"v\": 値, \"s\": 書式番号}）".into());
        }
        if let Some(s) = cell.style() {
            if s >= sh.styles.len() {
                let max = if sh.styles.is_empty() { "書式が定義されていません".to_string() } else { format!("0〜{}", sh.styles.len() - 1) };
                r.err("style-index", name, Some(a.clone()), format!("書式番号 {s} は範囲外です（{max}）"));
            }
        }
    }

    // 結合
    let mut ranges: Vec<(String, Range)> = Vec::new();
    for m in &sh.merges {
        let Some(rg) = Range::parse(m).filter(|_| m.contains(':')) else {
            r.err("merge-range", name, Some(m.clone()), format!("結合範囲「{m}」が正しくありません（\"D3:K3\" の形）"));
            continue;
        };
        if rg.is_single() {
            r.warn("merge-single", name, Some(m.clone()), "1セルだけの結合です".into());
            continue;
        }
        if let Some((other, _)) = ranges.iter().find(|(_, o)| o.intersects(&rg)) {
            r.err("merge-overlap", name, Some(m.clone()), format!("結合範囲が「{other}」と重なっています"));
        }
        ranges.push((m.clone(), rg));
    }
    for (a, cell) in &sh.cells {
        let Some(ad) = Addr::parse(a) else { continue };
        if !cell.has_value() {
            continue;
        }
        if let Some((m, rg)) = ranges.iter().find(|(_, rg)| rg.contains(ad) && rg.start != ad) {
            r.warn("merge-hidden-value", name, Some(a.clone()), format!("結合範囲「{m}」に隠れて表示されません（値は左上の {} に書いてください）", rg.start));
        }
    }

    // 画像
    for (i, im) in sh.images.iter().enumerate() {
        let at = Some(format!("images[{i}]"));
        if Addr::parse(&im.anchor).is_none() {
            r.err("image-anchor", name, at.clone(), format!("画像の位置「{}」が正しくありません（\"B10\" の形）", im.anchor));
        }
        if !(im.w > 0.0 && im.h > 0.0) {
            r.err("image-size", name, at.clone(), "画像の w と h は 0 より大きい値（px）にしてください".into());
        }
        if !crate::paths::is_safe_rel(&im.src) {
            r.err("image-src", name, at.clone(), format!("画像のパス「{}」は、JSONファイルからの「/」区切りの相対パスにしてください（ドライブ名・先頭の / や \\・..・: は使えません）", im.src));
        } else if let Some(dir) = base_dir {
            match crate::paths::resolve_asset(dir, &im.src) {
                None => r.err("image-src", name, at.clone(), format!("画像のパス「{}」が、JSONのフォルダの外を指しています", im.src)),
                Some(p) if !p.is_file() => r.err("image-missing", name, at.clone(), format!("画像ファイル「{}」が見つかりません", im.src)),
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(json: &str) -> Vec<&'static str> {
        validate_str(json, None).issues.into_iter().map(|i| i.code).collect()
    }

    #[test]
    fn 正しい例は問題なし() {
        let r = validate_str(
            r##"{"format":"sekkei-doc/1","meta":{"画面ID":"SCR-001"},"review":{"status":"未確認","unsure":{"表紙!D3":"理由"}},
               "sheets":[{"name":"表紙","colWidth":20,"cells":{"A1":"題名","D3":{"v":"SCR-001","s":1},"D4":{"s":1}},
               "styles":[{},{"b":true,"bg":"#FFF2CC","border":{"t":"thin","b":{"style":"thin","color":"#808080"}}}],
               "merges":["D3:K3"]}]}"##,
            None,
        );
        assert_eq!(r.issues, vec![], "{:#?}", r.issues);
        assert_eq!(r.exit_code(), 0);
    }

    #[test]
    fn 壊れた例を見つける() {
        let c = codes(
            r##"{"format":"sekkei-doc/1","sheets":[{"name":"表紙","colwidth":20,
               "cells":{"A1":{"v":"x","s":5},"$B$2":"y","E3":"隠れる"},
               "styles":[{"color":"red","align":"centre"}],
               "merges":["D3:K3","F3:G4","A1"],
               "images":[{"src":"../x.png","anchor":"B0","w":0,"h":10},{"src":"\\Windows\\win.ini","anchor":"B1","w":1,"h":1},{"src":"C:secret.txt","anchor":"B1","w":1,"h":1}]}]}"##,
        );
        for want in ["unknown-key", "style-index", "address", "color", "align", "merge-overlap", "merge-range", "merge-hidden-value", "image-anchor", "image-size", "image-src"] {
            assert!(c.contains(&want), "{want} が見つからない: {c:?}");
        }
        assert_eq!(c.iter().filter(|x| **x == "image-src").count(), 3, "..・ルートからのパス・ドライブ名付きのパスをすべて拒む");
    }

    #[test]
    fn 形式の識別子と構文() {
        assert_eq!(codes("{"), vec!["json-syntax"]);
        assert_eq!(codes(r##"{"sheets":[]}"##), vec!["format-missing"]);
        assert_eq!(codes(r##"{"format":"x/1","sheets":[]}"##), vec!["format-unknown"]);
        assert_eq!(codes(r##"{"format":"sekkei-doc/1","sheets":"x"}"##), vec!["type"]);
    }

    #[test]
    fn 終了コード() {
        let warn = validate_str(r##"{"format":"sekkei-doc/1","sheets":[{"name":"a","merges":["A1:A1"]}]}"##, None);
        assert_eq!(warn.exit_code(), 2);
        let err = validate_str(r##"{"format":"sekkei-doc/1","sheets":[]}"##, None);
        assert_eq!(err.exit_code(), 1);
    }
}
