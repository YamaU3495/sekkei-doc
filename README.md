# sekkei — Excel方眼紙の設計書を JSON で扱うツール

Excel方眼紙で書かれた設計書（画面設計書・テーブル定義書など）を、**設計書JSON（`"format": "sekkei-doc/1"`）** で扱うためのツールです。

- **AI（Claude Code など）** が設計書JSONを作り・直す。`sekkei` コマンドで形式をチェックし、シートを画像にして見た目を確認できる
- **人** は（開発中の）デスクトップアプリで、Excel と同じ見た目で確認・修正する
- 必要なときに Excel と行き来する（`sekkei import` / `sekkei export`）

> 開発中です。現在の版でできることは [Releases](../../releases) のリリースノートを見てください。

## 構成
| 場所 | 内容 |
|---|---|
| `core/` | 設計書JSONの型・形式チェック・操作（値・書式・行）・Excelの取り込みと出力（Rust） |
| `cli/` | コマンドラインツール `sekkei.exe`（Rust） |
| `src/grid/` | シートの描画と見た目チェック（TypeScript / React）。アプリと `sekkei render` で共通 |
| `src/render-entry/` | 画像出力用のページ。`sekkei render` がヘッドレスの Edge で開いて撮影する |
| `src-tauri/` | デスクトップアプリ（Tauri。開発中） |
| `.claude/skills/sekkei-doc/` | Claude Code 用の Skill（書き方・手順・チェック項目） |
| `templates/` | 組み込みテンプレート（`tools/gen-templates.mjs` で生成） |
| `schema/` | 設計書JSONの JSON スキーマ |
| `bench/` | Excel（COM / openpyxl）との比較測定 |
| `tools/` | テンプレート生成、テスト用Excelの作成、Excel（COM）との相互変換・画像化 |
| `fixtures/` | テスト用Excel（Excel が作ったもの）と、Excel 自身が描画した正解画像 |

データ形式は [.claude/skills/sekkei-doc/reference/format.md](.claude/skills/sekkei-doc/reference/format.md) を参照してください。

## sekkei コマンド
```
sekkei new -t 画面設計書 SCR-001_ログイン.json --meta 画面ID=SCR-001
sekkei show SCR-001_ログイン.json --sheet 画面項目 --styles
sekkei set SCR-001_ログイン.json "画面項目!C4=ユーザーID" "画面項目!K4=テキスト"
sekkei style SCR-001_ログイン.json --range "画面項目!A3:AN3" --set bg=#FFF2CC
sekkei insert-rows SCR-001_ログイン.json --sheet 画面項目 --at 24 --count 5 --copy-from 23
sekkei validate SCR-001_ログイン.json
sekkei render SCR-001_ログイン.json          # シートをPNGにして見た目をチェック（Edge が必要）
sekkei import 既存の設計書.xlsx               # Excel → 設計書JSON
sekkei export SCR-001_ログイン.json            # 設計書JSON → Excel
```
`sekkei --help` と `sekkei <コマンド> --help` で詳しい使い方を表示します。

## 開発
必要なもの：Node.js 22、Rust（stable、MSVC）、Visual Studio Build Tools（C++）、Microsoft Edge
```
npm ci
npm run build:render      # 描画用スクリプト（sekkei.exe に取り込む）
cargo test -p sekkei-core -p sekkei-cli
cargo build --release -p sekkei-cli
```

## リリース
`Cargo.toml` の `version` を上げてコミットし、同じ番号のタグ（例: `v0.0.2`）を push すると、GitHub Actions（`.github/workflows/release.yml`）が `sekkei.exe` をビルドして Release に添付します。

## ライセンス
ライセンスは設定していません（All rights reserved）。閲覧はできますが、利用・改変・再配布の許可は与えていません。
