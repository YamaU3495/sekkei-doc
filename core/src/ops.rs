//! 設計書への操作：セルへの値の設定、行の挿入・削除。
//! CLI（AI向け）とアプリの編集で共通に使う。

use crate::address::{Addr, Range};
use crate::format::{Cell, Doc, Sheet};
use indexmap::IndexMap;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub struct OpError(pub String);

impl std::fmt::Display for OpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for OpError {}

fn err<T>(msg: impl Into<String>) -> Result<T, OpError> {
    Err(OpError(msg.into()))
}

pub fn sheet_mut<'a>(doc: &'a mut Doc, name: &str) -> Result<&'a mut Sheet, OpError> {
    let names: Vec<String> = doc.sheets.iter().map(|s| s.name.clone()).collect();
    doc.sheets.iter_mut().find(|s| s.name == name).ok_or_else(|| OpError(format!("シート「{name}」がありません（あるのは {}）", names.join(", "))))
}

/// "シート名!D3" を (シート名, 番地) に分ける。シート名を省略した場合は default_sheet を使う
pub fn split_ref<'a>(r: &'a str, default_sheet: Option<&'a str>) -> Result<(&'a str, Addr), OpError> {
    let (s, a) = match r.rsplit_once('!') {
        Some((s, a)) => (s, a),
        None => match default_sheet {
            Some(s) => (s, r),
            None => return err(format!("「{r}」にシート名がありません（「シート名!D3」の形で書くか、--sheet を指定してください）")),
        },
    };
    let addr = Addr::parse(a).ok_or_else(|| OpError(format!("番地「{a}」が正しくありません")))?;
    Ok((s, addr))
}

fn merge_ranges(sheet: &Sheet) -> Vec<Range> {
    sheet.merges.iter().filter_map(|m| Range::parse(m)).collect()
}

/// セルに値を設定する。書式はそのまま残す。結合で隠れるセルには設定できない
pub fn set_value(sheet: &mut Sheet, addr: Addr, value: Value) -> Result<(), OpError> {
    if let Some(m) = merge_ranges(sheet).into_iter().find(|m| m.contains(addr) && m.start != addr) {
        return err(format!("{}!{addr} は結合範囲 {m} に隠れています。値は左上の {} に設定してください", sheet.name, m.start));
    }
    if value.is_object() || value.is_array() {
        return err("セルの値は文字列・数値・真偽値にしてください");
    }
    let key = addr.to_string();
    let empty = value.is_null() || value.as_str() == Some("");
    let style = sheet.cells.get(&key).and_then(Cell::style);
    match (empty, style) {
        (true, None) => {
            sheet.cells.shift_remove(&key);
        }
        (true, Some(s)) => {
            sheet.cells.insert(key, Cell::Full { v: None, s: Some(s) });
        }
        (false, None) => {
            sheet.cells.insert(key, Cell::Value(value));
        }
        (false, Some(s)) => {
            sheet.cells.insert(key, Cell::Full { v: Some(value), s: Some(s) });
        }
    }
    Ok(())
}

/// 番地を行方向にずらす。None は削除を表す
fn remap_rows(sheet_name: &str, doc_review: Option<&mut crate::format::Review>, f: &dyn Fn(u32) -> Option<u32>) {
    let Some(rv) = doc_review else { return };
    let prefix = format!("{sheet_name}!");
    let unsure = std::mem::take(&mut rv.unsure);
    for (k, v) in unsure {
        let moved = k.strip_prefix(&prefix).and_then(Addr::parse).map(|a| f(a.row).map(|r| format!("{prefix}{}", Addr::new(r, a.col))));
        match moved {
            Some(Some(nk)) => {
                rv.unsure.insert(nk, v);
            }
            Some(None) => {}
            None => {
                rv.unsure.insert(k, v);
            }
        }
    }
    if let Some(b) = rv.baseline.as_mut().and_then(|b| b.get_mut(sheet_name)) {
        let old = std::mem::take(b);
        for (k, v) in old {
            if let Some(a) = Addr::parse(&k) {
                if let Some(r) = f(a.row) {
                    b.insert(Addr::new(r, a.col).to_string(), v);
                }
            }
        }
    }
}

