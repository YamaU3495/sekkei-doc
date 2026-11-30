---
name: sekkei-doc
description: 画面設計書・テーブル定義書などの「Excel方眼紙の設計書」を、設計書JSON（sekkei-doc形式、"format": "sekkei-doc/1"）で作成・修正するときに使う。sekkei コマンドで作成・値の設定・形式チェック・画像での見た目確認を行う。設計書をExcelで直接作らない。
---

# 設計書JSON（sekkei-doc）の作成・修正

設計書は `.json`（`"format": "sekkei-doc/1"`）で作る。人は専用のアプリでこのJSONを開き、Excelと同じ見た目で確認・修正し、必要なときにExcelへ出力する。

## 大事な決まり
1. **JSON全体を読み書きしない**。中身の確認は `sekkei show`、値の設定は `sekkei set`、書式は `sekkei style`、行の追加は `sekkei insert-rows` を使う。JSONを直接編集するのは、新しい表を組むなど、コマンドでできないときだけにする。
2. **終わる前に必ず `sekkei validate` と `sekkei render` を実行し、出力されたPNGを Read で開いて目で確認する**。チェックの警告と、画像で見つけた崩れは、すべて直してから終える。
3. 迷った箇所、推測で埋めた箇所は、`sekkei review --unsure "シート名!番地=理由"` で残す。人が確認するときの手がかりになる。
4. 状態が「確認済」の設計書を直すときは、状態を「未確認」に戻す。

## 手順
### 1. 作る（または開く）
```
sekkei templates                                  # 組み込みテンプレートの一覧
sekkei new -t 画面設計書 <保存先.json> --meta 画面ID=SCR-001 --meta 画面名=ログイン
```
- ファイル名は「ID_名前.json」（例：`SCR-001_ログイン.json`）にする。
- 既存の設計書を直す場合は、そのJSONを使う。

### 2. 中身を確認する
```
sekkei show <file> --sheet 画面項目 --styles      # 番地・書式番号・値・空欄の一覧
sekkei show <file> --values                       # 値のあるセルだけ
```
- 出力の左端（例：`C4:J4`）が結合範囲。**値は結合の左上の番地（`C4`）に入れる**。
- `s3` などは書式番号。`（空欄）` は罫線付きの入力欄。

### 3. 値を入れる
少ないとき：
```
sekkei set <file> "表紙!G4=SCR-001" "画面項目!C4=ユーザーID"
```
多いとき（推奨）：`{"シート名!番地": 値}` のJSONを標準入力で渡す。数値は数値のまま入る。
```powershell
@'
{ "画面項目!A4": 1, "画面項目!C4": "ユーザーID", "画面項目!K4": "テキスト", "画面項目!O4": 20 }
'@ | sekkei set <file> --stdin
```
- セル内の改行は `\n`。改行を入れるセルは折り返し（`wrap: true`）の書式にする。
- メタデータ（画面ID・作成者など）は `sekkei meta <file> 作成者=山田` で設定する。表紙のセルとメタデータの両方に入れる。

### 4. 書式を変える
```
sekkei style <file> --range "画面項目!A7:AN7" --set strike=true --set color=#FF0000
sekkei style <file> --range "画面項目!A3:AN3" --set bg=#FFF2CC
```
- 範囲内の各セルの書式に指定した項目だけを足す（同じ書式は自動で使い回す）。結合で隠れるセルは自動で飛ばす。
- 項目：`b` `i` `u` `strike` `wrap`（true/false）、`color` `bg`（#RRGGBB）、`size`、`font`、`align`（left/center/right）、`valign`（top/middle/bottom）、`border` `border.t` `border.b` `border.l` `border.r`（thin など）。値を空にすると解除。
- `styles` をJSONで直接編集する必要はほとんどない。

### 5. 表の行が足りないとき
```
sekkei insert-rows <file> --sheet 画面項目 --at 24 --count 5 --copy-from 23
```
`--at` の行の上に挿入し、`--copy-from` の行（表の最終行）の書式と結合を写す。不要な行は `sekkei delete-rows`。

### 6. 確認する（必須）
```
sekkei validate <file>
sekkei render <file>          # JSONと同じ場所の <名前>.render フォルダにPNGを出力
```
- `render` の出力に書かれたPNGを **すべて Read で開き**、次の点を目で確認する：文字の切れ・重なり、表の罫線の欠け、空欄のまま残った入力欄、画像の位置。
- 画像には列名（A, B, …）と行番号が入っているので、番地を特定できる。
- 主な警告と直し方は [reference/checks.md](reference/checks.md)。

### 7. 仕上げる
- **新しく作った**設計書：`sekkei review <file> --status 未確認 --baseline`（今の値を「変更箇所」を比べる基準にする）
- **既存の設計書を直した**とき：`sekkei review <file> --status 未確認`（`--baseline` は付けない。付けると、人が確認するときにAIの変更点が見えなくなる）

## 方眼紙の作法
- テンプレートの方眼（1列 20px × 40列、1行 20px）を崩さない。**列幅は変えない**。
- 文字が収まらないときは、①文章を短くする、②結合範囲を広げる、③折り返し（`wrap: true`）にして行を高くするか縦に結合する、の順で直す。
- 見出しは書式2（太字・背景色・中央）、入力欄は書式3（罫線）、複数行は書式4（折り返し・上寄せ）を使う。新しい書式が必要なときだけ `styles` に追加する。
- 表は全セルに罫線を付ける。空いた行も罫線付きのまま残してよい。
- 画像は JSONと同じ場所の `<ファイル名>.assets/` に置き、`images` に `{ "src": "<ファイル名>.assets/画像.png", "anchor": "B4", "w": 幅, "h": 高さ }` を追加する。枠からはみ出さない大きさにする。

## 詳しい資料
- データ形式：[reference/format.md](reference/format.md)
- チェック項目と直し方：[reference/checks.md](reference/checks.md)
