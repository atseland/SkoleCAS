//! Celleadresser (`A1` … `ZZ9999`) og rektangulære områder.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Antall kolonner: `A` … `ZZ`.
pub const MAX_COLS: u16 = 26 + 26 * 26;
/// Antall rader: `1` … `9999`.
pub const MAX_ROWS: u16 = 9999;

/// Kolonnenavnet for en 0-basert kolonneindeks (`0` → `A`, `26` → `AA`).
pub fn column_name(col: u16) -> String {
    let mut n = u32::from(col) + 1;
    let mut letters = Vec::new();
    while n > 0 {
        n -= 1;
        letters.push(char::from(b'A' + (n % 26) as u8));
        n /= 26;
    }
    letters.iter().rev().collect()
}

/// 0-basert kolonneindeks for et navn med én eller to bokstaver.
pub fn column_index(name: &str) -> Option<u16> {
    if name.is_empty() || name.len() > 2 || !name.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let n = name.bytes().fold(0u16, |n, b| n * 26 + u16::from(b.to_ascii_uppercase() - b'A') + 1);
    Some(n - 1)
}

/// En celle. `row` og `col` er 0-baserte: `B3` har `col == 1` og `row == 2`.
/// Sorteringen er radvis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellRef {
    row: u16,
    col: u16,
}

impl CellRef {
    /// `None` utenfor `A1:ZZ9999`.
    pub fn new(col: u16, row: u16) -> Option<Self> {
        (col < MAX_COLS && row < MAX_ROWS).then_some(CellRef { row, col })
    }

    pub fn col(self) -> u16 {
        self.col
    }

    pub fn row(self) -> u16 {
        self.row
    }

    /// Cellen forskjøvet `dc` kolonner og `dr` rader, eller `None` utenfor arket.
    pub fn offset(self, dc: i32, dr: i32) -> Option<Self> {
        let col = u16::try_from(i32::from(self.col).checked_add(dc)?).ok()?;
        let row = u16::try_from(i32::from(self.row).checked_add(dr)?).ok()?;
        Self::new(col, row)
    }

    /// Navnet slik det står i en formel etter omskriving: bare store bokstaver, ingen `$`.
    pub fn from_symbol(name: &str) -> Option<Self> {
        let (spec, len) = RefSpec::prefix(name)?;
        (len == name.len() && !spec.abs_col && !spec.abs_row).then_some(spec.cell)
    }
}

impl fmt::Display for CellRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", column_name(self.col), self.row + 1)
    }
}

/// En ugyldig celle- eller områdeadresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseRefError(pub String);

impl ParseRefError {
    pub fn message(&self) -> skolecas_expr::Message {
        skolecas_expr::msg!("cell.address", text = &self.0)
    }
}

impl std::fmt::Display for ParseRefError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for ParseRefError {}

impl FromStr for CellRef {
    type Err = ParseRefError;

    /// Godtar `A1`, `a1` og `$A$1`.
    fn from_str(s: &str) -> Result<Self, ParseRefError> {
        let upper = s.trim().to_ascii_uppercase();
        match RefSpec::prefix(&upper) {
            Some((spec, len)) if len == upper.len() => Ok(spec.cell),
            _ => Err(ParseRefError(s.to_owned())),
        }
    }
}

/// En referanse slik den står i en formel, med `$`-merkene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RefSpec {
    pub cell: CellRef,
    pub abs_col: bool,
    pub abs_row: bool,
}

impl RefSpec {
    /// Les `$?[A-Z]{1,2}$?[1-9][0-9]*` i starten av `s`; gir også antall byte lest.
    pub fn prefix(s: &str) -> Option<(Self, usize)> {
        let b = s.as_bytes();
        let mut i = 0;
        let abs_col = b.first() == Some(&b'$');
        i += usize::from(abs_col);
        let letters = i;
        while b.get(i).is_some_and(u8::is_ascii_uppercase) {
            i += 1;
        }
        let col = column_index(&s[letters..i])?;
        let abs_row = b.get(i) == Some(&b'$');
        i += usize::from(abs_row);
        let digits = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if b.get(digits) == Some(&b'0') {
            return None;
        }
        let row: u16 = s[digits..i].parse().ok()?;
        let cell = CellRef::new(col, row.checked_sub(1)?)?;
        Some((RefSpec { cell, abs_col, abs_row }, i))
    }
}

