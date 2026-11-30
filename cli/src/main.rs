mod edit;
mod render;

use clap::{Parser, Subcommand};
use sekkei_core::validate::{Level, Report};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// 設計書JSON（sekkei-doc）を作成・検証・画像化・Excel変換するツール
#[derive(Parser)]
#[command(name = "sekkei", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// テンプレートから新しい設計書JSONを作る
    New {
        /// テンプレート名（`sekkei templates` で一覧）または テンプレートのJSONファイル
        #[arg(long, short)]
        template: String,
        /// 作成するファイル
        file: PathBuf,
        /// メタデータを設定する（例: --meta 画面ID=SCR-001）
        #[arg(long, value_name = "キー=値")]
        meta: Vec<String>,
        /// 既にファイルがあっても上書きする
        #[arg(long)]
        force: bool,
    },
    /// 組み込みのテンプレートの一覧
    Templates,
    /// 設計書JSONを Excel（.xlsx）に出力する（値・書式・結合・列幅・画像）
    Export {
        /// 出力する設計書JSON
        json: PathBuf,
        /// 作成するExcelファイル（省略時は同じ場所に同じ名前の .xlsx）
        xlsx: Option<PathBuf>,
        /// 既にファイルがあっても上書きする
        #[arg(long)]
        force: bool,
    },
    /// Excel（.xlsx）を設計書JSONに変換する（値・書式・結合・列幅・画像。数式は計算結果の値になる）
    Import {
        /// 変換するExcelファイル
        xlsx: PathBuf,
        /// 作成する設計書JSON（省略時は同じ場所に同じ名前の .json）
        json: Option<PathBuf>,
        /// 既にファイルがあっても上書きする
        #[arg(long)]
        force: bool,
    },
    /// シートの中身を番地付きで表示する（JSON全体を読まずに中身を確認するため）
    Show {
        file: PathBuf,
        /// 対象のシート名（省略時は全シート）
        #[arg(long)]
        sheet: Option<String>,
        /// この範囲だけ表示する（例: A1:AN20）
        #[arg(long)]
        range: Option<String>,
        /// 値のあるセルだけ表示する
        #[arg(long)]
        values: bool,
        /// 書式の一覧も表示する
        #[arg(long)]
        styles: bool,
    },
    /// セルに値を設定する（書式はそのまま）。「シート名!番地=値」を並べる。
    /// まとめて設定するときは --stdin で {"シート名!番地": 値, ...} のJSONを渡す（数値はそのまま数値になる）
    Set {
        file: PathBuf,
        /// 「シート名!D3=値」（--sheet を付ければ「D3=値」）
        #[arg(value_name = "番地=値")]
        assigns: Vec<String>,
        #[arg(long)]
        sheet: Option<String>,
        /// 標準入力からJSONで受け取る
        #[arg(long)]
        stdin: bool,
    },
    /// 範囲の書式を一部だけ変える（例: --range "画面項目!A6:AN6" --set strike=true --set color=#FF0000）。
    /// 項目: b, i, u, strike, wrap（true/false）、color, bg（#RRGGBB）、size、font、align、valign、border / border.t など（thin 等）。値を空にすると解除
    Style {
        file: PathBuf,
        /// 対象の範囲（「シート名!A1:C3」。複数可）
        #[arg(long = "range", value_name = "シート名!範囲", required = true)]
        ranges: Vec<String>,
        /// 変える書式（「項目=値」。複数可）
        #[arg(long = "set", value_name = "項目=値", required = true)]
        set: Vec<String>,
    },
    /// メタデータを設定する（「キー=値」。値を空にすると削除）
    Meta {
        file: PathBuf,
        #[arg(value_name = "キー=値", required = true)]
        assigns: Vec<String>,
    },
    /// レビュー情報を設定する（状態・要確認・変更箇所の基準）
    Review {
        file: PathBuf,
        /// 状態（未確認 / 確認中 / 確認済）
        #[arg(long)]
        status: Option<String>,
        /// 今の値を、変更箇所を比べる基準にする（作成・修正を終えたときに付ける）
        #[arg(long)]
        baseline: bool,
        /// 要確認を追加する（「シート名!番地=理由」）
        #[arg(long, value_name = "シート名!番地=理由")]
        unsure: Vec<String>,
        /// 要確認を取り消す（「シート名!番地」）
        #[arg(long, value_name = "シート名!番地")]
        clear_unsure: Vec<String>,
    },
    /// 行を挿入する（下の行・結合・画像はずれる）。--copy-from の行の書式と結合を新しい行に写す
    InsertRows {
        file: PathBuf,
        #[arg(long)]
        sheet: String,
        /// この行の上に挿入する（1始まり）
        #[arg(long)]
        at: u32,
        /// 挿入する行数
        #[arg(long, default_value_t = 1)]
        count: u32,
        /// 書式と結合を写す元の行（1始まり。表の行を増やすときは表の最終行を指定）
        #[arg(long)]
        copy_from: Option<u32>,
    },
    /// 行を削除する（下の行は上に詰める）
    DeleteRows {
        file: PathBuf,
        #[arg(long)]
        sheet: String,
        /// 削除を始める行（1始まり）
        #[arg(long)]
        at: u32,
        #[arg(long, default_value_t = 1)]
        count: u32,
    },
    /// 設計書JSONの形式をチェックする（終了コード 0=問題なし / 1=エラーあり / 2=警告のみ）
    Validate {
        /// 対象の設計書JSON（複数可）
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// 結果をJSONで出力する
        #[arg(long)]
        json: bool,
    },
    /// シートをPNGにし、見た目チェック（文字の切れ・はみ出し・画像の重なり）を行う
    /// （終了コード 0=問題なし / 1=エラー / 2=見た目の警告あり）
    Render {
        /// 対象の設計書JSON
        file: PathBuf,
        /// 対象のシート名（省略時は全シート）
        #[arg(long)]
        sheet: Option<String>,
        /// 画像の出力先フォルダ（省略時は JSON と同じ場所の .render フォルダ）
        #[arg(long)]
        out: Option<PathBuf>,
        /// 列名・行番号の見出しを付けない
        #[arg(long)]
        no_headers: bool,
        /// 結果をJSONで出力する
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Validate { files, json } => Ok(cmd_validate(&files, json)),
        Command::Render { file, sheet, out, no_headers, json } => Ok(cmd_render(&file, sheet.as_deref(), out, !no_headers, json)),
        Command::New { template, file, meta, force } => edit::cmd_new(&template, &file, &meta, force),
        Command::Import { xlsx, json, force } => edit::cmd_import(&xlsx, json, force),
        Command::Export { json, xlsx, force } => edit::cmd_export(&json, xlsx, force),
        Command::Templates => {
            for n in sekkei_core::templates::names() {
                println!("{n}");
            }
            Ok(0)
        }
        Command::Show { file, sheet, range, values, styles } => edit::cmd_show(&file, sheet.as_deref(), range.as_deref(), values, styles),
        Command::Set { file, assigns, sheet, stdin } => edit::cmd_set(&file, &assigns, sheet.as_deref(), stdin),
        Command::Meta { file, assigns } => edit::cmd_meta(&file, &assigns),
        Command::Style { file, ranges, set } => edit::cmd_style(&file, &ranges, &set),
        Command::Review { file, status, baseline, unsure, clear_unsure } => edit::cmd_review(&file, status.as_deref(), baseline, &unsure, &clear_unsure),
        Command::InsertRows { file, sheet, at, count, copy_from } => edit::cmd_rows(&file, &sheet, at, count, copy_from, true),
        Command::DeleteRows { file, sheet, at, count } => edit::cmd_rows(&file, &sheet, at, count, None, false),
    };
    match result {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("エラー: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn cmd_render(file: &Path, sheet: Option<&str>, out: Option<PathBuf>, headers: bool, json: bool) -> i32 {
    // 形式のエラーがあると描画できないので、先にチェックする
    let report = sekkei_core::validate::validate_file(file);
    if report.errors() > 0 {
        eprintln!("形式のエラーがあるため描画できません。先に `sekkei validate {}` で直してください", file.display());
        cmd_validate(&[file.to_path_buf()], json);
        return 1;
    }
    let out = out.unwrap_or_else(|| {
        let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        file.parent().unwrap_or(Path::new(".")).join(format!("{stem}.render"))
    });
    let results = match render::render(file, sheet, &out, headers) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("描画できませんでした: {e:#}");
            return 1;
        }
    };
    let issues: usize = results.iter().map(|r| r.issues.len()).sum();
    if json {
        println!("{}", serde_json::to_string_pretty(&results).unwrap());
    } else {
        for r in &results {
            println!("シート「{}」（{}×{}px）", r.sheet, r.width as i64, r.height as i64);
            for t in &r.tiles {
                println!("  画像  {}  （範囲 {}）", t.file.display(), t.range);
            }
            for i in &r.issues {
                println!("  警告  {}!{}  {}  [{}]", r.sheet, i["at"].as_str().unwrap_or("-"), i["message"].as_str().unwrap_or(""), i["code"].as_str().unwrap_or(""));
            }
            if r.issues.is_empty() {
                println!("  見た目の問題は見つかりませんでした");
            }
        }
        println!("画像を開いて、レイアウトが崩れていないかも目で確認してください。");
    }
    if issues > 0 { 2 } else { 0 }
}

