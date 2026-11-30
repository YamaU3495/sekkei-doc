//! 設計書JSON → Excel（.xlsx）の出力。値・書式・結合・列幅・行高・画像を写す。
//! 既定フォントは游ゴシック 11pt（列幅の換算もそれに合わせる）。

use crate::address::{Addr, Range, col_name, parse_col};
use crate::format::*;
use serde_json::Value;
use std::path::Path;
use umya_spreadsheet as umya;

const MDW: f64 = 8.0; // 游ゴシック 11pt の数字1文字の幅（px）
const EMU_PER_PX: f64 = 9525.0;

fn px_to_width(px: f64) -> f64 {
    // Excelの列幅（文字数）。px = trunc((256*w + trunc(128/mdw))/256*mdw) の逆
    ((px / MDW) * 256.0).round() / 256.0
}

fn argb(hex: &str) -> String {
    format!("FF{}", hex.trim_start_matches('#').to_uppercase())
}

fn apply_font_fill_align(style: &mut umya::Style, st: &Style) {
    let font = style.font_mut();
    font.set_name("游ゴシック");
    font.set_size(st.size.unwrap_or(11.0));
    if st.b == Some(true) {
        font.set_bold(true);
    }
    if st.i == Some(true) {
        font.set_italic(true);
    }
    if st.u == Some(true) {
        font.set_underline("single");
    }
    if st.strike == Some(true) {
        font.set_strikethrough(true);
    }
    if let Some(c) = &st.color {
        font.color_mut().set_argb_str(argb(c));
    }
    if let Some(f) = &st.font {
        style.font_mut().set_name(f.clone());
    }
    if let Some(bg) = &st.bg {
        style.set_background_color_solid(argb(bg));
    }
    if st.align.is_some() || st.valign.is_some() || st.wrap == Some(true) {
        let a = style.alignment_mut();
        match st.align.as_deref() {
            Some("left") => a.set_horizontal(umya::HorizontalAlignmentValues::Left),
            Some("center") => a.set_horizontal(umya::HorizontalAlignmentValues::Center),
            Some("right") => a.set_horizontal(umya::HorizontalAlignmentValues::Right),
            _ => {}
        }
        match st.valign.as_deref() {
            Some("top") => a.set_vertical(umya::VerticalAlignmentValues::Top),
            Some("middle") => a.set_vertical(umya::VerticalAlignmentValues::Center),
            _ => {}
        }
        if st.wrap == Some(true) {
            a.set_wrap_text(true);
        }
    }
}

fn set_side(b: &mut umya::Border, side: &BorderSide) {
    b.set_border_style(side.style());
    if let Some(c) = side.color() {
        let mut color = umya::Color::default();
        color.set_argb_str(argb(c));
        b.set_color(color);
    }
}