impl fmt::Display for RefSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let dollar = |on| if on { "$" } else { "" };
        write!(
            f,
            "{}{}{}{}",
            dollar(self.abs_col),
            column_name(self.cell.col),
            dollar(self.abs_row),
            self.cell.row + 1
        )
    }
}

/// Et rektangel av celler. `start` er øverst til venstre og `end` nederst til høyre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellRange {
    start: CellRef,
    end: CellRef,
}

impl CellRange {
    /// Området med `a` og `b` i hver sin ende av en diagonal.
    pub fn new(a: CellRef, b: CellRef) -> Self {
        CellRange {
            start: CellRef { col: a.col.min(b.col), row: a.row.min(b.row) },
            end: CellRef { col: a.col.max(b.col), row: a.row.max(b.row) },
        }
    }

    pub fn single(cell: CellRef) -> Self {
        CellRange { start: cell, end: cell }
    }

    pub fn start(self) -> CellRef {
        self.start
    }

    pub fn end(self) -> CellRef {
        self.end
    }

    /// Antall kolonner.
    pub fn width(self) -> u16 {
        self.end.col - self.start.col + 1
    }

    /// Antall rader.
    pub fn height(self) -> u16 {
        self.end.row - self.start.row + 1
    }

    pub fn contains(self, c: CellRef) -> bool {
        (self.start.col..=self.end.col).contains(&c.col)
            && (self.start.row..=self.end.row).contains(&c.row)
    }

    /// Alle cellene, radvis.
    pub fn cells(self) -> impl Iterator<Item = CellRef> {
        (self.start.row..=self.end.row).flat_map(move |row| {
            (self.start.col..=self.end.col).map(move |col| CellRef { row, col })
        })
    }
}

impl From<CellRef> for CellRange {
    fn from(c: CellRef) -> Self {
        CellRange::single(c)
    }
}

impl fmt::Display for CellRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.start == self.end {
            self.start.fmt(f)
        } else {
            write!(f, "{}:{}", self.start, self.end)
        }
    }
}

impl FromStr for CellRange {
    type Err = ParseRefError;

    /// Godtar `A1:B5` og en enkelt celle.
    fn from_str(s: &str) -> Result<Self, ParseRefError> {
        match s.split_once(':') {
            Some((a, b)) => Ok(CellRange::new(a.parse()?, b.parse()?)),
            None => s.parse().map(CellRange::single),
        }
    }
}

macro_rules! serde_as_text {
    ($t:ty) => {
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(D::Error::custom)
            }
        }
    };
}
serde_as_text!(CellRef);
serde_as_text!(CellRange);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns() {
        for (i, name) in [(0, "A"), (25, "Z"), (26, "AA"), (51, "AZ"), (52, "BA"), (701, "ZZ")] {
            assert_eq!(column_name(i), name);
            assert_eq!(column_index(name), Some(i));
        }
        assert_eq!(column_index("AAA"), None);
        assert!((0..MAX_COLS).all(|c| column_index(&column_name(c)) == Some(c)));
    }

    #[test]
    fn parse_and_print() {
        let c: CellRef = "$ab$12".parse().unwrap();
        assert_eq!((c.col(), c.row()), (27, 11));
        assert_eq!(c.to_string(), "AB12");
        assert_eq!("ZZ9999".parse::<CellRef>().unwrap().to_string(), "ZZ9999");
        for bad in ["A0", "A01", "A10000", "AAA1", "1A", "A", "A1B", "", "A$$1"] {
            assert!(bad.parse::<CellRef>().is_err(), "{bad}");
        }
        let r: CellRange = "B5:A1".parse().unwrap();
        assert_eq!(r.to_string(), "A1:B5");
        assert_eq!((r.width(), r.height(), r.cells().count()), (2, 5, 10));
        assert_eq!(CellRef::from_symbol("$A1"), None);
        assert_eq!(CellRef::from_symbol("a1"), None);
    }
}
