//! Sum, antall, minste og største verdi i områder, husket mellom formlene i én omregning.
//!
//! Løpende summer (`Sum(A$1:A2)`, `Sum(A$1:A3)`, …) leser nesten de samme cellene. Områder med
//! de samme kolonnene og samme første rad deler derfor det som er lest: tilstanden etter hver rad
//! huskes, så et lengre område fortsetter der det forrige slapp og et kortere slår rett opp.
//! Formlene regnes i avhengighetsrekkefølge, så cellene i et område en formel bruker, er ferdige,
//! og det som er husket, gjelder resten av omregningen. Leddene legges sammen i samme rekkefølge
//! som uten hukommelsen, så svarene er de samme helt ned til siste siffer.
//!
//! Områder med hver sin første rad (`Sum(A5:A$100)`, glidende snitt) har ingenting å dele og
//! leses hver for seg.

use std::collections::HashMap;

use skolecas_num::RunningSum;

use crate::error::CellError;
use crate::refs::{CellRange, CellRef};
use crate::sheet::{Sheet, Value};

/// Færre rader enn dette leses raskere enn de huskes.
const SHARED_ROWS: u16 = 16;
/// Flest rader det huskes en tilstand for, så mange ulike områder ikke fyller minnet.
const MAX_STORED: usize = 1 << 20;

/// Tallene i et område slått sammen.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Totals {
    pub count: u32,
    pub sum: RunningSum,
    pub min: f64,
    pub max: f64,
}

impl Default for Totals {
    fn default() -> Self {
        Totals { count: 0, sum: RunningSum::default(), min: f64::INFINITY, max: f64::NEG_INFINITY }
    }
}

/// Tallene i et område, og feilen i den første feilcellen.
#[derive(Debug, Clone, Default)]
pub(crate) struct Aggregate {
    pub totals: Totals,
    pub error: Option<CellError>,
}

impl Aggregate {
    fn take(&mut self, value: &Value) {
        match value {
            Value::Number(v) => {
                let t = &mut self.totals;
                t.count += 1;
                t.sum.add(*v);
                t.min = t.min.min(*v);
                t.max = t.max.max(*v);
            }
            Value::Error(e) => {
                self.error.get_or_insert_with(|| e.clone());
            }
            Value::Empty | Value::Text(_) => {}
        }
    }
}

/// Det som er lest av områdene med de samme kolonnene og samme første rad.
enum Anchor {
    /// Bare ett område er lest: sluttraden og svaret.
    Once(u16, Aggregate),
    /// Tilstanden etter hver rad fra den første, og den første feilen med raden den står i.
    Rows(Vec<Totals>, Option<(u16, CellError)>),
}

#[derive(Default)]
pub(crate) struct Aggregates {
    /// Første kolonne, siste kolonne og første rad.
    anchors: HashMap<(u16, u16, u16), Anchor>,
    stored: usize,
    /// Utfylte celler som er lest.
    #[cfg(test)]
    pub read: usize,
}

impl Aggregates {
    /// Tallene i `range`.
    pub(crate) fn of(&mut self, sheet: &Sheet, range: CellRange) -> Aggregate {
        let (start, end) = (range.start(), range.end());
        let first = start.row();
        // Nedenfor den siste cellen står det ingenting.
        let last = sheet.last_row().map_or(0, |row| row.min(end.row()));
        if last < first.saturating_add(SHARED_ROWS) {
            return self.scan(sheet, range);
        }
        let key = (start.col(), end.col(), first);
        let needed = usize::from(last - first) + 1;
        match self.anchors.remove(&key) {
            None => {
                let found = self.scan(sheet, range);
                self.anchors.insert(key, Anchor::Once(last, found.clone()));
                found
            }
            Some(Anchor::Once(read, found)) if read == last => {
                self.anchors.insert(key, Anchor::Once(read, found.clone()));
                found
            }
            Some(anchor) => {
                let (mut rows, mut error) = match anchor {
                    Anchor::Once(..) => (Vec::new(), None),
                    Anchor::Rows(rows, error) => (rows, error),
                };
                let more = needed.saturating_sub(rows.len());
                let found = if self.stored + more > MAX_STORED {
                    self.scan(sheet, range)
                } else {
                    self.stored += more;
                    self.extend(sheet, range, &mut rows, &mut error);
                    Aggregate {
                        totals: rows[needed - 1],
                        error: error.as_ref().filter(|(r, _)| *r <= last).map(|(_, e)| e.clone()),
                    }
                };
                self.anchors.insert(key, Anchor::Rows(rows, error));
                found
            }
        }
    }

    fn scan(&mut self, sheet: &Sheet, range: CellRange) -> Aggregate {
        let mut found = Aggregate::default();
        sheet.for_each_value(range, |value| {
            self.count_read();
            found.take(value);
        });
        found
    }

    /// Les radene i `range` som ennå ikke står i `rows`.
    fn extend(
        &mut self,
        sheet: &Sheet,
        range: CellRange,
        rows: &mut Vec<Totals>,
        error: &mut Option<(u16, CellError)>,
    ) {
        let (start, end) = (range.start(), range.end());
        let first = start.row();
        let last = sheet.last_row().map_or(0, |row| row.min(end.row()));
        let needed = usize::from(last - first) + 1;
        if rows.len() >= needed {
            return;
        }
        let from = first + rows.len() as u16;
        let (Some(a), Some(b)) = (CellRef::new(start.col(), from), CellRef::new(end.col(), last))
        else {
            return;
        };
        let mut running = Aggregate {
            totals: rows.last().copied().unwrap_or_default(),
            error: error.as_ref().map(|(_, e)| e.clone()),
        };
        sheet.for_each_cell(CellRange::new(a, b), |at, value| {
            // Radene over denne er ferdig lest.
            rows.resize(usize::from(at.row() - first).max(rows.len()), running.totals);
            self.count_read();
            running.take(value);
            if error.is_none() {
                *error = running.error.clone().map(|e| (at.row(), e));
            }
        });
        rows.resize(needed, running.totals);
    }

