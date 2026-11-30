# .xlsx の文書プロパティ（作成者・最終更新者・会社名・管理者）を空にする。
# Excel は保存するときに Application.UserName（Officeのユーザー名＝実名のことが多い）を書き込むため、
# 保存した後のファイルを直接書き換えて消す。公開リポジトリにExcelを入れる前に必ず通すこと。
# 使い方: pwsh tools/scrub-xlsx.ps1 <file.xlsx> [...]        （-Check を付けると、書き換えずに確認だけ行う）
param(
  [Parameter(Mandatory, ValueFromRemainingArguments)] [string[]] $Files,
  [switch] $Check
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression
$pattern = '<(dc:creator|cp:lastModifiedBy|Company|Manager)>[^<]+</\1>'
$bad = 0
foreach ($f in $Files) {
  $path = (Resolve-Path -LiteralPath $f).Path
  $zip = [System.IO.Compression.ZipFile]::Open($path, $(if ($Check) { "Read" } else { "Update" }))
  try {
    # このスクリプトでは消せない個人情報の入れ物（コメントの作成者・人物情報・ユーザー定義のプロパティ）
    $other = $zip.Entries | Where-Object { $_.FullName -match '^xl/comments\d*\.xml$|^xl/persons/|^xl/threadedComments/|^docProps/custom\.xml$' }
    if ($other) { Write-Output "要確認（手で消してください）: $f ($(($other.FullName) -join ', '))"; $bad++ }
    foreach ($name in "docProps/core.xml", "docProps/app.xml") {
      $entry = $zip.GetEntry($name)
      if (-not $entry) { continue }
      $reader = [System.IO.StreamReader]::new($entry.Open())
      $xml = $reader.ReadToEnd(); $reader.Close()
      if ($xml -notmatch $pattern) { continue }
      if ($Check) { Write-Output "個人情報あり: $f ($name)"; $bad++; continue }
      $clean = [regex]::Replace($xml, $pattern, '<$1></$1>')
      $entry.Delete()
      $new = $zip.CreateEntry($name)
      $w = [System.IO.StreamWriter]::new($new.Open(), [System.Text.UTF8Encoding]::new($false))
      $w.Write($clean); $w.Close()
      Write-Output "消しました: $f ($name)"
    }
  } finally { $zip.Dispose() }
}
if ($bad -gt 0) { exit 1 }