fn cmd_validate(files: &[PathBuf], json: bool) -> i32 {
    let reports: Vec<(&PathBuf, Report)> = files.iter().map(|f| (f, sekkei_core::validate::validate_file(f))).collect();
    let code = reports.iter().map(|(_, r)| r.exit_code()).fold(0, |a, c| if a == 1 || c == 1 { 1 } else { a.max(c) });
    if json {
        let out: Vec<_> = reports
            .iter()
            .map(|(f, r)| serde_json::json!({ "file": f, "errors": r.errors(), "warnings": r.warnings(), "issues": r.issues }))
            .collect();
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return code;
    }
    for (f, r) in &reports {
        println!("{}", f.display());
        for i in &r.issues {
            let level = match i.level {
                Level::Error => "エラー",
                Level::Warning => "警告  ",
            };
            let place = match (&i.sheet, &i.at) {
                (Some(s), Some(a)) => format!("{s}!{a}"),
                (Some(s), None) => s.clone(),
                (None, Some(a)) => a.clone(),
                (None, None) => "-".into(),
            };
            println!("  {level}  {place}  {}  [{}]", i.message, i.code);
        }
        if r.issues.is_empty() {
            println!("  問題はありません");
        } else {
            println!("  エラー {} 件、警告 {} 件", r.errors(), r.warnings());
        }
    }
    code
}