    fn count_read(&mut self) {
        #[cfg(test)]
        {
            self.read += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use skolecas_expr::EmptyEnv;

    use super::*;
    use crate::functions::Scope;
    use crate::sheet::Content;

    fn cell(col: u16, row: u16) -> CellRef {
        CellRef::new(col, row).unwrap()
    }

    /// Tall med mange desimaler og ulik størrelse, tekst, hull og feilceller i kolonne A og B,
    /// og formler som deler, overlapper og ligger inne i områdene.
    fn mixed_sheet() -> Sheet {
        const ROWS: u16 = 200;
        let mut inputs = Vec::new();
        for row in 0..ROWS {
            let k = row + 1;
            let number = (f64::from(k) * 0.7).sin() * 10f64.powi(i32::from(k % 13) - 6);
            inputs.push((cell(0, row), format!("{number}")));
            match k % 17 {
                0 => inputs.push((cell(1, row), "tekst".to_owned())),
                5 => {}
                _ => inputs.push((cell(1, row), format!("=A{k}*3-0.1"))),
            }
        }
        inputs.push((cell(1, 120), "=1/0".to_owned()));
        let mut col = 2;
        for f in ["Sum", "Antall", "Snitt", "Min", "Maks"] {
            for row in 0..ROWS {
                let k = row + 1;
                // Løpende, flere kolonner, synkende sluttrad, fra et annet sted og helt ned.
                inputs.push((cell(col, row), format!("={f}(A$1:A{k})")));
                inputs.push((cell(col + 1, row), format!("={f}(A$1:B{k})")));
                inputs.push((cell(col + 2, row), format!("={f}(B$20:B{})", ROWS + 20 - k)));
                inputs.push((cell(col + 3, row), format!("={f}(A{k}:A$200)")));
                inputs.push((cell(col + 4, row), format!("={f}(B$100:B$9000)+A{k}")));
            }
            col += 5;
        }
        // Formler som selv står i området de neste leser, og en sirkel.
        inputs.push((cell(col, 0), "1".to_owned()));
        for row in 1..ROWS {
            inputs.push((cell(col, row), format!("=Max(AB$1:AB{row})+0.1")));
        }
        inputs.push((cell(col + 1, 30), "=Sum(AC1:AC60)".to_owned()));
        inputs.push((cell(col + 2, 0), "=Sum(AC1:AC60)".to_owned()));
        let mut sheet = Sheet::new();
        sheet.set_many(inputs, &EmptyEnv);
        sheet
    }

    /// Hver formel skal ha nøyaktig den verdien den får når den leser cellene selv.
    fn assert_as_unshared(sheet: &Sheet) {
        let mut checked = 0;
        for (at, stored) in &sheet.cells {
            let Content::Formula(f) = &stored.content else { continue };
            if stored.value == Value::Error(CellError::Cycle) {
                continue;
            }
            let alone = Scope::new(sheet, &EmptyEnv).value(f.expr.as_ref().unwrap());
            match (&stored.value, &alone) {
                (Value::Number(a), Value::Number(b)) => {
                    assert_eq!(a.to_bits(), b.to_bits(), "{at}: {a} mot {b}")
                }
                (a, b) => assert_eq!(a, b, "{at}"),
            }
            checked += 1;
        }
        assert!(checked > 5000, "{checked}");
    }

    #[test]
    fn shared_ranges_give_the_same_values_as_reading_each_alone() {
        let mut sheet = mixed_sheet();
        assert_as_unshared(&sheet);
        sheet.set(cell(0, 0), "123.456", &EmptyEnv);
        assert_as_unshared(&sheet);
        sheet.set(cell(1, 120), "7", &EmptyEnv);
        assert_as_unshared(&sheet);
        sheet.set(cell(0, 57), "=1/0", &EmptyEnv);
        assert_as_unshared(&sheet);
        sheet.recalculate(&EmptyEnv);
        assert_as_unshared(&sheet);
    }

    /// 9999 løpende summer leser hver celle et fåtall ganger, ikke én gang per sum.
    #[test]
    fn running_sums_read_each_cell_a_few_times() {
        const ROWS: u16 = 9999;
        let mut sheet = Sheet::new();
        let inputs = (0..ROWS).flat_map(|row| {
            [(cell(0, row), "1".to_owned()), (cell(1, row), format!("=Sum(A$1:A{})", row + 1))]
        });
        sheet.set_many(inputs, &EmptyEnv);
        assert_eq!(sheet.value(cell(1, ROWS - 1)), &Value::Number(f64::from(ROWS)));
        // Uansett hvilken rekkefølge summene kommer i.
        let shared = RefCell::new(Aggregates::default());
        let rows: Vec<u16> = (0..ROWS).rev().step_by(2).chain(0..ROWS).collect();
        for row in rows {
            let Content::Formula(f) = &sheet.cells[&cell(1, row)].content else { panic!() };
            let value =
                Scope::new(&sheet, &EmptyEnv).sharing(&shared).value(f.expr.as_ref().unwrap());
            assert_eq!(value, Value::Number(f64::from(row + 1)));
        }
        let read = shared.borrow().read;
        assert!(read < 4 * 2 * usize::from(ROWS), "{read} celler lest");
    }
}