pub fn export(doc: &Doc, json_dir: &Path, out: &Path) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    let mut book = umya::new_file();
    for (i, s) in doc.sheets.iter().enumerate() {
        if i == 0 {
            book.sheet_collection_mut()[0].set_name(s.name.clone());
        } else {
            book.new_sheet(s.name.clone()).map_err(|e| format!("シート「{}」を作れません: {e:?}", s.name))?;
        }
    }
    for s in &doc.sheets {
        let ws = book.sheet_by_name_mut(&s.name).map_err(|e| format!("{e:?}"))?;

        // 使われている範囲（列幅を設定する列の数を決めるため）
        let mut max_c = 0u32;
        let mut max_r = 0u32;
        for k in s.cells.keys() {
            if let Some(a) = Addr::parse(k) {
                max_c = max_c.max(a.col);
                max_r = max_r.max(a.row);
            }
        }
        let merges: Vec<Range> = s.merges.iter().filter_map(|m| Range::parse(m)).collect();
        for m in &merges {
            max_c = max_c.max(m.end.col);
            max_r = max_r.max(m.end.row);
        }

        // 列幅・行高
        let cw = s.col_width.unwrap_or(DEFAULT_COL_WIDTH);
        let rh = s.row_height.unwrap_or(DEFAULT_ROW_HEIGHT);
        ws.sheet_format_properties_mut().set_default_column_width(px_to_width(cw));
        ws.sheet_format_properties_mut().set_default_row_height(rh * 0.75);
        ws.sheet_format_properties_mut().set_custom_height(true);
        for c in 0..=max_c.max(s.col_widths.keys().filter_map(|k| parse_col(k)).max().unwrap_or(0)) {
            let px = s.col_width_px(c);
            ws.column_dimension_mut(&col_name(c)).set_width(px_to_width(px));
        }
        for c in &s.hidden_cols {
            ws.column_dimension_mut(c).set_hidden(true);
        }
        for r in 0..=max_r {
            let px = s.row_height_px(r);
            ws.row_dimension_mut(r + 1).set_height(px * 0.75).set_custom_height(true);
        }
        for r in &s.hidden_rows {
            ws.row_dimension_mut(*r).set_hidden(true);
        }
        if s.gridlines == Some(false) {
            let views = ws.sheet_views_mut().sheet_view_list_mut();
            if views.is_empty() {
                views.push(umya::SheetView::default());
            }
            views[0].set_show_grid_lines(false);
        }

        // 値と書式
        for (k, cell) in &s.cells {
            let Some(a) = Addr::parse(k) else { continue };
            let coord = (a.col + 1, a.row + 1);
            match cell.value() {
                Some(Value::String(t)) if !t.is_empty() => {
                    ws.cell_mut(coord).set_value_string(t.clone());
                }
                Some(Value::Number(n)) => {
                    ws.cell_mut(coord).set_value_number(n.as_f64().unwrap_or(0.0));
                }
                Some(Value::Bool(b)) => {
                    ws.cell_mut(coord).set_value_bool(*b);
                }
                _ => {}
            }
            let st = cell.style().and_then(|i| s.styles.get(i)).cloned().unwrap_or_default();
            let merge = merges.iter().find(|m| m.start == a).copied();
            let target = merge.unwrap_or(Range { start: a, end: a });
            // 結合範囲は全セルに文字・背景の書式を、外周のセルに罫線を付ける（Excelの持ち方）
            for r in target.start.row..=target.end.row {
                for c in target.start.col..=target.end.col {
                    let style = ws.style_mut((c + 1, r + 1));
                    apply_font_fill_align(style, &st);
                    if let Some(b) = &st.border {
                        let bs = style.borders_mut();
                        if r == target.start.row {
                            if let Some(x) = &b.t {
                                set_side(bs.top_mut(), x);
                            }
                        }
                        if r == target.end.row {
                            if let Some(x) = &b.b {
                                set_side(bs.bottom_mut(), x);
                            }
                        }
                        if c == target.start.col {
                            if let Some(x) = &b.l {
                                set_side(bs.left_mut(), x);
                            }
                        }
                        if c == target.end.col {
                            if let Some(x) = &b.r {
                                set_side(bs.right_mut(), x);
                            }
                        }
                    }
                }
            }
        }
        // 書式のないセルも游ゴシックにする（Excelの既定フォントは後で書き換える）
        for m in &merges {
            ws.add_merge_cells(m.to_string());
        }

        // 画像
        for im in &s.images {
            // JSONのフォルダの外のファイルは読まない（他人やAIが書いたJSONで任意のファイルを埋め込ませないため）
            let Some(path) = crate::paths::resolve_asset(json_dir, &im.src) else {
                notes.push(format!("画像のパス {} が安全でないため出力しませんでした", im.src));
                continue;
            };
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(_) => {
                    notes.push(format!("画像 {} が見つからないため出力しませんでした", im.src));
                    continue;
                }
            };
            let mut marker = umya::drawing::spreadsheet::MarkerType::default();
            marker.set_coordinate(im.anchor.clone());
            marker.set_col_off((im.dx * EMU_PER_PX) as i32);
            marker.set_row_off((im.dy * EMU_PER_PX) as i32);
            let name = Path::new(&im.src).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "image.png".into());
            let mut image = umya::Image::default();
            image.new_image_with_dimensions(im.h as u32, im.w as u32, &name, bytes, marker);
            ws.add_image(image);
        }
    }
    if let Some(d) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    umya::writer::xlsx::write(&book, out).map_err(|e| format!("Excelファイルを書けません: {e:?}"))?;
    crate::xlsx_font::set_default_font_yu_gothic(out)?;
    Ok(notes)
}

/// 設計書JSONのファイルを読み込んで出力する
pub fn export_file(json: &Path, out: &Path) -> Result<Vec<String>, String> {
    let doc = crate::io::load(json).map_err(|e| e.to_string())?;
    let dir = json.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    export(&doc, dir, out)
}
