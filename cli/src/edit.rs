//! 作成・表示・編集のコマンド（new / show / set / meta / insert-rows / delete-rows）。

use anyhow::{Context, Result, anyhow, bail};
use sekkei_core::address::Range;
use sekkei_core::{io, ops, show, templates};
use serde_json::Value;
use std::io::Read;
use std::path::Path;

fn split_assign(s: &str) -> Result<(&str, &str)> {
    s.split_once('=').ok_or_else(|| anyhow!("「{s}」に = がありません（「キー=値」の形で書いてください）"))
}

/// 保存のあと形式チェックを行い、問題があれば知らせる
fn save_and_check(path: &Path, doc: &sekkei_core::format::Doc) -> Result<i32> {
    io::save(path, doc)?;
    let r = sekkei_core::validate::validate_file(path);
    if r.issues.is_empty() {
        println!("保存しました: {}", path.display());
        Ok(0)
    } else {
        println!("保存しました: {}（形式チェックで エラー {} 件・警告 {} 件。`sekkei validate` で確認してください）", path.display(), r.errors(), r.warnings());
        Ok(r.exit_code())
    }
}

pub fn cmd_new(template: &str, file: &Path, meta: &[String], force: bool) -> Result<i32> {
    if file.exists() && !force {
        bail!("{} は既にあります（上書きするときは --force）", file.display());
    }
    let text = match templates::get(template) {
        Some(t) => t.to_string(),
        None if Path::new(template).is_file() => std::fs::read_to_string(template)?,
        None => bail!("テンプレート「{template}」がありません（組み込み: {}）", templates::names().join(", ")),
    };
    let mut doc = io::parse(&text)?;
    for m in meta {
        let (k, v) = split_assign(m)?;
        doc.meta.insert(k.to_string(), Value::String(v.to_string()));
    }
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    save_and_check(file, &doc)
}

pub fn cmd_import(xlsx: &Path, json: Option<std::path::PathBuf>, force: bool) -> Result<i32> {
    let json = json.unwrap_or_else(|| xlsx.with_extension("json"));
    if json.exists() && !force {
        bail!("{} は既にあります（上書きするときは --force）", json.display());
    }
    let started = std::time::Instant::now();
    let notes = sekkei_core::xlsx_import::import_to(xlsx, &json).map_err(|e| anyhow!(e))?;
    println!("取り込みました: {} → {}（{:.2}秒）", xlsx.display(), json.display(), started.elapsed().as_secs_f64());
    for n in notes {
        println!("  注意: {n}");
    }
    let r = sekkei_core::validate::validate_file(&json);
    if !r.issues.is_empty() {
        println!("形式チェック: エラー {} 件・警告 {} 件（`sekkei validate` で確認してください）", r.errors(), r.warnings());
    }
    Ok(r.exit_code())
}

pub fn cmd_export(json: &Path, xlsx: Option<std::path::PathBuf>, force: bool) -> Result<i32> {
    let r = sekkei_core::validate::validate_file(json);
    if r.errors() > 0 {
        bail!("形式のエラーがあるため出力できません。先に `sekkei validate {}` で直してください", json.display());
    }
    let xlsx = xlsx.unwrap_or_else(|| json.with_extension("xlsx"));
    if xlsx.exists() && !force {
        bail!("{} は既にあります（上書きするときは --force）", xlsx.display());
    }
    let started = std::time::Instant::now();
    let notes = sekkei_core::xlsx_export::export_file(json, &xlsx).map_err(|e| anyhow!(e))?;
    println!("出力しました: {} → {}（{:.2}秒）", json.display(), xlsx.display(), started.elapsed().as_secs_f64());
    for n in notes {
        println!("  注意: {n}");
    }
    Ok(0)
}

