# 取り込み・出力の確認用のテスト用Excel（5種類）を、実際のExcelをCOMで操作して作る。内容はすべて架空。
# 使い方: pwsh tools/make-fixtures.ps1   → fixtures/xlsx/*.xlsx と fixtures/expected/*.png（Excel自身の描画）
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$outDir = Join-Path $root "fixtures\xlsx"
New-Item -ItemType Directory -Force $outDir | Out-Null

function RGB($hex) { $r = [Convert]::ToInt32($hex.Substring(1, 2), 16); $g = [Convert]::ToInt32($hex.Substring(3, 2), 16); $b = [Convert]::ToInt32($hex.Substring(5, 2), 16); $r + $g * 256 + $b * 65536 }
function SetV($cell, $v) {
  # 関数の引数で受けたCOMオブジェクトは型変換がうまくいかないため、InvokeMember で直接設定する
  if ($v -is [int] -or $v -is [long]) { $v = [double]$v }
  $o = if ($cell -is [psobject]) { $cell.psobject.BaseObject } else { $cell }
  [void]$o.GetType().InvokeMember("Value2", [Reflection.BindingFlags]::SetProperty, $null, $o, @($v))
}
function Box($rng, [int]$weight = 2) { foreach ($e in 7, 8, 9, 10) { $b = $rng.Borders.Item($e); $b.LineStyle = 1; $b.Weight = $weight } }
function Grid($rng) { foreach ($e in 7, 8, 9, 10, 11, 12) { $b = $rng.Borders.Item($e); $b.LineStyle = 1; $b.Weight = 2 } }
function Head($rng) { $rng.Font.Bold = $true; $rng.Interior.Color = (RGB "#DDEBF7"); $rng.HorizontalAlignment = -4108; $rng.VerticalAlignment = -4108 }
function MergeRow($ws, [int]$r, $spans, $values, [switch]$header) {
  # spans: @(@(開始列, 終了列), ...)（1始まり）
  for ($i = 0; $i -lt $spans.Count; $i++) {
    $rng = $ws.Range($ws.Cells.Item($r, $spans[$i][0]), $ws.Cells.Item($r, $spans[$i][1]))
    [void]$rng.Merge()
    if ($null -ne $values -and $i -lt $values.Count -and $null -ne $values[$i]) { SetV $ws.Cells.Item($r, $spans[$i][0]) $values[$i] }
    Box $rng
    if ($header) { Head $rng } else { $rng.VerticalAlignment = -4108 }
  }
}
function Hogan($ws, [int]$cols = 40, [double]$chars = 2.5) { $ws.Cells.ColumnWidth = $chars; $ws.Cells.RowHeight = 15; $ws.Activate(); $script:excel.ActiveWindow.DisplayGridlines = $false }
function Save($wb, $name) {
  $wb.Worksheets.Item(1).Activate()
  $p = Join-Path $outDir $name
  if (Test-Path $p) { Remove-Item $p }
  $wb.SaveAs($p, 51); $wb.Close($false)
  # Excelは保存時にOfficeのユーザー名を書き込むので、保存後に消す
  & (Join-Path $PSScriptRoot "scrub-xlsx.ps1") $p | Out-Null
  Write-Output "作成: $p"
}
function NewBook([string[]]$names) {
  $wb = $script:excel.Workbooks.Add()
  while ($wb.Worksheets.Count -lt $names.Count) { [void]$wb.Worksheets.Add([Type]::Missing, $wb.Worksheets.Item($wb.Worksheets.Count)) }
  for ($i = 0; $i -lt $names.Count; $i++) { $wb.Worksheets.Item($i + 1).Name = $names[$i] }
  return , $wb
}

