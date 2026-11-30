//! 組み込みのテンプレート（templates/*.json を実行ファイルに取り込む）。
//! テンプレートは tools/gen-templates.mjs で生成する。

pub const BUILTIN: &[(&str, &str)] = &[
    ("画面設計書", include_str!("../../templates/画面設計書.json")),
    ("テーブル定義書", include_str!("../../templates/テーブル定義書.json")),
];

pub fn names() -> Vec<&'static str> {
    BUILTIN.iter().map(|(n, _)| *n).collect()
}

pub fn get(name: &str) -> Option<&'static str> {
    BUILTIN.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

#[cfg(test)]
mod tests {
    #[test]
    fn 組み込みテンプレートは形式チェックを通る() {
        for (name, text) in super::BUILTIN {
            let r = crate::validate::validate_str(text, None);
            assert_eq!(r.issues, vec![], "{name}");
        }
    }
}
