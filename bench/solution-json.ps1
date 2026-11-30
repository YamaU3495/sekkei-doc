# 指摘6件を sekkei コマンドで正しく反映する手順（採点スクリプトの確認用・AIを使わない場合の参考時間）
# 使い方: pwsh bench/solution-json.ps1 -File <SCR-001_ログイン.json のコピー>
param([Parameter(Mandatory)] [string] $File)
$ErrorActionPreference = "Stop"
$sekkei = Join-Path (Split-Path $PSScriptRoot -Parent) "target\release\sekkei.exe"

& $sekkei insert-rows $File --sheet 画面項目 --at 6 --count 1 --copy-from 5
@'
{
  "画面項目!O5": 128,
  "画面項目!A6": 3, "画面項目!C6": "ワンタイムパスワード", "画面項目!K6": "テキスト", "画面項目!O6": 6, "画面項目!Q6": "○", "画面項目!X6": "SMSで送信",
  "画面項目!A7": 4, "画面項目!X7": "v1.1で廃止", "画面項目!A8": 5, "画面項目!A9": 6,
  "表紙!A9": "利用者がユーザーIDとパスワードで認証する画面。\n認証に成功するとメニュー画面（SCR-002）へ遷移する。\n5回続けて失敗した場合はアカウントをロックする。",
  "表紙!A18": "1.1", "表紙!D18": "2026-12-01", "表紙!I18": "レビュー指摘対応", "表紙!AF18": "山田"
}
'@ | & $sekkei set $File --stdin
& $sekkei style $File --range "画面項目!A7:AN7" --set strike=true --set color=#FF0000
& $sekkei style $File --range "画面項目!A3:AN3" --set bg=#FFF2CC
& $sekkei review $File --status 未確認
