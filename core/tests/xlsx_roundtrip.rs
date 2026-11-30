//! テスト用Excel（fixtures/xlsx。tools/make-fixtures.ps1 で Excel が作ったもの）で、
//! 取り込み → 出力 → 取り込み の往復で、値・結合・書式・画像が保たれることを確かめる。

use sekkei_core::format::{Cell, Doc};
use sekkei_core::{xlsx_export, xlsx_import};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/xlsx").join(name)
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sekkei-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

fn text(doc: &Doc, sheet: &str, addr: &str) -> String {
    let s = doc.sheets.iter().find(|s| s.name == sheet).unwrap();
    s.cells.get(addr).map(Cell::text).unwrap_or_default()
}

/// 往復させた結果を返す（1回目の取り込み, 往復後の取り込み）
fn roundtrip(name: &str) -> (Doc, Doc) {
    let first = xlsx_import::import(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let dir = tmp(name).parent().unwrap().to_path_buf();
    // 画像を書き出してから出力する
    for (rel, bytes) in &first.images {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    let out = tmp(&name.replace(".xlsx", "_out.xlsx"));
    xlsx_export::export(&first.doc, &dir, &out).unwrap();
    let second = xlsx_import::import(&out).unwrap();
    (first.doc, second.doc)
}

#[test]
fn 画面設計書_値と結合と画像() {
    let (a, b) = roundtrip("01_画面設計書_在庫一覧.xlsx");
    assert_eq!(text(&a, "表紙", "G4"), "INV-010");
    assert_eq!(text(&a, "表紙", "AA4"), "2026/10/01", "文字として入れた日付は文字のまま");
    assert_eq!(text(&a, "画面項目", "C4"), "商品コード");
    let cover = &a.sheets[0];
    assert_eq!(cover.col_width, Some(25.0), "列幅 2.5文字（Excelの描画でも 25px）");
    assert_eq!(cover.gridlines, Some(false));
    assert_eq!(cover.images.len(), 1);
    assert_eq!((cover.images[0].w, cover.images[0].h), (320.0, 160.0));
    for s in ["表紙", "画面項目"] {
        let (sa, sb) = (a.sheets.iter().find(|x| x.name == s).unwrap(), b.sheets.iter().find(|x| x.name == s).unwrap());
        assert_eq!(sa.merges, sb.merges, "{s} の結合");
        for (k, c) in &sa.cells {
            assert_eq!(c.text(), sb.cells.get(k).map(Cell::text).unwrap_or_default(), "{s}!{k} の値");
        }
        assert_eq!(sa.col_width, sb.col_width, "{s} の列幅");
    }
    assert_eq!(b.sheets[0].images.len(), 1, "往復後も画像が残る");
}

#[test]
fn テーブル定義書_縦の結合と取り消し線() {
    let (a, b) = roundtrip("02_テーブル定義書_受注明細.xlsx");
    let s = &a.sheets[0];
    assert!(s.merges.contains(&"X5:AN7".to_string()), "備考の縦の結合");
    assert_eq!(text(&a, "カラム", "C303"), "項目300");
    let st = s.cells["C10"].style().map(|i| s.styles[i].clone()).unwrap();
    assert_eq!(st.strike, Some(true));
    assert_eq!(st.color.as_deref(), Some("#FF0000"));
    let sb = &b.sheets[0];
    let stb = sb.cells["C10"].style().map(|i| sb.styles[i].clone()).unwrap();
    assert_eq!((stb.strike, stb.color.as_deref()), (Some(true), Some("#FF0000")), "往復後も取り消し線と赤字");
    assert_eq!(s.merges.len(), sb.merges.len());
}

#[test]
fn 数式は計算結果の値になる() {
    let (a, _) = roundtrip("04_数式入り_見積.xlsx");
    assert_eq!(text(&a, "見積", "D2"), "500,000");
    assert_eq!(text(&a, "見積", "D5"), "2,060,000");
    assert_eq!(text(&a, "見積", "B6"), "2026/11/30");
    let s = &a.sheets[0];
    let st = s.cells["D5"].style().map(|i| s.styles[i].clone()).unwrap();
    assert_eq!(st.align.as_deref(), Some("right"), "書式付きの数値は右寄せのまま");
}

#[test]
fn 旧形式_非表示の列と枠線() {
    let (a, _) = roundtrip("03_旧形式_画面仕様書.xlsx");
    let s = &a.sheets[0];
    assert_eq!(s.hidden_cols, vec!["F".to_string()]);
    assert_eq!(s.gridlines, None, "枠線は表示のまま");
    assert_eq!(text(&a, "画面仕様", "J7"), "必須\n8桁");
}
