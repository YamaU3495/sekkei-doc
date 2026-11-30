//! A1形式の番地（"D3"）と範囲（"D3:K5"）の扱い。
//! 内部では 0 始まりの (行, 列) を使う。

use std::fmt;

/// Excelの上限（XFD列、1,048,576行）
pub const MAX_COLS: u32 = 16_384;
pub const MAX_ROWS: u32 = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Addr {
    pub row: u32,
    pub col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Range {
    pub start: Addr,
    pub end: Addr,
}

/// 列番号（0始まり）→ 列名（"A", "AB" など）
pub fn col_name(mut col: u32) -> String {
    let mut s = Vec::new();
    col += 1;
    while col > 0 {
        let m = (col - 1) % 26;
        s.push(b'A' + m as u8);
        col = (col - 1) / 26;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

/// 列名 → 列番号（0始まり）。英大文字以外や上限超えは None
pub fn parse_col(name: &str) -> Option<u32> {
    if name.is_empty() || name.len() > 3 {
        return None;
    }
    let mut n: u32 = 0;
    for b in name.bytes() {
        if !b.is_ascii_uppercase() {
            return None;
        }
        n = n * 26 + (b - b'A' + 1) as u32;
    }
    (n >= 1 && n <= MAX_COLS).then(|| n - 1)
}

/// 行番号の文字列（"1" 始まり）→ 行番号（0始まり）
pub fn parse_row(s: &str) -> Option<u32> {
    if s.is_empty() || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: u32 = s.parse().ok()?;
    (n >= 1 && n <= MAX_ROWS).then(|| n - 1)
}

impl Addr {
    pub fn new(row: u32, col: u32) -> Self {
        Self { row, col }
    }

    /// "D3" → Addr。"$D$3" のような絶対参照の記号は受け付けない
    pub fn parse(s: &str) -> Option<Self> {
        let split = s.find(|c: char| c.is_ascii_digit())?;
        let (c, r) = s.split_at(split);
        Some(Self { col: parse_col(c)?, row: parse_row(r)? })
    }
}

impl fmt::Display for Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", col_name(self.col), self.row + 1)
    }
}

impl Range {
    /// "D3:K5" → Range。左上と右下が逆でも正規化する。"D3" だけなら1セルの範囲
    pub fn parse(s: &str) -> Option<Self> {
        let (a, b) = match s.split_once(':') {
            Some((a, b)) => (Addr::parse(a)?, Addr::parse(b)?),
            None => {
                let a = Addr::parse(s)?;
                (a, a)
            }
        };
        Some(Self {
            start: Addr::new(a.row.min(b.row), a.col.min(b.col)),
            end: Addr::new(a.row.max(b.row), a.col.max(b.col)),
        })
    }

    pub fn contains(&self, a: Addr) -> bool {
        a.row >= self.start.row && a.row <= self.end.row && a.col >= self.start.col && a.col <= self.end.col
    }

    pub fn intersects(&self, o: &Range) -> bool {
        self.start.row <= o.end.row && o.start.row <= self.end.row && self.start.col <= o.end.col && o.start.col <= self.end.col
    }

    pub fn is_single(&self) -> bool {
        self.start == self.end
    }
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_single() { write!(f, "{}", self.start) } else { write!(f, "{}:{}", self.start, self.end) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 列名の相互変換() {
        for (n, s) in [(0, "A"), (25, "Z"), (26, "AA"), (51, "AZ"), (52, "BA"), (16_383, "XFD")] {
            assert_eq!(col_name(n), s);
            assert_eq!(parse_col(s), Some(n));
        }
        assert_eq!(parse_col("XFE"), None);
        assert_eq!(parse_col("a"), None);
    }

    #[test]
    fn 番地と範囲() {
        assert_eq!(Addr::parse("D3"), Some(Addr::new(2, 3)));
        assert_eq!(Addr::parse("AA10").unwrap().to_string(), "AA10");
        for bad in ["", "3D", "D0", "D03", "$D$3", "D", "12"] {
            assert_eq!(Addr::parse(bad), None, "{bad}");
        }
        let r = Range::parse("K5:D3").unwrap();
        assert_eq!(r.to_string(), "D3:K5");
        assert!(r.contains(Addr::parse("E4").unwrap()));
        assert!(r.intersects(&Range::parse("K5:L6").unwrap()));
        assert!(!r.intersects(&Range::parse("L1:M2").unwrap()));
    }
}
