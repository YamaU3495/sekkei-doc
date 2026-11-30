//! シートの中身を、AIが読みやすい短い文章にする（`sekkei show`）。
//! JSON全体を読まなくても、どの番地に何があり、どこが空欄かが分かる。

use crate::address::{Addr, Range, col_name};
use crate::format::{Sheet, Style};
use std::fmt::Write;

pub struct ShowOptions {
    /// 値のあるセルだけを出す
    pub values_only: bool,
    /// この範囲だけを出す
    pub range: Option<Range>,
    /// 書式の一覧も出す
    pub styles: bool,
}

fn style_summary(st: &Style) -> String {
    let mut p = Vec::new();
    if st.b == Some(true) {
        p.push("太字".to_string());
    }
    if st.strike == Some(true) {
        p.push("取り消し線".into());
    }
    if let Some(c) = &st.color {
        p.push(format!("文字色{c}"));
    }
    if let Some(c) = &st.bg {
        p.push(format!("背景{c}"));
    }
    if let Some(s) = st.size {
        p.push(format!("{s}pt"));
    }
    if let Some(a) = &st.align {
        p.push(a.clone());
    }
    if st.wrap == Some(true) {
        p.push("折り返し".into());
    }
    if st.border.is_some() {
        p.push("罫線".into());
    }
    if p.is_empty() { "書式なし".into() } else { p.join(" ") }
}

pub fn show_sheet(sheet: &Sheet, opt: &ShowOptions) -> String {
    let mut out = String::new();
    let merges: Vec<Range> = sheet.merges.iter().filter_map(|m| Range::parse(m)).collect();
    let mut entries: Vec<(Addr, String, Option<usize>, String)> = Vec::new();
    let (mut max_r, mut max_c) = (0u32, 0u32);
    for m in &merges {
        max_r = max_r.max(m.end.row);
        max_c = max_c.max(m.end.col);
    }
    for (k, c) in &sheet.cells {
        let Some(a) = Addr::parse(k) else { continue };
        max_r = max_r.max(a.row);
        max_c = max_c.max(a.col);
        if merges.iter().any(|m| m.contains(a) && m.start != a) {
            continue; // 結合で隠れるセルは出さない
        }
        if opt.values_only && !c.has_value() {
            continue;
        }
        if opt.range.is_some_and(|r| !r.contains(a)) {
            continue;
        }
        let place = merges.iter().find(|m| m.start == a).map(|m| m.to_string()).unwrap_or_else(|| a.to_string());
        let text = if c.has_value() { c.text().replace('\n', "⏎") } else { "（空欄）".into() };
        entries.push((a, place, c.style(), text));
    }
    entries.sort_by_key(|(a, ..)| (a.row, a.col));

    let w = sheet.col_width.unwrap_or(crate::format::DEFAULT_COL_WIDTH);
    let h = sheet.row_height.unwrap_or(crate::format::DEFAULT_ROW_HEIGHT);
    let _ = writeln!(
        out,
        "シート「{}」 使用範囲 A1:{}{}  既定の列幅 {w}px・行高 {h}px{}",
        sheet.name,
        col_name(max_c),
        max_r + 1,
        if sheet.gridlines == Some(false) { "  枠線なし" } else { "" }
    );
    if !sheet.col_widths.is_empty() {
        let _ = writeln!(out, "  列幅: {}", sheet.col_widths.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
    }
    if !sheet.row_heights.is_empty() {
        let _ = writeln!(out, "  行高: {}", sheet.row_heights.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
    }
    if opt.styles {
        for (i, st) in sheet.styles.iter().enumerate() {
            let _ = writeln!(out, "  書式{i}: {}", style_summary(st));
        }
    }
    let width = entries.iter().map(|(_, p, ..)| p.len()).max().unwrap_or(2);
    let mut last_row = None;
    for (a, place, s, text) in entries {
        if last_row.is_some_and(|r| r + 1 < a.row) {
            out.push_str("  …\n");
        }
        last_row = Some(a.row);
        let st = s.map(|s| format!("s{s}")).unwrap_or_default();
        let _ = writeln!(out, "  {place:<width$}  {st:<4} {text}");
    }
    for (i, im) in sheet.images.iter().enumerate() {
        let _ = writeln!(out, "  画像{i}: {} 位置 {} ({}, {}) 大きさ {}×{}px", im.src, im.anchor, im.dx, im.dy, im.w, im.h);
    }
    out
}
