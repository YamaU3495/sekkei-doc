//! 設計書JSON（sekkei-doc/1）の型。
//! 詳しい説明は docs/format.md を参照。

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Excelの既定に合わせた列幅・行高（px）
pub const DEFAULT_COL_WIDTH: f64 = 64.0;
pub const DEFAULT_ROW_HEIGHT: f64 = 20.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Doc {
    /// 形式の識別子。"sekkei-doc/1"
    pub format: String,
    /// 画面ID・作成者などのメタデータ（キーと値。表示とは独立）
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub meta: IndexMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    pub sheets: Vec<Sheet>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Review {
    /// "未確認" / "確認中" / "確認済"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// 判断に迷った箇所。キーは "シート名!番地"、値は理由
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub unsure: IndexMap<String, String>,
    /// 変更箇所を比べる基準の値。シート名 → 番地 → 値
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<IndexMap<String, IndexMap<String, Value>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub name: String,
    /// 既定の列幅（px）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col_width: Option<f64>,
    /// 既定の行高（px）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_height: Option<f64>,
    /// 列ごとの幅。キーは列名（"A"）
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub col_widths: IndexMap<String, f64>,
    /// 行ごとの高さ。キーは行番号（"5"）
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub row_heights: IndexMap<String, f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_cols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_rows: Vec<u32>,
    /// 枠線（グリッド線）を表示するか。方眼紙では false にすることが多い
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gridlines: Option<bool>,
    /// セル。キーは番地（"D3"）
    #[serde(default)]
    pub cells: IndexMap<String, Cell>,
    /// 書式の一覧。セルからは番号で参照する。0番は「書式なし」にしておくとよい
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<Style>,
    /// 結合範囲（"D3:K3"）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merges: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
}

/// セル。値だけなら文字列や数値をそのまま書ける（"D3": "SCR-001"）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Cell {
    Full {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        v: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        s: Option<usize>,
    },
    Value(Value),
}

impl Cell {
    pub fn value(&self) -> Option<&Value> {
        match self {
            Cell::Full { v, .. } => v.as_ref(),
            Cell::Value(v) => Some(v),
        }
    }
    pub fn style(&self) -> Option<usize> {
        match self {
            Cell::Full { s, .. } => *s,
            Cell::Value(_) => None,
        }
    }
    /// 表示される値があるか（空文字・null は値なしとみなす）
    pub fn has_value(&self) -> bool {
        match self.value() {
            None | Some(Value::Null) => false,
            Some(Value::String(s)) => !s.is_empty(),
            Some(_) => true,
        }
    }
    /// 表示用の文字列
    pub fn text(&self) -> String {
        match self.value() {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Style {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub i: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    /// 文字色 "#RRGGBB"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// 背景色 "#RRGGBB"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    /// 文字の大きさ（pt）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// "left" / "center" / "right"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// "top" / "middle" / "bottom"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valign: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Border {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<BorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<BorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l: Option<BorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<BorderSide>,
}

/// 罫線。"thin" のように種類だけ書くか、{ "style": "thin", "color": "#808080" }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum BorderSide {
    Style(String),
    Full {
        style: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
}

impl BorderSide {
    pub fn style(&self) -> &str {
        match self {
            BorderSide::Style(s) => s,
            BorderSide::Full { style, .. } => style,
        }
    }
    pub fn color(&self) -> Option<&str> {
        match self {
            BorderSide::Style(_) => None,
            BorderSide::Full { color, .. } => color.as_deref(),
        }
    }
}

pub const BORDER_STYLES: &[&str] = &["thin", "medium", "thick", "dashed", "dotted", "double", "hair"];
pub const ALIGNS: &[&str] = &["left", "center", "right"];
pub const VALIGNS: &[&str] = &["top", "middle", "bottom"];
pub const REVIEW_STATUSES: &[&str] = &["未確認", "確認中", "確認済"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Image {
    /// JSONファイルからの相対パス（"SCR-001.assets/layout.png"）
    pub src: String,
    /// 画像の左上を置くセル
    pub anchor: String,
    /// セルの左上からのずれ（px）
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
    /// 表示する大きさ（px）
    pub w: f64,
    pub h: f64,
}

impl Sheet {
    pub fn col_width_px(&self, col: u32) -> f64 {
        let name = crate::address::col_name(col);
        self.col_widths.get(&name).copied().or(self.col_width).unwrap_or(DEFAULT_COL_WIDTH)
    }
    pub fn row_height_px(&self, row: u32) -> f64 {
        self.row_heights.get(&(row + 1).to_string()).copied().or(self.row_height).unwrap_or(DEFAULT_ROW_HEIGHT)
    }
}

/// JSONの先頭部分だけを見て、設計書JSONかどうかを判定する（ファイルツリー用）
pub fn looks_like_doc(head: &str) -> bool {
    // 先頭の "format" に "sekkei-doc/" が入っていれば設計書JSONとみなす
    let Some(i) = head.find("\"format\"") else { return false };
    let rest = &head[i + 8..];
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix(':') else { return false };
    rest.trim_start().starts_with(&format!("\"{}", crate::FORMAT_PREFIX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn セルの省略形と完全形() {
        let s: Sheet = serde_json::from_str(r#"{"name":"表紙","cells":{"A1":"題名","B2":{"v":12,"s":1},"C3":{"s":2}}}"#).unwrap();
        assert_eq!(s.cells["A1"].text(), "題名");
        assert_eq!(s.cells["B2"].text(), "12");
        assert_eq!(s.cells["B2"].style(), Some(1));
        assert!(!s.cells["C3"].has_value());
        assert_eq!(s.cells["C3"].style(), Some(2));
    }

    #[test]
    fn 設計書jsonの判定() {
        assert!(looks_like_doc(r#"{ "format" : "sekkei-doc/1", "sheets": []}"#));
        assert!(!looks_like_doc(r#"{"format":"other/1"}"#));
        assert!(!looks_like_doc(r#"{"name":"x"}"#));
    }
}
