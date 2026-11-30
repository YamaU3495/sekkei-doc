//! Excel（.xlsx）→ 設計書JSON の取り込み。値・書式・結合・列幅・行高・画像を機械的に写す。
//! 数式は計算結果の値として取り込む（数式そのものは持たない）。

use crate::address::{Addr, Range, col_name};
use crate::format::*;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use umya_spreadsheet as umya;

pub struct Imported {
    pub doc: Doc,
    /// 取り出した画像（JSONからの相対パス, 中身）
    pub images: Vec<(String, Vec<u8>)>,
    /// 取り込めなかったもの（図形・グラフなど）の知らせ
    pub notes: Vec<String>,
}

/// 1px = 9525 EMU
const EMU_PER_PX: f64 = 9525.0;

fn pt_to_px(pt: f64) -> f64 {
    (pt * 96.0 / 72.0).round()
}

/// Excelの列幅（文字数）→ px。mdw は既定フォントの数字1文字の幅（游ゴシック11pt は 8px）
fn width_to_px(w: f64, mdw: f64) -> f64 {
    (((256.0 * w + (128.0 / mdw).trunc()) / 256.0) * mdw).trunc()
}

fn argb_to_hex(argb: &str) -> Option<String> {
    let s = argb.trim_start_matches('#');
    let rgb = match s.len() {
        8 => &s[2..],
        6 => s,
        _ => return None,
    };
    Some(format!("#{}", rgb.to_uppercase()))
}

fn map_border(name: &str) -> Option<&'static str> {
    Some(match name {
        "thin" => "thin",
        "medium" => "medium",
        "thick" => "thick",
        "double" => "double",
        "hair" => "hair",
        "dotted" | "dashDotDot" | "mediumDashDotDot" => "dotted",
        "dashed" | "mediumDashed" | "dashDot" | "mediumDashDot" | "slantDashDot" => "dashed",
        _ => return None,
    })
}

struct Ctx<'a> {
    theme: &'a umya::drawing::Theme,
    default_font: String,
    default_size: f64,
}

impl Ctx<'_> {
    fn color(&self, c: &umya::Color) -> Option<String> {
        let s = c.argb_with_theme(self.theme);
        if s.is_empty() { None } else { argb_to_hex(&s) }
    }

    fn style(&self, st: &umya::Style) -> Style {
        let mut out = Style::default();
        if let Some(f) = st.font() {
            if f.bold() {
                out.b = Some(true);
            }
            if f.italic() {
                out.i = Some(true);
            }
            // 下線の指定がないときも underline() は既定値 "single" を返すので、指定の有無を既定値との比較で見る
            let u = f.underline();
            if *f.font_underline() != umya::Underline::default() && u != "none" {
                out.u = Some(true);
            }
            if f.strikethrough() {
                out.strike = Some(true);
            }
            if let Some(c) = self.color(f.color()).filter(|c| c != "#000000") {
                out.color = Some(c);
            }
            let size = f.size();
            if size > 0.0 && (size - self.default_size).abs() > 0.01 {
                out.size = Some(size);
            }
            let name = f.name();
            if !name.is_empty() && name != self.default_font {
                out.font = Some(name.to_string());
            }
        }
        if let Some(pf) = st.fill().and_then(|f| f.pattern_fill()) {
            let solid = format!("{:?}", pf.pattern_type()).to_lowercase().contains("solid");
            if solid {
                if let Some(c) = pf.foreground_color().and_then(|c| self.color(c)) {
                    out.bg = Some(c);
                }
            }
        }
        if let Some(a) = st.alignment() {
            let h = format!("{:?}", a.horizontal()).to_lowercase();
            out.align = match h.as_str() {
                "left" | "justify" | "fill" => Some("left".into()),
                "center" | "centercontinuous" | "distributed" => Some("center".into()),
                "right" => Some("right".into()),
                _ => None,
            };
            let v = format!("{:?}", a.vertical()).to_lowercase();
            out.valign = match v.as_str() {
                "top" => Some("top".into()),
                "center" | "justify" | "distributed" => Some("middle".into()),
                _ => None, // bottom は既定
            };
            if a.wrap_text() {
                out.wrap = Some(true);
            }
        }
        if let Some(b) = st.borders() {
            let side = |x: &umya::Border| -> Option<BorderSide> {
                let name = map_border(x.border_style())?;
                match x.color().and_then(|c| self.color(&c)).filter(|c| c != "#000000") {
                    Some(color) => Some(BorderSide::Full { style: name.into(), color: Some(color) }),
                    None => Some(BorderSide::Style(name.into())),
                }
            };
            let border = Border { t: side(b.top()), b: side(b.bottom()), l: side(b.left()), r: side(b.right()) };
            if border.t.is_some() || border.b.is_some() || border.l.is_some() || border.r.is_some() {
                out.border = Some(border);
            }
        }
        out
    }
}

