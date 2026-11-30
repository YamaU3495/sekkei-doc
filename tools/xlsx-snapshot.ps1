# Excel 自身に描画させた画像（シートごとのPNG）を作る。sekkei render の結果と見比べるための正解画像。
# 使い方: pwsh tools/xlsx-snapshot.ps1 -Xlsx <file.xlsx> -OutDir <フォルダ>
param(
  [Parameter(Mandatory)] [string] $Xlsx,
  [Parameter(Mandatory)] [string] $OutDir
)
$ErrorActionPreference = "Stop"
$Xlsx = (Resolve-Path $Xlsx).Path
New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$stem = [System.IO.Path]::GetFileNameWithoutExtension($Xlsx)

$excel = New-Object -ComObject Excel.Application
$excel.Visible = $false
$excel.DisplayAlerts = $false
try {
  $wb = $excel.Workbooks.Open($Xlsx, 0, $true)  # 読み取り専用で開く
  foreach ($ws in $wb.Worksheets) {
    $ws.Activate()
    # 値・書式・結合・画像を含む範囲
    $used = $ws.UsedRange
    $lastRow = $used.Row + $used.Rows.Count - 1
    $lastCol = $used.Column + $used.Columns.Count - 1
    foreach ($shp in $ws.Shapes) {
      $lastRow = [Math]::Max($lastRow, $shp.BottomRightCell.Row)
      $lastCol = [Math]::Max($lastCol, $shp.BottomRightCell.Column)
    }
    $rng = $ws.Range($ws.Cells.Item(1, 1), $ws.Cells.Item($lastRow, $lastCol))
    # 画面の見た目どおりに絵としてコピーし、同じ大きさのグラフに貼って書き出す
    [void]$rng.CopyPicture(1, 2)
    $co = $ws.ChartObjects().Add(0, 0, $rng.Width, $rng.Height)
    $co.Activate()
    Start-Sleep -Milliseconds 200
    [void]$co.Chart.Paste()
    $png = Join-Path $OutDir ("{0}_{1}_excel.png" -f $stem, $ws.Name)
    [void]$co.Chart.Export($png)
    $co.Delete()
    Write-Output "画像: $png（A1:$($rng.Cells.Item($rng.Cells.Count).Address($false, $false))）"
  }
  $wb.Close($false)
}
finally {
  $excel.Quit()
  [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($excel)
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}
