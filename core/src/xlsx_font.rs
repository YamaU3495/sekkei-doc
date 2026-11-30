//! ブックの既定フォント（styles.xml の最初の font）の読み書き。
//! Excelの列幅は既定フォントの数字1文字の幅を単位にしているため、列幅の換算に必要。

use std::io::{Read, Write};
use std::path::Path;

/// 既定フォントの名前を読む（読めなければ None）
pub fn default_font_name(xlsx: &Path) -> Option<String> {
    let f = std::fs::File::open(xlsx).ok()?;
    let mut z = zip::ZipArchive::new(f).ok()?;
    let mut s = String::new();
    z.by_name("xl/styles.xml").ok()?.read_to_string(&mut s).ok()?;
    let fonts = &s[s.find("<fonts")?..];
    let font = &fonts[fonts.find("<font>").or_else(|| fonts.find("<font "))?..];
    let font = &font[..font.find("</font>")?];
    let name = &font[font.find("<name val=\"")? + 11..];
    Some(name[..name.find('"')?].to_string())
}

/// 数字1文字の幅（px）。游ゴシックなど日本語フォントの 11pt は 8px、Calibri・Arial は 7px
pub fn max_digit_width(font: &str) -> f64 {
    if font.contains("Calibri") || font.contains("Arial") || font.contains("Segoe") { 7.0 } else { 8.0 }
}

/// 既定フォントを游ゴシック 11pt にする（書き出したファイルを書き換える）
pub fn set_default_font_yu_gothic(xlsx: &Path) -> Result<(), String> {
    let bytes = std::fs::read(xlsx).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| e.to_string())?;
        if name == "xl/styles.xml" {
            let s = String::from_utf8(data).map_err(|e| e.to_string())?;
            data = replace_first_font(&s).into_bytes();
        }
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        out.start_file(name, opt).map_err(|e| e.to_string())?;
        out.write_all(&data).map_err(|e| e.to_string())?;
    }
    let buf = out.finish().map_err(|e| e.to_string())?.into_inner();
    crate::io::write_atomic(xlsx, &buf).map_err(|e| e.to_string())
}

const YU_GOTHIC_FONT: &str = r#"<font><sz val="11"/><color theme="1"/><name val="游ゴシック"/><family val="3"/><charset val="128"/></font>"#;

fn replace_first_font(styles: &str) -> String {
    let Some(start) = styles.find("<fonts") else { return styles.to_string() };
    let rest = &styles[start..];
    let Some(f0) = rest.find("<font>").or_else(|| rest.find("<font ")) else { return styles.to_string() };
    let Some(f1) = rest[f0..].find("</font>") else { return styles.to_string() };
    let (a, b) = (start + f0, start + f0 + f1 + "</font>".len());
    format!("{}{}{}", &styles[..a], YU_GOTHIC_FONT, &styles[b..])
}