pub fn cmd_show(file: &Path, sheet: Option<&str>, range: Option<&str>, values: bool, styles: bool) -> Result<i32> {
    let doc = io::load(file)?;
    let range = range.map(|r| Range::parse(r).ok_or_else(|| anyhow!("範囲「{r}」が正しくありません"))).transpose()?;
    let opt = show::ShowOptions { values_only: values, range, styles };
    if !doc.meta.is_empty() {
        println!("メタデータ: {}", doc.meta.iter().map(|(k, v)| format!("{k}={}", v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect::<Vec<_>>().join("  "));
    }
    if let Some(rv) = &doc.review {
        println!("レビュー状態: {}{}", rv.status.as_deref().unwrap_or("（なし）"), if rv.unsure.is_empty() { String::new() } else { format!("  要確認 {} 件", rv.unsure.len()) });
    }
    let mut found = false;
    for s in &doc.sheets {
        if sheet.is_some_and(|n| n != s.name) {
            continue;
        }
        found = true;
        print!("{}", show::show_sheet(s, &opt));
    }
    if !found {
        bail!("シート「{}」がありません", sheet.unwrap_or_default());
    }
    Ok(0)
}

pub fn cmd_set(file: &Path, assigns: &[String], sheet: Option<&str>, stdin: bool) -> Result<i32> {
    let mut doc = io::load(file)?;
    let mut items: Vec<(String, Value)> = Vec::new();
    for a in assigns {
        let (r, v) = split_assign(a)?;
        // 「\n」と書くとセル内の改行になる
        items.push((r.to_string(), Value::String(v.replace("\\n", "\n"))));
    }
    if stdin {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        let obj: serde_json::Map<String, Value> = serde_json::from_str(buf.trim_start_matches('\u{feff}')).context("標準入力は {\"シート名!番地\": 値, ...} のJSONにしてください")?;
        items.extend(obj);
    }
    if items.is_empty() {
        bail!("設定する値がありません");
    }
    let n = items.len();
    for (r, v) in items {
        let (s, addr) = ops::split_ref(&r, sheet)?;
        let s = ops::sheet_mut(&mut doc, s)?;
        ops::set_value(s, addr, v)?;
    }
    println!("{n} 個のセルを設定しました");
    save_and_check(file, &doc)
}

pub fn cmd_meta(file: &Path, assigns: &[String]) -> Result<i32> {
    let mut doc = io::load(file)?;
    for a in assigns {
        let (k, v) = split_assign(a)?;
        if v.is_empty() {
            doc.meta.shift_remove(k);
        } else {
            doc.meta.insert(k.to_string(), Value::String(v.to_string()));
        }
    }
    save_and_check(file, &doc)
}

pub fn cmd_style(file: &Path, ranges: &[String], set: &[String]) -> Result<i32> {
    let mut doc = io::load(file)?;
    let patch = ops::parse_style_patch(set)?;
    let mut total = 0;
    for r in ranges {
        let (sheet, rng) = r.rsplit_once('!').ok_or_else(|| anyhow!("「{r}」は「シート名!A1:C3」の形で書いてください"))?;
        let rng = Range::parse(rng).ok_or_else(|| anyhow!("範囲「{rng}」が正しくありません"))?;
        let s = ops::sheet_mut(&mut doc, sheet)?;
        total += ops::apply_style(s, rng, &patch)?;
    }
    println!("{total} 個のセルの書式を変えました");
    save_and_check(file, &doc)
}

pub fn cmd_review(file: &Path, status: Option<&str>, baseline: bool, unsure: &[String], clear_unsure: &[String]) -> Result<i32> {
    let mut doc = io::load(file)?;
    if let Some(st) = status {
        if !sekkei_core::format::REVIEW_STATUSES.contains(&st) {
            bail!("状態は {} のどれかにしてください", sekkei_core::format::REVIEW_STATUSES.join(" / "));
        }
        doc.review.get_or_insert_with(Default::default).status = Some(st.to_string());
    }
    for u in unsure {
        let (r, why) = split_assign(u)?;
        let (s, a) = ops::split_ref(r, None)?;
        doc.review.get_or_insert_with(Default::default).unsure.insert(format!("{s}!{a}"), why.to_string());
    }
    for r in clear_unsure {
        if let Some(rv) = doc.review.as_mut() {
            rv.unsure.shift_remove(r.as_str());
        }
    }
    if baseline {
        ops::snapshot_baseline(&mut doc);
    }
    save_and_check(file, &doc)
}

pub fn cmd_rows(file: &Path, sheet: &str, at: u32, count: u32, copy_from: Option<u32>, insert: bool) -> Result<i32> {
    if at == 0 || copy_from == Some(0) {
        bail!("行番号は 1 から始まります");
    }
    let mut doc = io::load(file)?;
    if insert {
        ops::insert_rows(&mut doc, sheet, at - 1, count, copy_from.map(|r| r - 1))?;
        println!("{sheet} の {at} 行目に {count} 行挿入しました");
    } else {
        ops::delete_rows(&mut doc, sheet, at - 1, count)?;
        println!("{sheet} の {at} 行目から {count} 行削除しました");
    }
    save_and_check(file, &doc)
}