fn remap_sheet_rows(sheet: &mut Sheet, f: &dyn Fn(u32) -> Option<u32>) {
    let cells = std::mem::take(&mut sheet.cells);
    let mut moved: Vec<(Addr, Cell)> = cells.into_iter().filter_map(|(k, c)| Addr::parse(&k).and_then(|a| f(a.row).map(|r| (Addr::new(r, a.col), c)))).collect();
    moved.sort_by_key(|(a, _)| (a.row, a.col));
    sheet.cells = moved.into_iter().map(|(a, c)| (a.to_string(), c)).collect();

    let heights = std::mem::take(&mut sheet.row_heights);
    let mut hv: Vec<(u32, f64)> = heights.into_iter().filter_map(|(k, h)| crate::address::parse_row(&k).and_then(|r| f(r).map(|nr| (nr, h)))).collect();
    hv.sort_by_key(|(r, _)| *r);
    sheet.row_heights = hv.into_iter().map(|(r, h)| ((r + 1).to_string(), h)).collect::<IndexMap<_, _>>();

    sheet.hidden_rows = sheet.hidden_rows.iter().filter_map(|&r| f(r - 1).map(|nr| nr + 1)).collect();
    for im in &mut sheet.images {
        if let Some(a) = Addr::parse(&im.anchor) {
            // 削除された行にある画像は、削除位置の行に寄せる
            let nr = f(a.row).unwrap_or_else(|| (0..a.row).rev().find_map(|r| f(r).map(|x| x + 1)).unwrap_or(0));
            im.anchor = Addr::new(nr, a.col).to_string();
        }
    }
}

/// 行を挿入する（Excelと同じく、下の行・結合・画像をずらす）。
/// at は挿入位置（0始まり。この行の上に入る）。copy_from を指定すると、その行の書式・行内の結合・行高を新しい行に写す
pub fn insert_rows(doc: &mut Doc, sheet_name: &str, at: u32, n: u32, copy_from: Option<u32>) -> Result<(), OpError> {
    if n == 0 {
        return Ok(());
    }
    let shift = move |r: u32| Some(if r >= at { r + n } else { r });
    let sheet = sheet_mut(doc, sheet_name)?;
    // 写し元の情報（ずらす前に取っておく）
    let template = copy_from.map(|src| {
        let styles: Vec<(u32, usize)> = sheet.cells.iter().filter_map(|(k, c)| Addr::parse(k).filter(|a| a.row == src).and_then(|a| c.style().map(|s| (a.col, s)))).collect();
        let merges: Vec<(u32, u32)> = merge_ranges(sheet).into_iter().filter(|m| m.start.row == src && m.end.row == src).map(|m| (m.start.col, m.end.col)).collect();
        let height = sheet.row_heights.get(&(src + 1).to_string()).copied();
        (styles, merges, height)
    });

    remap_sheet_rows(sheet, &shift);
    sheet.merges = merge_ranges(sheet)
        .into_iter()
        .map(|mut m| {
            if m.start.row >= at {
                m.start.row += n;
                m.end.row += n;
            } else if m.end.row >= at {
                m.end.row += n; // 挿入位置をまたぐ結合は広げる
            }
            m.to_string()
        })
        .collect();

    if let Some((styles, merges, height)) = template {
        for r in at..at + n {
            for &(c, s) in &styles {
                sheet.cells.insert(Addr::new(r, c).to_string(), Cell::Full { v: None, s: Some(s) });
            }
            for &(c0, c1) in &merges {
                sheet.merges.push(Range { start: Addr::new(r, c0), end: Addr::new(r, c1) }.to_string());
            }
            if let Some(h) = height {
                sheet.row_heights.insert((r + 1).to_string(), h);
            }
        }
        sheet.cells.sort_by(|a, _, b, _| {
            let (a, b) = (Addr::parse(a).unwrap(), Addr::parse(b).unwrap());
            (a.row, a.col).cmp(&(b.row, b.col))
        });
    }
    remap_rows(sheet_name, doc.review.as_mut(), &shift);
    Ok(())
}

/// 行を削除する（at から n 行。0始まり）
pub fn delete_rows(doc: &mut Doc, sheet_name: &str, at: u32, n: u32) -> Result<(), OpError> {
    if n == 0 {
        return Ok(());
    }
    let end = at + n; // ここから下は上にずらす
    let shift = move |r: u32| if r < at { Some(r) } else if r < end { None } else { Some(r - n) };
    let sheet = sheet_mut(doc, sheet_name)?;
    remap_sheet_rows(sheet, &shift);
    sheet.merges = merge_ranges(sheet)
        .into_iter()
        .filter_map(|mut m| {
            let (r0, r1) = (m.start.row, m.end.row);
            if r1 < at {
                return Some(m);
            }
            if r0 >= end {
                m.start.row -= n;
                m.end.row -= n;
                return Some(m);
            }
            if r0 >= at && r1 < end {
                return None; // 結合全体が消える
            }
            // 一部が消える：残る行数に縮める
            let overlap = r1.min(end - 1) + 1 - r0.max(at);
            let remain = (r1 - r0 + 1) - overlap;
            m.start.row = r0.min(at);
            m.end.row = m.start.row + remain - 1;
            if m.is_single() { None } else { Some(m) }
        })
        .map(|m| m.to_string())
        .collect();
    remap_rows(sheet_name, doc.review.as_mut(), &shift);
    Ok(())
}

