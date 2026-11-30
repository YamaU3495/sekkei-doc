# ※ 注意（実行する前に読むこと）
#   - このスクリプトは Claude に Bash / PowerShell の実行を「確認なし」で許可して動かします。
#     使い捨ての環境（仮想マシンやサンドボックスなど）で実行してください。
#   - 測定の途中で起動した Excel は、保存せずに強制終了します。開いている Excel は事前に閉じてください。
#   - 実行には Claude の利用量（費用）がかかります。

# 比較測定：同じレビュー指摘を、Claude（Sonnet・effort medium）に
#   com    : Excel を COM で修正
#   python : Excel を openpyxl で修正
#   json   : 設計書JSON を sekkei コマンドで修正
# させ、所要時間・ターン数・トークン数・費用・正しく直せた指摘の数を記録する。
# 使い方: pwsh bench/run.ps1 [-Reps 3] [-Conditions com,python,json]
param(
  [int] $Reps = 3,
  [string[]] $Conditions = @("com", "python", "json"),
  [int] $TimeoutMin = 20,
  [string] $Model = "sonnet",
  [string] $Effort = "medium"
)
$ErrorActionPreference = "Stop"
$bench = $PSScriptRoot
$root = Split-Path $bench -Parent
$sekkeiDir = Join-Path $root "target\release"
if (-not (Test-Path (Join-Path $sekkeiDir "sekkei.exe"))) { throw "先に cargo build --release -p sekkei-cli を実行してください" }
$runId = Get-Date -Format "yyyyMMdd-HHmmss"
$runRoot = Join-Path $bench "runs\$runId"
$resultsDir = Join-Path $bench "results"
New-Item -ItemType Directory -Force $runRoot, $resultsDir | Out-Null
$jsonl = Join-Path $resultsDir "$runId.jsonl"
$claude = (Get-Command claude).Source

for ($rep = 1; $rep -le $Reps; $rep++) {
  # 時間帯による偏りを減らすため、回ごとに順番をずらす
  $order = for ($k = 0; $k -lt $Conditions.Count; $k++) { $Conditions[($k + $rep - 1) % $Conditions.Count] }
  foreach ($cond in $order) {
    $dir = Join-Path $runRoot "$cond-$rep"
    New-Item -ItemType Directory -Force $dir | Out-Null
    Copy-Item (Join-Path $bench "review.md") $dir
    if ($cond -eq "json") {
      $file = Join-Path $dir "SCR-001_ログイン.json"
      Copy-Item (Join-Path $bench "base\SCR-001_ログイン.json") $file
      $skillDst = Join-Path $dir ".claude\skills"
      New-Item -ItemType Directory -Force $skillDst | Out-Null
      Copy-Item (Join-Path $root ".claude\skills\sekkei-doc") $skillDst -Recurse
    } else {
      $file = Join-Path $dir "SCR-001_ログイン.xlsx"
      Copy-Item (Join-Path $bench "base\SCR-001_ログイン.xlsx") $file
    }
    $prompt = Get-Content (Join-Path $bench "prompts\$cond.md") -Raw -Encoding utf8

    $excelBefore = @(Get-Process EXCEL -ErrorAction SilentlyContinue | ForEach-Object Id)
    $psi = [System.Diagnostics.ProcessStartInfo]::new($claude)
    foreach ($a in @("-p", $prompt, "--model", $Model, "--effort", $Effort, "--output-format", "json", "--no-session-persistence",
        "--allowedTools", "Read", "Write", "Edit", "Glob", "Grep", "Bash", "PowerShell")) { $psi.ArgumentList.Add($a) }
    $psi.WorkingDirectory = $dir
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.RedirectStandardInput = $true
    $psi.UseShellExecute = $false
    $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $psi.Environment["PATH"] = "$sekkeiDir;" + $env:PATH

    Write-Host ("[{0}] {1} {2}回目 開始" -f (Get-Date -Format HH:mm:ss), $cond, $rep)
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = [System.Diagnostics.Process]::Start($psi)
    $p.StandardInput.Close()
    $outTask = $p.StandardOutput.ReadToEndAsync()
    $errTask = $p.StandardError.ReadToEndAsync()
    $timedOut = -not $p.WaitForExit($TimeoutMin * 60 * 1000)
    if ($timedOut) { $p.Kill($true) }
    $sw.Stop()
    $stdout = $outTask.Result
    Set-Content (Join-Path $dir "claude-output.json") $stdout -Encoding utf8
    Set-Content (Join-Path $dir "claude-stderr.txt") $errTask.Result -Encoding utf8

    # COM の作業で残った Excel を閉じる（測定前から動いていたものは触らない）
    Get-Process EXCEL -ErrorAction SilentlyContinue | Where-Object { $excelBefore -notcontains $_.Id } | Stop-Process -Force

    $r = $null
    try { $r = $stdout | ConvertFrom-Json } catch {}
    $check = $null
    try { $check = (python (Join-Path $bench "check.py") $file) -join "`n" | ConvertFrom-Json } catch {}
    $valid = $null
    if ($cond -eq "json") { & (Join-Path $sekkeiDir "sekkei.exe") validate $file | Out-Null; $valid = $LASTEXITCODE }

    $rec = [ordered]@{
      run = $runId; condition = $cond; rep = $rep; timed_out = $timedOut
      wall_s = [Math]::Round($sw.Elapsed.TotalSeconds, 1)
      duration_ms = $r.duration_ms; duration_api_ms = $r.duration_api_ms; num_turns = $r.num_turns
      cost_usd = $r.total_cost_usd; is_error = $r.is_error
      input_tokens = $r.usage.input_tokens; output_tokens = $r.usage.output_tokens
      cache_read_tokens = $r.usage.cache_read_input_tokens; cache_creation_tokens = $r.usage.cache_creation_input_tokens
      score = $check.score; intact = $check.intact; items = $check.items; validate_exit = $valid
      result = $r.result
    }
    ($rec | ConvertTo-Json -Depth 6 -Compress) | Add-Content $jsonl -Encoding utf8
    Write-Host ("[{0}] {1} {2}回目 終了: {3}秒 / {4}ターン / 正解 {5}/6 / 費用 {6} USD" -f (Get-Date -Format HH:mm:ss), $cond, $rep, $rec.wall_s, $rec.num_turns, $rec.score, $rec.cost_usd)
  }
}
python (Join-Path $bench "summarize.py") $jsonl
