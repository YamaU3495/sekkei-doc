//! 設計書JSONの読み書き。

use crate::format::Doc;
use std::path::Path;

#[derive(Debug)]
pub struct IoError(pub String);

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for IoError {}

pub fn load(path: &Path) -> Result<Doc, IoError> {
    let text = std::fs::read_to_string(path).map_err(|e| IoError(format!("{} を読み込めません: {e}", path.display())))?;
    parse(&text)
}

pub fn parse(text: &str) -> Result<Doc, IoError> {
    let de = &mut serde_json::Deserializer::from_str(text.trim_start_matches('\u{feff}'));
    serde_path_to_error::deserialize(de).map_err(|e| IoError(format!("設計書JSONとして読めません（{}）: {}", e.path(), e.inner())))
}

pub fn to_string(doc: &Doc) -> String {
    let mut s = serde_json::to_string_pretty(doc).expect("Doc は必ずJSONにできる");
    s.push('\n');
    s
}

/// 一時ファイルに書いてから置き換える（書き込み途中でOneDriveなどに読まれても壊れないように）
pub fn save(path: &Path, doc: &Doc) -> Result<(), IoError> {
    write_atomic(path, to_string(doc).as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), IoError> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| IoError(format!("{} に書き込めません: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        IoError(format!("{} を保存できません: {e}", path.display()))
    })
}
