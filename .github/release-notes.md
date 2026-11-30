## sekkei {{TAG}}

Excel方眼紙の設計書を **設計書JSON（sekkei-doc 形式）** で扱うためのツールです。AI（Claude Code など）が設計書JSONを作り、人が確認・修正するための仕組みを作っています。

### 添付ファイル
| ファイル | 内容 |
|---|---|
| `sekkei.exe` | コマンドラインツール（作成・値の設定・書式・行の挿入削除・形式チェック・画像での見た目確認・Excelとの取り込み／出力） |
| `sekkei-doc-skill.zip` | Claude Code 用の Skill。展開した `sekkei-doc` フォルダを `.claude/skills/` に置く |
| `templates-and-schema.zip` | 組み込みテンプレート（画面設計書・テーブル定義書）と JSON スキーマ |
| `SHA256SUMS.txt` | 各ファイルの SHA-256 |

### 使い方（概要）
1. `sekkei.exe` を PATH の通ったフォルダに置く
2. `sekkei-doc-skill.zip` を展開し、`sekkei-doc` フォルダを `<プロジェクト>/.claude/skills/` か `%USERPROFILE%\.claude\skills\` に置く
3. Claude Code に「ログイン画面の画面設計書を作って」などと頼む

`sekkei render`（画像での見た目確認）には Microsoft Edge（または Google Chrome）が必要です。

### この版でできること
- テンプレートからの作成（`new`）、中身の確認（`show`）、値の設定（`set`）、書式（`style`）、メタデータ（`meta`）、レビュー情報（`review`）、行の挿入・削除（`insert-rows` / `delete-rows`）
- 形式チェック（`validate`）と、シートの画像化と見た目チェック（`render`）
- Excel（.xlsx）からの取り込み（`import`）と、Excelへの出力（`export`）

### まだできないこと
- 確認・修正用のデスクトップアプリ（開発中）

### 注意
- `sekkei.exe` にはコード署名がありません。Windows の SmartScreen やスマート アプリ コントロール、会社のアプリケーション制御で実行が止められることがあります。

### SHA-256
```
{{SHA256}}
```
