//! 設計書JSON（sekkei-doc）のデータ形式・検証・Excel変換。
//! CLI（sekkei.exe）とアプリ（Tauri）の両方から使う。

pub mod address;
pub mod format;
pub mod io;
pub mod ops;
pub mod paths;
pub mod show;
pub mod templates;
pub mod validate;
pub mod xlsx_export;
pub mod xlsx_font;
pub mod xlsx_import;

pub const FORMAT_PREFIX: &str = "sekkei-doc/";
pub const FORMAT_VERSION: &str = "sekkei-doc/1";
