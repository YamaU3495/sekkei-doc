//! 設計書JSONから参照するファイル（画像）のパスの安全確認。
//! JSONは他人やAIが書くことがあるため、JSONのフォルダの外のファイルを読ませない。

use std::path::{Component, Path, PathBuf};

/// `images[].src` として使ってよい相対パスか。
/// "/" 区切りの通常の名前だけを許す（ルート・ドライブ名・".."・"\"・":" は不可）。
/// Windows では "\Windows\win.ini" や "C:secret.txt" は is_absolute() が false なので、ここで弾く
pub fn is_safe_rel(src: &str) -> bool {
    if src.is_empty() || src.contains('\\') || src.contains(':') || src.starts_with('/') {
        return false;
    }
    let p = Path::new(src);
    !p.has_root() && p.components().all(|c| matches!(c, Component::Normal(_))) && src.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

/// JSONのフォルダの中にある実際のパスを返す。安全でない・フォルダの外を指す場合は None
pub fn resolve_asset(json_dir: &Path, src: &str) -> Option<PathBuf> {
    if !is_safe_rel(src) {
        return None;
    }
    let joined = json_dir.join(src);
    // シンボリックリンクなどでフォルダの外に出ていないか、実在する場合は正規化して確かめる
    if let (Ok(dir), Ok(file)) = (std::fs::canonicalize(json_dir), std::fs::canonicalize(&joined)) {
        if !file.starts_with(&dir) {
            return None;
        }
    }
    Some(joined)
}

#[cfg(test)]
mod tests {
    use super::is_safe_rel;

    #[test]
    fn 安全な相対パスだけを許す() {
        for ok in ["a.png", "SCR-001.assets/layout.png", "画像/図1.png"] {
            assert!(is_safe_rel(ok), "{ok}");
        }
        for bad in ["", "/etc/passwd", "\\Windows\\win.ini", "C:secret.txt", "C:/x.png", "../x.png", "a/../../x.png", "a/./b.png", "a//b.png", "a\\b.png"] {
            assert!(!is_safe_rel(bad), "{bad}");
        }
    }
}
