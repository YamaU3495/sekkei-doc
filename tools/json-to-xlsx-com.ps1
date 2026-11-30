# 設計書JSON を、Excel の COM で .xlsx にする（Excelが保存した本物のファイルを作るため）。
# 比較測定の元ファイル作りと、sekkei export の見比べ用。
# 使い方: pwsh tools/json-to-xlsx-com.ps1 -Json <in.json> -Out <out.xlsx>
param(
  [Parameter(Mandatory)] [string] $Json,
  [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = "Stop"
$Json = (Resolve-Path $Json).Path
$Out = [System.IO.Path]::GetFullPath($Out)
$jsonDir = Split-Path $Json -Parent
$doc = Get-Content $Json -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable

# Excel の定数
$xlEdge = @{ t = 8; b = 9; l = 7; r = 10 }
$lineStyle = @{ thin = @(1, 2); medium = @(1, -4138); thick = @(1, 4); dashed = @(-4115, 2); dotted = @(-4118, 2); double = @(-4119, 4); hair = @(1, 1) }
$hAlign = @{ left = -4131; center = -4108; right = -4152 }
$vAlign = @{ top = -4160; middle = -4108; bottom = -4107 }

function ColorToExcel([string] $hex) {
  $r = [Convert]::ToInt32($hex.Substring(1, 2), 16); $g = [Convert]::ToInt32($hex.Substring(3, 2), 16); $b = [Convert]::ToInt32($hex.Substring(5, 2), 16)
  return $r + $g * 256 + $b * 65536
}

function ApplyStyle($range, $st) {
  if (-not $st -or $st.Count -eq 0) { return }
  $f = $range.Font
  if ($st.b) { $f.Bold = $true }
  if ($st.i) { $f.Italic = $true }
  if ($st.u) { $f.Underline = 2 }
  if ($st.strike) { $f.Strikethrough = $true }
  if ($st.color) { $f.Color = ColorToExcel $st.color }
  if ($st.size) { $f.Size = $st.size }
  if ($st.font) { $f.Name = $st.font }
  if ($st.bg) { $range.Interior.Color = ColorToExcel $st.bg }
  if ($st.align) { $range.HorizontalAlignment = $hAlign[$st.align] }
  if ($st.valign) { $range.VerticalAlignment = $vAlign[$st.valign] }
  if ($st.wrap) { $range.WrapText = $true }
  if ($st.border) {
    foreach ($side in "t", "b", "l", "r") {
      $v = $st.border[$side]
      if (-not $v) { continue }
      $name = if ($v -is [string]) { $v } else { $v.style }
      $edge = $range.Borders.Item($xlEdge[$side])
      $edge.LineStyle = $lineStyle[$name][0]
      $edge.Weight = $lineStyle[$name][1]
      if ($v -isnot [string] -and $v.color) { $edge.Color = ColorToExcel $v.color }
    }
  }
}

$excel = New-Object -ComObject Excel.Application
$excel.Visible = $false
$excel.DisplayAlerts = $false
$excel.ScreenUpdating = $false
try {
  $wb = $excel.Workbooks.Add()
  # 列幅の換算（文字数 → px）を、この環境のExcelで測る
  $probe = $wb.Worksheets.Item(1)
  $probe.Columns.Item(1).ColumnWidth = 2; $p2 = $probe.Columns.Item(1).Width * 96 / 72
  $probe.Columns.Item(1).ColumnWidth = 10; $p10 = $probe.Columns.Item(1).Width * 96 / 72
  function PxToChars([double] $px) { return [Math]::Max([double]0, 2 + ($px - $p2) * 8 / ($p10 - $p2)) }
  # 設定した幅を読み直し、目標の px になるまで補正する（Excelは幅を画素単位に丸めるため）
  function SetColWidth($col, [double] $px) {
    $chars = PxToChars $px
    for ($k = 0; $k -lt 6; $k++) {
      $col.ColumnWidth = $chars
      $script:lastChars = [double]$chars
      $got = [Math]::Round($col.Width * 96 / 72)
      if ($got -eq [Math]::Round($px)) { return }
      $chars = [Math]::Max([double]0, $chars + ($px - $got) * 8 / ($p10 - $p2) * 0.5)
    }
  }

  while ($wb.Worksheets.Count -lt $doc.sheets.Count) { [void]$wb.Worksheets.Add([Type]::Missing, $wb.Worksheets.Item($wb.Worksheets.Count)) }
  for ($i = 0; $i -lt $doc.sheets.Count; $i++) {
    $sh = $doc.sheets[$i]
    $ws = $wb.Worksheets.Item($i + 1)
    $ws.Name = $sh.name
    $styles = @($sh.styles)
    $cells = $sh.cells
    $merges = @($sh.merges | Where-Object { $_ })

    # 列幅・行高
    $cw = if ($sh.colWidth) { $sh.colWidth } else { 64 }
    $rh = if ($sh.rowHeight) { $sh.rowHeight } else { 20 }
    SetColWidth $ws.Columns.Item(1) $cw
    $ws.Cells.ColumnWidth = $script:lastChars
    $ws.Cells.RowHeight = $rh * 0.75
    if ($sh.colWidths) { foreach ($k in $sh.colWidths.Keys) { SetColWidth $ws.Columns.Item($k) $sh.colWidths[$k] } }
    if ($sh.rowHeights) { foreach ($k in $sh.rowHeights.Keys) { $ws.Rows.Item([int]$k).RowHeight = $sh.rowHeights[$k] * 0.75 } }
    foreach ($c in @($sh.hiddenCols)) { if ($c) { $ws.Columns.Item($c).Hidden = $true } }
    foreach ($r in @($sh.hiddenRows)) { if ($r) { $ws.Rows.Item([int]$r).Hidden = $true } }

    # 結合の左上 → 範囲
    $mergeOf = @{}
    foreach ($m in $merges) { $mergeOf[$m.Split(":")[0]] = $m }

    # 値と書式
    if ($cells) {
      foreach ($addr in $cells.Keys) {
        $c = $cells[$addr]
        $v = $null; $s = $null
        if ($c -is [System.Collections.IDictionary]) { $v = $c["v"]; $s = $c["s"] } else { $v = $c }
        # if 式の結果でRangeを受けると1セルずつに分解されるため、番地を決めてから取る
        $targetAddr = if ($mergeOf.ContainsKey($addr)) { $mergeOf[$addr] } else { $addr }
        $target = $ws.Range($targetAddr)
        if ($null -ne $s) { ApplyStyle $target $styles[$s] }
        if ($null -ne $v -and "$v" -ne "") {
          if ($v -is [string]) {
            # 数値や日付に見える文字は、文字のまま入れる（先頭の ' は表示されない）
            if ($v -match '^[\d\s\-\/\.:+%,]+$' -or $v -match '^[=+\-@]') { $v = "'" + $v }
            $ws.Range($addr).Value2 = $v.Replace("`r`n", "`n")
          } elseif ($v -is [bool]) {
            $ws.Range($addr).Value2 = $v
          } else {
            # Int64 はCOMにそのまま渡せないため double にする
            $ws.Range($addr).Value2 = [double]$v
          }
        }
      }
    }
    foreach ($m in $merges) { [void]$ws.Range($m).Merge() }

    # 画像
    foreach ($im in @($sh.images)) {
      if (-not $im) { continue }
      $a = $ws.Range($im.anchor)
      # sekkei validate と同じ規則：「/」区切りの通常の名前だけ。JSONのフォルダの外は読まない
      if ($im.src -notmatch '^[^\\/:]+(/[^\\/:]+)*$' -or ($im.src -split '/') -contains '..' -or ($im.src -split '/') -contains '.') { throw "画像のパスが安全ではありません: $($im.src)" }
      $file = [System.IO.Path]::GetFullPath((Join-Path $jsonDir $im.src))
      if (-not $file.StartsWith([System.IO.Path]::GetFullPath($jsonDir).TrimEnd('\') + '\')) { throw "画像のパスがJSONのフォルダの外を指しています: $($im.src)" }
      $dx = if ($im.dx) { $im.dx } else { 0 }; $dy = if ($im.dy) { $im.dy } else { 0 }
      [void]$ws.Shapes.AddPicture($file, 0, -1, $a.Left + $dx * 0.75, $a.Top + $dy * 0.75, $im.w * 0.75, $im.h * 0.75)
    }

    # 枠線の表示（ウィンドウの設定なので、シートを選んでから変える）
    $ws.Activate()
    $excel.ActiveWindow.DisplayGridlines = ($sh.gridlines -ne $false)
    [void]$ws.Range("A1").Select()
  }
  $wb.Worksheets.Item(1).Activate()
  if (Test-Path $Out) { Remove-Item $Out }
  $wb.SaveAs($Out, 51)
  $wb.Close($false)
  # Excelは保存時にOfficeのユーザー名を書き込むので、保存後に消す
  & (Join-Path $PSScriptRoot "scrub-xlsx.ps1") $Out | Out-Null
  Write-Output "作成しました: $Out"
}
finally {
  $excel.Quit()
  [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($excel)
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}
