# 比較測定の元になる画面設計書「SCR-001 ログイン」を作る。
#   設計書JSON：sekkei new / set で作る
#   Excel     ：同じ内容を Excel の COM で作る（tools/json-to-xlsx-com.ps1）
# 使い方: pwsh bench/make-base.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$sekkei = Join-Path $root "target\debug\sekkei.exe"
$base = Join-Path $PSScriptRoot "base"
$json = Join-Path $base "SCR-001_ログイン.json"
New-Item -ItemType Directory -Force $base | Out-Null

& $sekkei new -t 画面設計書 $json --force --meta 画面ID=SCR-001 --meta 画面名=ログイン --meta システム名=受発注管理システム --meta 作成者=山田
@'
{
  "表紙!G3": "受発注管理システム", "表紙!AA3": "山田",
  "表紙!G4": "SCR-001", "表紙!AA4": "2026-11-20",
  "表紙!G5": "ログイン", "表紙!AA5": "山田",
  "表紙!G6": "1.0", "表紙!AA6": "2026-11-20",
  "表紙!A9": "利用者がユーザーIDとパスワードで認識する画面。\n認識に成功するとメニュー画面（SCR-002）へ遷移する。\n5回続けて失敗した場合はアカウントをロックする。",
  "表紙!A17": "1.0", "表紙!D17": "2026-11-20", "表紙!I17": "新規作成", "表紙!AF17": "山田",
  "画面項目!A4": 1, "画面項目!C4": "ユーザーID", "画面項目!K4": "テキスト", "画面項目!O4": 20, "画面項目!Q4": "○", "画面項目!X4": "半角英数字",
  "画面項目!A5": 2, "画面項目!C5": "パスワード", "画面項目!K5": "パスワード", "画面項目!O5": 64, "画面項目!Q5": "○", "画面項目!X5": "マスク表示",
  "画面項目!A6": 3, "画面項目!C6": "ログイン状態を保持", "画面項目!K6": "チェック", "画面項目!Q6": "－", "画面項目!S6": "OFF",
  "画面項目!A7": 4, "画面項目!C7": "ログイン", "画面項目!K7": "ボタン", "画面項目!Q7": "－", "画面項目!X7": "押下で認証処理を行う",
  "画面項目!A8": 5, "画面項目!C8": "パスワードを忘れた方", "画面項目!K8": "リンク", "画面項目!Q8": "－", "画面項目!X8": "SCR-090へ遷移",
  "イベント!A4": 1, "イベント!C4": "ログイン押下", "イベント!K4": "ログイン", "イベント!Q4": "入力チェック後、認証APIを呼び出す。成功時はメニュー画面へ遷移する。",
  "イベント!A5": 2, "イベント!C5": "リンク押下", "イベント!K5": "パスワードを忘れた方", "イベント!Q5": "パスワード再設定画面へ遷移する。"
}
'@ | & $sekkei set $json --stdin
& $sekkei review $json --status 確認済 --baseline
& $sekkei validate $json
if ($LASTEXITCODE -ne 0) { throw "元の設計書JSONに問題があります" }

& (Join-Path $root "tools\json-to-xlsx-com.ps1") -Json $json -Out (Join-Path $base "SCR-001_ログイン.xlsx")
