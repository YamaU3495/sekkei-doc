# 設計書JSON（sekkei-doc/1）のデータ形式

Excel方眼紙の設計書を、**番地（A1形式）単位**で表すJSON。JSONスキーマは `schema/sekkei-doc.schema.json`。

## 全体
```json
{
  "format": "sekkei-doc/1",
  "meta":   { "画面ID": "SCR-001", "画面名": "ログイン", "作成者": "山田" },
  "review": { "status": "未確認", "unsure": { "表紙!G4": "理由" }, "baseline": { ... } },
  "sheets": [ { シート }, ... ]
}
```
| キー | 内容 |
|---|---|
| `format` | 必ず `"sekkei-doc/1"`。これでアプリが設計書JSONだと判断する |
| `meta` | 画面ID・作成者などのメタデータ。表示とは独立したキーと値（値は文字列・数値・真偽値） |
| `review.status` | `"未確認"` / `"確認中"` / `"確認済"` |
| `review.unsure` | 判断に迷った箇所。キーは「シート名!番地」、値は理由 |
| `review.baseline` | 変更箇所を比べる基準の値（`sekkei review --baseline` で作る。手で書かない） |

## シート
```json
{
  "name": "画面項目",
  "colWidth": 20, "rowHeight": 20, "gridlines": false,
  "colWidths": { "A": 30 }, "rowHeights": { "1": 32 },
  "hiddenCols": ["E"], "hiddenRows": [10],
  "styles": [ {}, { "b": true, "bg": "#DDEBF7", "align": "center", "border": { "t": "thin", "b": "thin", "l": "thin", "r": "thin" } } ],
  "cells":  { "A1": "題名", "C4": { "v": "ユーザーID", "s": 3 }, "C5": { "s": 3 } },
  "merges": [ "A1:AN1", "C4:J4" ],
  "images": [ { "src": "SCR-001_ログイン.assets/layout.png", "anchor": "B4", "dx": 0, "dy": 0, "w": 480, "h": 320 } ]
}
```
| キー | 内容 |
|---|---|
| `name` | シート名（1〜31文字、`[ ] : * ? / \` は使えない） |
| `colWidth` / `rowHeight` | 既定の列幅・行高（px）。方眼紙は 20 / 20。省略時は Excel と同じ 64 / 20 |
| `colWidths` / `rowHeights` | 列ごと（キーは列名）・行ごと（キーは行番号）の幅・高さ（px） |
| `hiddenCols` / `hiddenRows` | 非表示の列（列名）・行（行番号） |
| `gridlines` | 枠線（灰色のグリッド線）を表示するか。方眼紙は `false` |
| `styles` | 書式の一覧。セルからは番号で参照する。0番は `{}`（書式なし） |
| `cells` | セル。キーは番地（`$` は付けない） |
| `merges` | 結合範囲 |
| `images` | 画像 |

### セル
- 値だけ：`"D3": "文字"`、`"D4": 12`
- 書式付き：`"D3": { "v": "文字", "s": 2 }`
- 書式だけ（罫線付きの空欄など）：`"D3": { "s": 3 }`
- 値は文字列・数値・真偽値。数値は右寄せ、文字は左寄せになる（`align` で変えられる）。
- セル内の改行は `"\n"`。表示するには書式に `"wrap": true` が必要。

### 結合
- `"merges": ["C4:J4"]`。**値と書式は左上のセル（C4）に書く**。左上の書式（背景・罫線）が結合範囲全体に効く。
- 結合で隠れるセル（D4〜J4）に値を書いても表示されない（チェックで警告になる）。
- 結合範囲どうしを重ねない。

### 書式（styles の要素）
| キー | 内容 |
|---|---|
| `b` / `i` / `u` / `strike` | 太字 / 斜体 / 下線 / 取り消し線（true） |
| `color` / `bg` | 文字色 / 背景色（`"#RRGGBB"`） |
| `size` | 文字の大きさ（pt）。既定は 11 |
| `font` | フォント名。既定は游ゴシック |
| `align` | `"left"` / `"center"` / `"right"` |
| `valign` | `"top"` / `"middle"` / `"bottom"`（既定は bottom） |
| `wrap` | 折り返す（true） |
| `border` | 罫線 `{ "t": 上, "b": 下, "l": 左, "r": 右 }`。各辺は `"thin"` などの種類だけ書くか、`{ "style": "thin", "color": "#808080" }` |

罫線の種類：`thin`（細線）、`medium`（中線）、`thick`（太線）、`dashed`（破線）、`dotted`（点線）、`double`（二重線）、`hair`（極細線）

### 画像
| キー | 内容 |
|---|---|
| `src` | JSONファイルからの相対パス。`<ファイル名>.assets/` に置く（`..` や絶対パスは使えない） |
| `anchor` | 画像の左上を置くセル |
| `dx` / `dy` | セルの左上からのずれ（px） |
| `w` / `h` | 表示する大きさ（px） |

## 単位の目安
- 方眼紙の1マス：20px × 20px。40列で幅 800px（A4縦に収まる）。
- 11pt の文字：全角1文字 約15px。1マス（20px）に全角1文字。結合したマス数 −1 文字くらいが1行に収まる目安。
- 1行の高さ 20px に、11pt の文字が1行入る。