/// 書式の一部を変える指定（"strike=true"、"bg=#FFF2CC"、"border=thin"、"color=" で解除）
pub fn parse_style_patch(items: &[String]) -> Result<serde_json::Map<String, Value>, OpError> {
    use crate::format::{ALIGNS, BORDER_STYLES, VALIGNS};
    let mut patch = serde_json::Map::new();
    for it in items {
        let (k, v) = it.split_once('=').ok_or_else(|| OpError(format!("「{it}」は「項目=値」の形で書いてください")))?;
        let val = if v.is_empty() || v == "none" {
            Value::Null
        } else {
            match k {
                "b" | "i" | "u" | "strike" | "wrap" => Value::Bool(match v {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    _ => return err(format!("{k} は true / false で指定してください")),
                }),
                "color" | "bg" => {
                    let ok = v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit());
                    if !ok {
                        return err(format!("{k} は #RRGGBB で指定してください"));
                    }
                    Value::String(v.to_uppercase())
                }
                "size" => Value::from(v.parse::<f64>().map_err(|_| OpError("size は数値（pt）で指定してください".into()))?),
                "font" => Value::String(v.into()),
                "align" if ALIGNS.contains(&v) => Value::String(v.into()),
                "valign" if VALIGNS.contains(&v) => Value::String(v.into()),
                "border" | "border.t" | "border.b" | "border.l" | "border.r" if BORDER_STYLES.contains(&v) => Value::String(v.into()),
                _ => return err(format!("「{it}」は指定できません（b, i, u, strike, wrap, color, bg, size, font, align, valign, border, border.t/b/l/r）")),
            }
        };
        patch.insert(k.to_string(), val);
    }
    Ok(patch)
}

/// 範囲のセルの書式を一部だけ変える。同じ書式があれば番号を使い回し、なければ styles に追加する。
/// 結合で隠れるセルは飛ばす（結合の書式は左上のセルが受け持つ）
pub fn apply_style(sheet: &mut Sheet, range: Range, patch: &serde_json::Map<String, Value>) -> Result<usize, OpError> {
    let merges = merge_ranges(sheet);
    let mut count = 0;
    for r in range.start.row..=range.end.row {
        for c in range.start.col..=range.end.col {
            let a = Addr::new(r, c);
            if merges.iter().any(|m| m.contains(a) && m.start != a) {
                continue;
            }
            let key = a.to_string();
            let cell = sheet.cells.get(&key);
            let base = cell.and_then(Cell::style).and_then(|i| sheet.styles.get(i)).cloned().unwrap_or_default();
            let mut st = serde_json::to_value(&base).unwrap();
            let obj = st.as_object_mut().unwrap();
            for (k, v) in patch {
                if let Some(side) = k.strip_prefix("border") {
                    let border = obj.entry("border").or_insert_with(|| Value::Object(Default::default())).as_object_mut().unwrap();
                    let sides: Vec<&str> = if side.is_empty() { vec!["t", "b", "l", "r"] } else { vec![&side[1..]] };
                    for s in sides {
                        if v.is_null() { border.remove(s); } else { border.insert(s.to_string(), v.clone()); }
                    }
                    if border.is_empty() {
                        obj.remove("border");
                    }
                } else if v.is_null() {
                    obj.remove(k);
                } else {
                    obj.insert(k.clone(), v.clone());
                }
            }
            let new_style: crate::format::Style = serde_json::from_value(st).map_err(|e| OpError(e.to_string()))?;
            let idx = match sheet.styles.iter().position(|s| *s == new_style) {
                Some(i) => i,
                None => {
                    if sheet.styles.is_empty() {
                        sheet.styles.push(Default::default()); // 0番は「書式なし」
                    }
                    sheet.styles.push(new_style);
                    sheet.styles.len() - 1
                }
            };
            let value = cell.and_then(|c| c.value().cloned());
            sheet.cells.insert(key, Cell::Full { v: value.filter(|v| !v.is_null()), s: Some(idx) });
            count += 1;
        }
    }
    Ok(count)
}