/// 書式の一覧に加え、番号を返す（同じ書式は使い回す。0番は「書式なし」）
fn intern(styles: &mut Vec<Style>, st: Style) -> Option<usize> {
    if st == Style::default() {
        return None;
    }
    if let Some(i) = styles.iter().position(|s| *s == st) {
        return Some(i);
    }
    styles.push(st);
    Some(styles.len() - 1)
}

fn is_date_format(code: &str) -> bool {
    let c = code.to_lowercase();
    // 文字列リテラル部分を除いて、日付・時刻の記号があるか
    let mut in_quote = false;
    let mut has = false;
    for ch in c.chars() {
        match ch {
            '"' => in_quote = !in_quote,
            'y' | 'd' | 'h' | 's' | 'e' | 'g' if !in_quote => has = true,
            _ => {}
        }
    }
    has && !c.contains("general")
}

pub fn import(path: &Path) -> Result<Imported, String> {
    let book = umya::reader::xlsx::read(path).map_err(|e| format!("Excelファイルを読めません: {e:?}"))?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "doc".into());
    let assets = format!("{stem}.assets");
    let mut images_out = Vec::new();
    let mut notes = Vec::new();
    let mut sheets = Vec::new();

    for ws in book.sheet_collection() {
        // 既定フォント（styles.xml の最初のフォント）。列幅の換算に使う
        let default_font = crate::xlsx_font::default_font_name(path).unwrap_or_else(|| "游ゴシック".into());
        let mdw = crate::xlsx_font::max_digit_width(&default_font);
        let ctx = Ctx { theme: book.theme(), default_font, default_size: 11.0 };

        // 列幅・行高
        let fmt = ws.sheet_format_properties();
        let default_col = if fmt.default_column_width() > 0.0 {
            width_to_px(fmt.default_column_width(), mdw)
        } else {
            let base = if fmt.base_column_width() > 0 { fmt.base_column_width() as f64 } else { 8.0 };
            ((base * mdw + 5.0) / 8.0).ceil() * 8.0
        };
        let default_row = if fmt.default_row_height() > 0.0 { pt_to_px(fmt.default_row_height()) } else { DEFAULT_ROW_HEIGHT };
        let mut col_widths = IndexMap::new();
        let mut hidden_cols = Vec::new();
        for c in ws.column_dimensions() {
            let n = c.col_num();
            if n == 0 {
                continue;
            }
            let px = width_to_px(c.width(), mdw);
            if c.hidden() {
                hidden_cols.push(col_name(n - 1));
            } else if (px - default_col).abs() >= 1.0 {
                col_widths.insert(col_name(n - 1), px);
            }
        }
        let mut row_heights = IndexMap::new();
        let mut hidden_rows = Vec::new();
        let mut rows: Vec<_> = ws.row_dimensions();
        rows.sort_by_key(|r| r.row_num());
        for r in rows {
            if r.hidden() {
                hidden_rows.push(r.row_num());
            } else if r.height() > 0.0 && (pt_to_px(r.height()) - default_row).abs() >= 1.0 {
                row_heights.insert(r.row_num().to_string(), pt_to_px(r.height()));
            }
        }
        // showGridLines は省略時「表示」だが、umya は省略時も false を返すため、明示的に 0 のときだけ非表示とみなす
        let gridlines = ws
            .sheets_views()
            .sheet_view_list()
            .first()
            .map(|v| !format!("{v:?}").contains("show_grid_lines: BooleanValue { value: Some(false) }"))
            .unwrap_or(true);

        // 結合
        let merges: Vec<Range> = ws.merge_cells().iter().filter_map(|m| Range::parse(&m.range())).filter(|r| !r.is_single()).collect();
        let covered = |a: Addr| merges.iter().any(|m| m.contains(a) && m.start != a);

        // セル（行・列の順に並べる）
        let mut styles: Vec<Style> = vec![Style::default()];
        let mut raw: Vec<(Addr, Option<Value>, Style)> = Vec::new();
        let mut styled: HashMap<Addr, Style> = HashMap::new();
        for cell in ws.cells_sorted() {
            let co = cell.coordinate();
            let a = Addr::new(co.row_num() - 1, co.col_num() - 1);
            let mut st = ctx.style(cell.style());
            let value = if cell.raw_value().is_empty() {
                None
            } else {
                match cell.data_type() {
                    "b" => Some(Value::Bool(cell.value() == "TRUE" || cell.value() == "1")),
                    "n" | "" => match cell.value_number() {
                        Some(n) => {
                            let code = cell.style().number_format().map(|f| f.format_code().to_string()).unwrap_or_default();
                            if code.is_empty() || code == "General" {
                                Some(if n.fract() == 0.0 && n.abs() < 1e15 { Value::from(n as i64) } else { Value::from(n) })
                            } else {
                                // 書式付きの数値（日付・桁区切りなど）は、表示どおりの文字にする
                                let shown = cell.formatted_value();
                                if !is_date_format(&code) && st.align.is_none() {
                                    st.align = Some("right".into()); // 数値は右寄せのまま
                                }
                                Some(Value::String(shown))
                            }
                        }
                        None => Some(Value::String(cell.value().to_string())),
                    },
                    _ => Some(Value::String(cell.value().replace("\r\n", "\n"))),
                }
            };
            let value = value.filter(|v| v.as_str() != Some(""));
            styled.insert(a, st.clone());
            raw.push((a, value, st));
        }

        // 結合の罫線：Excelは外周の各セルに罫線を持つので、左上の書式にまとめる
        let mut cells: IndexMap<String, Cell> = IndexMap::new();
        for (a, value, mut st) in raw {
            if covered(a) {
                if value.is_some() {
                    notes.push(format!("{}!{a} は結合で隠れているため、値を取り込みませんでした", ws.name()));
                }
                continue;
            }
            if let Some(m) = merges.iter().find(|m| m.start == a) {
                let edge = |r: u32, c: u32| styled.get(&Addr::new(r, c)).and_then(|s| s.border.clone()).unwrap_or_default();
                let border = Border {
                    t: st.border.as_ref().and_then(|b| b.t.clone()),
                    l: st.border.as_ref().and_then(|b| b.l.clone()),
                    b: edge(m.end.row, m.start.col).b.or_else(|| st.border.as_ref().and_then(|b| b.b.clone())),
                    r: edge(m.start.row, m.end.col).r.or_else(|| st.border.as_ref().and_then(|b| b.r.clone())),
                };
                st.border = if border == Border::default() { None } else { Some(border) };
            }
            let s = intern(&mut styles, st);
            if value.is_none() && s.is_none() {
                continue;
            }
            let cell = match (value, s) {
                (Some(v), None) => Cell::Value(v),
                (v, s) => Cell::Full { v, s },
            };
            cells.insert(a.to_string(), cell);
        }

        // 画像
        let mut images = Vec::new();
        let col_px = |c: u32| -> f64 {
            let n = col_name(c);
            if hidden_cols.contains(&n) { 0.0 } else { col_widths.get(&n).copied().unwrap_or(default_col) }
        };
        let row_px = |r: u32| -> f64 {
            if hidden_rows.contains(&(r + 1)) { 0.0 } else { row_heights.get(&(r + 1).to_string()).copied().unwrap_or(default_row) }
        };
        for (i, im) in ws.image_collection().iter().enumerate() {
            let from = im.from_marker_type();
            let (fc, fr) = (from.col(), from.row());
            let (dx, dy) = ((from.col_off() as f64 / EMU_PER_PX).round(), (from.row_off() as f64 / EMU_PER_PX).round());
            let (w, h) = if let Some(to) = im.to_marker_type() {
                let x0: f64 = (0..fc).map(col_px).sum::<f64>() + dx;
                let y0: f64 = (0..fr).map(row_px).sum::<f64>() + dy;
                let x1: f64 = (0..to.col()).map(col_px).sum::<f64>() + to.col_off() as f64 / EMU_PER_PX;
                let y1: f64 = (0..to.row()).map(row_px).sum::<f64>() + to.row_off() as f64 / EMU_PER_PX;
                ((x1 - x0).round(), (y1 - y0).round())
            } else if let Some(one) = im.one_cell_anchor() {
                let ext = one.extent();
                ((ext.cx() as f64 / EMU_PER_PX).round(), (ext.cy() as f64 / EMU_PER_PX).round())
            } else {
                (100.0, 100.0)
            };
            let name = im.image_name();
            let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
            let rel = format!("{assets}/{}_{}.{ext}", sanitize(ws.name()), i + 1);
            images_out.push((rel.clone(), im.image_data().to_vec()));
            images.push(Image { src: rel, anchor: Addr::new(fr, fc).to_string(), dx, dy, w: w.max(1.0), h: h.max(1.0) });
        }
        if ws.has_drawing_object() && ws.image_collection().is_empty() {
            notes.push(format!("シート「{}」の図形・グラフは取り込みませんでした", ws.name()));
        }

        sheets.push(Sheet {
            name: ws.name().to_string(),
            col_width: Some(default_col),
            row_height: Some(default_row),
            col_widths,
            row_heights,
            hidden_cols,
            hidden_rows,
            gridlines: (!gridlines).then_some(false),
            cells,
            styles: if styles.len() > 1 { styles } else { Vec::new() },
            merges: merges.iter().map(|m| m.to_string()).collect(),
            images,
        });
    }

    let mut doc = Doc {
        format: crate::FORMAT_VERSION.into(),
        meta: IndexMap::new(),
        review: Some(Review { status: Some("未確認".into()), ..Default::default() }),
        sheets,
    };
    doc.meta.insert("取込元".into(), Value::String(path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    crate::ops::snapshot_baseline(&mut doc);
    Ok(Imported { doc, images: images_out, notes })
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if r#"\/:*?"<>| "#.contains(c) { '_' } else { c }).collect()
}

/// 取り込んで、JSONと画像を保存する
pub fn import_to(xlsx: &Path, json: &Path) -> Result<Vec<String>, String> {
    let r = import(xlsx)?;
    let dir = json.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    // 画像のフォルダ名は、出力するJSONの名前に合わせる
    let json_stem = json.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let xlsx_stem = xlsx.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut doc = r.doc;
    let fix = |p: &str| p.replacen(&format!("{xlsx_stem}.assets"), &format!("{json_stem}.assets"), 1);
    for s in &mut doc.sheets {
        for im in &mut s.images {
            im.src = fix(&im.src);
        }
    }
    for (rel, bytes) in &r.images {
        let p = dir.join(fix(rel));
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, bytes).map_err(|e| format!("画像を保存できません: {e}"))?;
    }
    crate::io::save(json, &doc).map_err(|e| e.to_string())?;
    Ok(r.notes)
}