$script:excel = New-Object -ComObject Excel.Application
$excel.Visible = $false; $excel.DisplayAlerts = $false; $excel.ScreenUpdating = $false
try {
  # ---- 01 画面設計書（2シート、横の結合、罫線、背景色、太字、画像） ----
  $wb = NewBook @("表紙", "画面項目")
  $ws = $wb.Worksheets.Item(1); Hogan $ws
  $t = $ws.Range("A1:AN1"); [void]$t.Merge(); $ws.Range("A1").Value2 = "画面設計書"; $t.Font.Size = 16; $t.Font.Bold = $true; $t.HorizontalAlignment = -4108; $ws.Rows.Item(1).RowHeight = 24
  $rows = @(@("システム名", "在庫管理システム", "作成者", "佐藤"), @("画面ID", "INV-010", "作成日", "2026/10/01"), @("画面名", "在庫一覧", "版", "1.2"))
  for ($i = 0; $i -lt $rows.Count; $i++) {
    MergeRow $ws (3 + $i) @(, @(1, 6)) @($rows[$i][0]) -header; MergeRow $ws (3 + $i) @(, @(7, 20)) @($rows[$i][1])
    MergeRow $ws (3 + $i) @(, @(21, 26)) @($rows[$i][2]) -header; MergeRow $ws (3 + $i) @(, @(27, 40)) @($rows[$i][3])
  }
  $ws.Range("AA4").NumberFormat = "@"; $ws.Range("AA4").Value2 = "2026/10/01"; $ws.Range("AA5").NumberFormat = "@"; $ws.Range("AA5").Value2 = "1.2"
  $ws.Range("A8").Value2 = "画面イメージ"; $ws.Range("A8").Font.Bold = $true
  # 画像（Excelで描いた図形を画像として貼る代わりに、単色のPNGを作って貼る）
  Add-Type -AssemblyName System.Drawing
  $bmp = New-Object System.Drawing.Bitmap 320, 160
  $gr = [System.Drawing.Graphics]::FromImage($bmp); $gr.Clear([System.Drawing.Color]::FromArgb(230, 240, 250))
  $gr.DrawRectangle([System.Drawing.Pens]::SteelBlue, 10, 10, 299, 139); $gr.FillRectangle([System.Drawing.Brushes]::SteelBlue, 10, 10, 300, 24); $gr.Dispose()
  $png = Join-Path $env:TEMP "sekkei-fixture-layout.png"; $bmp.Save($png, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  $a = $ws.Range("B9"); [void]$ws.Shapes.AddPicture($png, 0, -1, $a.Left + 3, $a.Top + 3, 240, 120)
  $ws = $wb.Worksheets.Item(2); Hogan $ws
  $t = $ws.Range("A1:AN1"); [void]$t.Merge(); $ws.Range("A1").Value2 = "画面項目定義"; $t.Font.Size = 16; $t.Font.Bold = $true; $t.HorizontalAlignment = -4108; $ws.Rows.Item(1).RowHeight = 24
  $sp = @(@(1, 2), @(3, 10), @(11, 14), @(15, 16), @(17, 18), @(19, 40))
  MergeRow $ws 3 $sp @("No", "項目名", "種別", "桁数", "必須", "備考") -header
  $items = @(@(1, "商品コード", "テキスト", 13, "○", "JANコード"), @(2, "商品名", "ラベル", $null, "－", ""), @(3, "在庫数", "数値", 7, "－", "引当前の数"), @(4, "検索", "ボタン", $null, "－", ""))
  for ($i = 0; $i -lt 10; $i++) { MergeRow $ws (4 + $i) $sp $(if ($i -lt $items.Count) { $items[$i] } else { $null }) }
  Save $wb "01_画面設計書_在庫一覧.xlsx"

  # ---- 02 テーブル定義書（約300行、縦の結合、折り返し、文字色、取り消し線） ----
  $wb = NewBook @("カラム")
  $ws = $wb.Worksheets.Item(1); Hogan $ws
  $t = $ws.Range("A1:AN1"); [void]$t.Merge(); $ws.Range("A1").Value2 = "テーブル定義書（受注明細）"; $t.Font.Size = 14; $t.Font.Bold = $true
  $sp = @(@(1, 2), @(3, 9), @(10, 16), @(17, 20), @(21, 23), @(24, 40))
  MergeRow $ws 3 $sp @("No", "論理名", "物理名", "型", "長さ", "備考") -header
  $n = 300
  $data = New-Object 'object[,]' $n, 40
  for ($i = 0; $i -lt $n; $i++) {
    $data[$i, 0] = [double]($i + 1); $data[$i, 2] = "項目$($i + 1)"; $data[$i, 9] = "col_$('{0:D3}' -f ($i + 1))"; $data[$i, 16] = @("VARCHAR", "INT", "DATE", "DECIMAL")[$i % 4]; $data[$i, 20] = @("20", "", "", "12,2")[$i % 4]
  }
  $ws.Range($ws.Cells.Item(4, 1), $ws.Cells.Item(3 + $n, 40)).Value2 = $data
  foreach ($c in $sp) { $rng = $ws.Range($ws.Cells.Item(4, $c[0]), $ws.Cells.Item(3 + $n, $c[1])); [void]$rng.Merge($true); Grid $rng }
  # 備考を縦に結合（5〜7行目）し、折り返し
  [void]$ws.Range("X5:AN7").UnMerge(); [void]$ws.Range("X5:AN7").Merge()
  $ws.Range("X5").Value2 = "この3項目は旧システムとの互換のために残している。新規の画面では参照しないこと。"; $ws.Range("X5").WrapText = $true; $ws.Range("X5").VerticalAlignment = -4160; Box $ws.Range("X5:AN7")
  $ws.Range("C10:W10").Font.Strikethrough = $true; $ws.Range("C10:W10").Font.Color = (RGB "#FF0000"); $ws.Range("X10").Value2 = "v2で廃止"
  $ws.Range("C20").Font.Color = (RGB "#0070C0"); $ws.Range("C20").Font.Bold = $true
  Save $wb "02_テーブル定義書_受注明細.xlsx"

  # ---- 03 旧形式（列構成が違う、セル内の改行、行の高さの変更、非表示の列、散らばったメモ） ----
  $wb = NewBook @("画面仕様")
  $ws = $wb.Worksheets.Item(1)
  $ws.Cells.ColumnWidth = 3.5; $ws.Activate(); $excel.ActiveWindow.DisplayGridlines = $true
  $ws.Range("A1").Value2 = "画面仕様書（旧様式）"; $ws.Range("A1").Font.Size = 14; $ws.Range("A1").Font.Underline = 2
  $ws.Range("A3").Value2 = "画面番号"; $ws.Range("D3").Value2 = "OLD-003"; $ws.Range("A4").Value2 = "画面名称"; $ws.Range("D4").Value2 = "受注登録"
  $ws.Range("A6").Value2 = "No"; $ws.Range("B6").Value2 = "項目名称"; $ws.Range("G6").Value2 = "種別"; $ws.Range("J6").Value2 = "備考"
  Head $ws.Range("A6:P6"); Grid $ws.Range("A6:P9")
  SetV $ws.Range("A7") 1; $ws.Range("B7").Value2 = "得意先コード"; $ws.Range("G7").Value2 = "テキスト"; $ws.Range("J7").Value2 = "必須`n8桁"; $ws.Range("J7").WrapText = $true; $ws.Rows.Item(7).RowHeight = 30
  SetV $ws.Range("A8") 2; $ws.Range("B8").Value2 = "納期"; $ws.Range("G8").Value2 = "日付"; $ws.Range("J8").Value2 = "必ず入力（受注日以降）"
  $ws.Columns.Item("F").Hidden = $true; $ws.Range("F7").Value2 = "非表示の列の値"
  $ws.Range("R3").Value2 = "メモ：顧客確認待ち"; $ws.Range("R3").Interior.Color = (RGB "#FFF2CC"); $ws.Range("T12").Value2 = "※ 2025年版で見直し"; $ws.Range("T12").Font.Italic = $true
  Save $wb "03_旧形式_画面仕様書.xlsx"

  # ---- 04 数式入り（取り込み時に計算結果の値になることを確認） ----
  $wb = NewBook @("見積")
  $ws = $wb.Worksheets.Item(1)
  $ws.Range("A1").Value2 = "品目"; $ws.Range("B1").Value2 = "数量"; $ws.Range("C1").Value2 = "単価"; $ws.Range("D1").Value2 = "金額"; Head $ws.Range("A1:D1")
  $items = @(@("設計", 10, 50000), @("開発", 20, 60000), @("試験", 8, 45000))
  for ($i = 0; $i -lt 3; $i++) { $r = 2 + $i; $ws.Cells.Item($r, 1).Value2 = $items[$i][0]; SetV $ws.Cells.Item($r, 2) $items[$i][1]; SetV $ws.Cells.Item($r, 3) $items[$i][2]; $ws.Cells.Item($r, 4).Formula = "=B$r*C$r" }
  $ws.Range("A5").Value2 = "合計"; $ws.Range("D5").Formula = "=SUM(D2:D4)"; $ws.Range("D5").Font.Bold = $true
  $ws.Range("C2:D5").NumberFormat = "#,##0"; $ws.Range("A6").Value2 = "作成日"; $ws.Range("B6").Formula = "=DATE(2026,11,30)"; $ws.Range("B6").NumberFormat = "yyyy/mm/dd"
  Grid $ws.Range("A1:D5"); $ws.Columns.Item("A").ColumnWidth = 12
  Save $wb "04_数式入り_見積.xlsx"

  # ---- 05 大きいシート（200列×1,000行） ----
  $wb = NewBook @("大きい")
  $ws = $wb.Worksheets.Item(1)
  $data = New-Object 'object[,]' 1000, 200
  for ($r = 0; $r -lt 1000; $r++) { for ($c = 0; $c -lt 200; $c += 7) { $data[$r, $c] = "R$($r + 1)C$($c + 1)" } }
  $ws.Range($ws.Cells.Item(1, 1), $ws.Cells.Item(1000, 200)).Value2 = $data
  Head $ws.Range($ws.Cells.Item(1, 1), $ws.Cells.Item(1, 200))
  Save $wb "05_大きいシート.xlsx"
}
finally {
  $excel.Quit()
  [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($excel)
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}

# Excel自身の描画（正解画像）。大きいシートは対象外
foreach ($f in Get-ChildItem $outDir -Filter "*.xlsx" | Where-Object { $_.Name -notlike "05_*" }) {
  & (Join-Path $PSScriptRoot "xlsx-snapshot.ps1") -Xlsx $f.FullName -OutDir (Join-Path $root "fixtures\expected")
}