/// 今の値を、変更箇所を比べる基準（review.baseline）にする
pub fn snapshot_baseline(doc: &mut Doc) {
    let mut base = IndexMap::new();
    for s in &doc.sheets {
        let vals: IndexMap<String, Value> = s.cells.iter().filter(|(_, c)| c.has_value()).map(|(k, c)| (k.clone(), c.value().cloned().unwrap_or(Value::Null))).collect();
        base.insert(s.name.clone(), vals);
    }
    doc.review.get_or_insert_with(Default::default).baseline = Some(base);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(json: &str) -> Doc {
        crate::io::parse(json).unwrap()
    }

    #[test]
    fn 値の設定は書式を残し結合の隠れセルを拒む() {
        let mut d = doc(r#"{"format":"sekkei-doc/1","sheets":[{"name":"s","styles":[{},{"b":true}],"cells":{"A1":{"s":1}},"merges":["C1:D1"]}]}"#);
        let s = sheet_mut(&mut d, "s").unwrap();
        set_value(s, Addr::parse("A1").unwrap(), "題".into()).unwrap();
        assert_eq!(s.cells["A1"], Cell::Full { v: Some("題".into()), s: Some(1) });
        set_value(s, Addr::parse("B1").unwrap(), 12.into()).unwrap();
        assert_eq!(s.cells["B1"], Cell::Value(12.into()));
        assert!(set_value(s, Addr::parse("D1").unwrap(), "x".into()).is_err());
        set_value(s, Addr::parse("A1").unwrap(), "".into()).unwrap();
        assert_eq!(s.cells["A1"], Cell::Full { v: None, s: Some(1) });
    }

    #[test]
    fn 行の挿入で下がずれて書式と結合を写す() {
        let mut d = doc(
            r#"{"format":"sekkei-doc/1","review":{"unsure":{"s!A3":"x"}},"sheets":[{"name":"s","styles":[{},{"b":true}],
               "cells":{"A1":"上","A2":{"v":"1","s":1},"A3":"下"},"merges":["A2:C2","E1:E3"],"rowHeights":{"2":30},
               "images":[{"src":"a.png","anchor":"B3","w":1,"h":1}]}]}"#,
        );
        insert_rows(&mut d, "s", 2, 2, Some(1)).unwrap();
        let s = &d.sheets[0];
        assert_eq!(s.cells["A5"].text(), "下");
        assert_eq!(s.cells["A3"], Cell::Full { v: None, s: Some(1) });
        assert_eq!(s.cells["A4"], Cell::Full { v: None, s: Some(1) });
        assert!(s.merges.contains(&"A3:C3".to_string()) && s.merges.contains(&"A4:C4".to_string()));
        assert!(s.merges.contains(&"E1:E5".to_string()), "{:?}", s.merges);
        assert_eq!(s.row_heights.get("3"), Some(&30.0));
        assert_eq!(s.images[0].anchor, "B5");
        assert!(d.review.as_ref().unwrap().unsure.contains_key("s!A5"));
    }

    #[test]
    fn 行の削除で上に詰めて結合を縮める() {
        let mut d = doc(
            r#"{"format":"sekkei-doc/1","sheets":[{"name":"s","cells":{"A1":"1","A2":"2","A3":"3","A4":"4"},
               "merges":["B2:B3","C1:C4","D4:E4"]}]}"#,
        );
        delete_rows(&mut d, "s", 1, 2).unwrap();
        let s = &d.sheets[0];
        assert_eq!(s.cells.keys().collect::<Vec<_>>(), vec!["A1", "A2"]);
        assert_eq!(s.cells["A2"].text(), "4");
        assert!(!s.merges.iter().any(|m| m.starts_with("B")));
        assert!(s.merges.contains(&"C1:C2".to_string()), "{:?}", s.merges);
        assert!(s.merges.contains(&"D2:E2".to_string()));
    }

    #[test]
    fn 書式の一部変更と使い回し() {
        let mut d = doc(r##"{"format":"sekkei-doc/1","sheets":[{"name":"s","styles":[{},{"b":true,"bg":"#DDEBF7"}],
            "cells":{"A1":{"v":"No","s":1},"C1":{"v":"名","s":1}},"merges":["A1:B1"]}]}"##);
        let patch = parse_style_patch(&["bg=#fff2cc".into(), "border=thin".into()]).unwrap();
        let s = sheet_mut(&mut d, "s").unwrap();
        let n = apply_style(s, Range::parse("A1:C1").unwrap(), &patch).unwrap();
        assert_eq!(n, 2, "結合で隠れる B1 は飛ばす");
        assert_eq!(s.styles.len(), 3, "同じ書式は1つにまとめる");
        assert_eq!(s.styles[2].bg.as_deref(), Some("#FFF2CC"));
        assert_eq!(s.styles[2].b, Some(true));
        assert_eq!(s.cells["A1"].text(), "No");
        assert!(parse_style_patch(&["color=red".into()]).is_err());
    }

    #[test]
    fn 参照の分解() {
        assert_eq!(split_ref("表紙!G4", None).unwrap(), ("表紙", Addr::parse("G4").unwrap()));
        assert_eq!(split_ref("G4", Some("表紙")).unwrap().0, "表紙");
        assert!(split_ref("G4", None).is_err());
    }
}
