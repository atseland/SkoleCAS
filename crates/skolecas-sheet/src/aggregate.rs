//! Det formlene leser av områder, husket mellom formlene i én omregning.
//!
//! Formler som løpende summer, glidende medianer og `AntallHvis` over voksende områder leser
//! nesten de samme cellene. Områder med de samme kolonnene deler derfor det som er lest: radene
//! deles i strekk ([`segments`]), og for hvert strekk huskes summen eller de sorterte verdiene.
//! Et område settes sammen av noen få strekk og cellene i endene.
//!
//! Et strekk leses først når et område som en formel bruker, dekker hele strekket. Formlene
//! regnes i avhengighetsrekkefølge, så cellene i det området er ferdige, og det som er husket,
//! gjelder resten av omregningen. Svarene avhenger ikke av oppdelingen: summene er nøyaktige til
//! de rundes av ([`Exact`]), og resten er ordning og telling.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::error::CellError;
use crate::refs::{CellRange, CellRef};
use crate::sheet::{LEAVES, Sheet, Value, segments};
use skolecas_num::exact::Exact;

/// Rader i det minste strekket som huskes. Færre leses raskere enn de huskes.
const LEAF: u16 = 16;
/// Så mye det huskes av strekk, målt i verdier, så mange ulike områder ikke fyller minnet.
const MAX_STORED: usize = 1 << 22;

/// Det en slags funksjon trenger fra cellene.
pub(crate) trait Gathered: Default + Sized {
    /// Ta med verdien i en celle. Tall og tekst teller; resten hoppes over.
    fn take(&mut self, value: &Value);
    /// Det samme om to strekk etter hverandre.
    fn join(lower: &Self, upper: &Self) -> Self;
    /// Strekket er lest ferdig og skal huskes.
    fn finish(&mut self) {}
    /// Plassen i minnet, målt i verdier.
    fn weight(&self) -> usize;
    fn cache(all: &mut Aggregates) -> &mut Cache<Self>;
}

/// Antall, sum, minste og største tall.
#[derive(Debug, Clone)]
pub(crate) struct Totals {
    pub count: u64,
    pub sum: Exact,
    pub min: f64,
    pub max: f64,
}

impl Default for Totals {
    fn default() -> Self {
        Totals { count: 0, sum: Exact::default(), min: f64::INFINITY, max: f64::NEG_INFINITY }
    }
}

impl Totals {
    pub(crate) fn merge(&mut self, other: &Totals) {
        self.count += other.count;
        self.sum.add_exact(&other.sum);
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }
}

impl Gathered for Totals {
    fn take(&mut self, value: &Value) {
        if let Value::Number(v) = value {
            self.count += 1;
            self.sum.add(*v);
            self.min = self.min.min(*v);
            self.max = self.max.max(*v);
        }
    }

    fn join(lower: &Self, upper: &Self) -> Self {
        let mut joined = lower.clone();
        joined.merge(upper);
        joined
    }

    fn weight(&self) -> usize {
        8
    }

    fn cache(all: &mut Aggregates) -> &mut Cache<Self> {
        &mut all.totals
    }
}

/// Antall, sum og kvadratsum, til varians og standardavvik.
#[derive(Debug, Clone, Default)]
pub(crate) struct Spread {
    pub count: u64,
    pub sum: Exact,
    pub squares: Exact,
}

impl Spread {
    pub(crate) fn merge(&mut self, other: &Spread) {
        self.count += other.count;
        self.sum.add_exact(&other.sum);
        self.squares.add_exact(&other.squares);
    }
}

impl Gathered for Spread {
    fn take(&mut self, value: &Value) {
        if let Value::Number(v) = value {
            self.count += 1;
            self.sum.add(*v);
            self.squares.add_square(*v);
        }
    }

    fn join(lower: &Self, upper: &Self) -> Self {
        let mut joined = lower.clone();
        joined.merge(upper);
        joined
    }

    fn weight(&self) -> usize {
        12
    }

    fn cache(all: &mut Aggregates) -> &mut Cache<Self> {
        &mut all.spreads
    }
}

/// Tallene og tekstene (med små bokstaver) hver for seg, til median, kvartiler og telling. I et
/// husket strekk er begge sortert.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ordered {
    pub numbers: Vec<f64>,
    pub texts: Vec<Rc<str>>,
}

impl Gathered for Ordered {
    fn take(&mut self, value: &Value) {
        match value {
            Value::Number(v) => self.numbers.push(*v),
            Value::Text(t) => self.texts.push(t.to_lowercase().into()),
            Value::Empty | Value::Error(_) => {}
        }
    }

    fn join(lower: &Self, upper: &Self) -> Self {
        Ordered {
            numbers: merged(&lower.numbers, &upper.numbers, |a, b| a.total_cmp(b).is_le()),
            texts: merged(&lower.texts, &upper.texts, |a, b| a <= b),
        }
    }

    fn finish(&mut self) {
        self.numbers.sort_by(f64::total_cmp);
        self.texts.sort();
    }

    fn weight(&self) -> usize {
        self.numbers.len() + 2 * self.texts.len() + 1
    }

    fn cache(all: &mut Aggregates) -> &mut Cache<Self> {
        &mut all.ordered
    }
}

/// To sorterte lister flettet til én.
fn merged<T: Clone>(a: &[T], b: &[T], first: impl Fn(&T, &T) -> bool) -> Vec<T> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if first(&a[i], &b[j]) {
            out.push(a[i].clone());
            i += 1;
        } else {
            out.push(b[j].clone());
            j += 1;
        }
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    out
}

/// Den første feilcellen, radvis, i det som er lest: raden og feilen.
type FirstError = Option<(u16, CellError)>;

fn earlier(first: &mut FirstError, found: &FirstError) {
    if let Some((row, e)) = found
        && first.as_ref().is_none_or(|(r, _)| row < r)
    {
        *first = Some((*row, e.clone()));
    }
}

/// Et husket strekk.
#[derive(Debug, Default)]
pub(crate) struct Stretch<T> {
    pub data: T,
    error: FirstError,
}

/// Det en funksjon har samlet fra argumentene sine: huskede strekk og det som er lest direkte.
#[derive(Default)]
pub(crate) struct Collected<T> {
    pub stretches: Vec<Rc<Stretch<T>>>,
    pub loose: T,
}

/// De huskede strekkene av én slag.
pub(crate) struct Cache<T> {
    /// Kolonnene (første og siste) til områder som er lest én gang. Strekk huskes fra neste.
    seen: HashSet<(u16, u16)>,
    /// Første kolonne, siste kolonne og strekk.
    stretches: HashMap<(u16, u16, u32), Rc<Stretch<T>>>,
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Cache { seen: HashSet::new(), stretches: HashMap::new() }
    }
}

#[derive(Default)]
pub(crate) struct Aggregates {
    totals: Cache<Totals>,
    spreads: Cache<Spread>,
    ordered: Cache<Ordered>,
    stored: usize,
    /// Utfylte celler som er lest.
    #[cfg(test)]
    pub read: usize,
}

impl Aggregates {
    /// Samle `range` i `out`, og gi feilen i den første feilcellen der.
    pub(crate) fn collect<T: Gathered>(
        &mut self,
        sheet: &Sheet,
        range: CellRange,
        out: &mut Collected<T>,
    ) -> Option<CellError> {
        let (start, end) = (range.start(), range.end());
        let first = start.row();
        // Nedenfor den siste cellen står det ingenting.
        let last = sheet.last_row().map_or(0, |row| row.min(end.row()));
        let long = last >= first.saturating_add(2 * LEAF - 1);
        let columns = (start.col(), end.col());
        if !long || T::cache(self).seen.insert(columns) || self.stored >= MAX_STORED {
            return self.scan(sheet, range, &mut out.loose).map(|(_, e)| e);
        }
        let mut error = None;
        for segment in segments(first, last) {
            let (top, rows) = covered(segment);
            if rows < LEAF {
                if let Some(part) = rows_of(columns, top, rows) {
                    let found = self.scan(sheet, part, &mut out.loose);
                    earlier(&mut error, &found);
                }
            } else {
                let stretch = self.stretch::<T>(sheet, columns, segment);
                earlier(&mut error, &stretch.error);
                out.stretches.push(stretch);
            }
        }
        error.map(|(_, e)| e)
    }

    /// Strekket `segment`, som må ligge helt i et område en formel bruker.
    fn stretch<T: Gathered>(
        &mut self,
        sheet: &Sheet,
        columns: (u16, u16),
        segment: u32,
    ) -> Rc<Stretch<T>> {
        let key = (columns.0, columns.1, segment);
        if let Some(known) = T::cache(self).stretches.get(&key) {
            return Rc::clone(known);
        }
        let (top, rows) = covered(segment);
        let stretch = if rows <= LEAF {
            let mut stretch = Stretch::<T>::default();
            if let Some(part) = rows_of(columns, top, rows) {
                stretch.error = self.scan(sheet, part, &mut stretch.data);
            }
            stretch.data.finish();
            stretch
        } else {
            let lower = self.stretch::<T>(sheet, columns, 2 * segment);
            let upper = self.stretch::<T>(sheet, columns, 2 * segment + 1);
            let mut error = lower.error.clone();
            earlier(&mut error, &upper.error);
            Stretch { data: T::join(&lower.data, &upper.data), error }
        };
        self.stored += stretch.data.weight();
        let stretch = Rc::new(stretch);
        T::cache(self).stretches.insert(key, Rc::clone(&stretch));
        stretch
    }

    fn scan<T: Gathered>(&mut self, sheet: &Sheet, range: CellRange, into: &mut T) -> FirstError {
        let mut error = None;
        sheet.for_each_cell(range, |at, value| {
            self.count_read();
            match value {
                Value::Error(e) => _ = error.get_or_insert_with(|| (at.row(), e.clone())),
                value => into.take(value),
            }
        });
        error
    }

    fn count_read(&mut self) {
        #[cfg(test)]
        {
            self.read += 1;
        }
    }
}

/// Første rad og antall rader i et strekk.
fn covered(segment: u32) -> (u16, u16) {
    let level = LEAVES.ilog2() - segment.ilog2();
    let top = (segment << level) - LEAVES;
    (top as u16, (1u32 << level) as u16)
}

fn rows_of((left, right): (u16, u16), top: u16, rows: u16) -> Option<CellRange> {
    Some(CellRange::new(CellRef::new(left, top)?, CellRef::new(right, top + rows - 1)?))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use skolecas_expr::EmptyEnv;

    use super::*;
    use crate::functions::Scope;
    use crate::refs::column_name;
    use crate::sheet::Content;

    fn cell(col: u16, row: u16) -> CellRef {
        CellRef::new(col, row).unwrap()
    }

    /// Alle funksjonene som leser områder, med hver sin måte å skrive kallet.
    const FUNCTIONS: &[(&str, &str)] = &[
        ("Sum(", ")"),
        ("Antall(", ")"),
        ("Snitt(", ")"),
        ("Min(", ")"),
        ("Maks(", ")"),
        ("Median(", ")"),
        ("Q1(", ")"),
        ("Q3(", ")"),
        ("Stdev(", ")"),
        ("Stdevp(", ")"),
        ("Varians(", ")"),
        ("Variansp(", ")"),
        ("AntallHvis(", "; \">0\")"),
        ("AntallHvis(", "; \"<=0.5\")"),
        ("AntallHvis(", "; \"tekst\")"),
        ("AntallHvis(", "; \"<>tekst\")"),
        ("AntallHvis(", "; \"<>3\")"),
        ("AntallHvis(", "; A7)"),
        ("AntallHvis(", "; x >= A9)"),
        ("AntallHvis(", "; 0.3 > x)"),
        ("AntallHvis(", "; x = A11)"),
        ("AntallHvis(", "; x != A11)"),
    ];

    /// Tall med mange desimaler og ulik størrelse, gjentatte tall, tekst, hull og feilceller i
    /// kolonne A og B, og formler som deler, overlapper og ligger inne i områdene.
    fn mixed_sheet() -> Sheet {
        const ROWS: u16 = 200;
        let mut inputs = Vec::new();
        for row in 0..ROWS {
            let k = row + 1;
            let number = (f64::from(k) * 0.7).sin() * 10f64.powi(i32::from(k % 13) - 6);
            let number = if k % 7 == 0 { 3.0 } else { number };
            inputs.push((cell(0, row), format!("{number}")));
            match k % 17 {
                0 => inputs.push((cell(1, row), "Tekst".to_owned())),
                5 => {}
                _ => inputs.push((cell(1, row), format!("=A{k}*3-0.1"))),
            }
        }
        inputs.push((cell(1, 120), "=1/0".to_owned()));
        inputs.push((cell(1, 150), "=sqrt(-1)".to_owned()));
        let mut col = 2;
        for (head, tail) in FUNCTIONS {
            for row in 0..ROWS {
                let k = row + 1;
                let of = |range: String| format!("={head}{range}{tail}");
                // Løpende, flere kolonner, synkende sluttrad, fra et annet sted, glidende og
                // helt ned.
                inputs.push((cell(col, row), of(format!("A$1:A{k}"))));
                inputs.push((cell(col + 1, row), of(format!("A$1:B{k}"))));
                inputs.push((cell(col + 2, row), of(format!("B$20:B{}", ROWS + 20 - k))));
                inputs.push((cell(col + 3, row), of(format!("A{k}:A{}", k + 70))));
                inputs.push((cell(col + 4, row), of(format!("B{k}:B$9000"))));
            }
            col += 5;
        }
        // Formler som selv står i området de neste leser, og en sirkel.
        inputs.push((cell(col, 0), "1".to_owned()));
        let chain = column_name(col);
        for row in 1..ROWS {
            let range = format!("{chain}$1:{chain}{row}");
            inputs.push((cell(col, row), format!("=Median({range})+Maks({range})")));
        }
        let own = column_name(col + 1);
        let first_sixty = format!("=Sum({own}1:{own}60)");
        inputs.push((cell(col + 1, 30), first_sixty.clone()));
        inputs.push((cell(col + 2, 0), first_sixty));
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
                    assert_eq!(a.to_bits(), b.to_bits(), "{at}: {a} mot {b}");
                }
                (a, b) => assert_eq!(a, b, "{at}"),
            }
            checked += 1;
        }
        assert!(checked > 20_000, "{checked}");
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

    /// 9999 rader med et tall i kolonne A og `formula(rad)` i kolonne B, og hvor mange celler
    /// formlene leser når de deler.
    fn cells_read(formula: impl Fn(u16) -> String) -> (Sheet, usize) {
        const ROWS: u16 = 9999;
        let mut sheet = Sheet::new();
        let inputs = (0..ROWS).flat_map(|row| {
            let k = row + 1;
            [(cell(0, row), format!("{}", k % 100)), (cell(1, row), formula(k))]
        });
        sheet.set_many(inputs, &EmptyEnv);
        let shared = RefCell::new(Aggregates::default());
        // Uansett hvilken rekkefølge formlene kommer i.
        for row in (0..ROWS).rev().step_by(2).chain(0..ROWS) {
            let Content::Formula(f) = &sheet.cells[&cell(1, row)].content else { panic!() };
            let value =
                Scope::new(&sheet, &EmptyEnv).sharing(&shared).value(f.expr.as_ref().unwrap());
            assert_eq!(value, sheet.cells[&cell(1, row)].value);
        }
        let read = shared.borrow().read;
        (sheet, read)
    }

    /// Løpende, synkende og glidende områder leser hver formel bare endene sine, ikke hele
    /// området.
    #[test]
    fn overlapping_ranges_read_only_their_ends() {
        const ROWS: usize = 9999;
        let calls: &[(&str, &str)] = &[
            ("Sum(", ")"),
            ("Median(", ")"),
            ("Q1(", ")"),
            ("Stdev(", ")"),
            ("Variansp(", ")"),
            ("AntallHvis(", "; \">50\")"),
            ("AntallHvis(", "; x < A1)"),
        ];
        for (head, tail) in calls {
            let ranges: [fn(u16) -> String; 3] = [
                |k| format!("A$1:A{k}"),
                |k| format!("A{k}:A$9999"),
                |k| format!("A{k}:A{}", (k + 999).min(9999)),
            ];
            for range in ranges {
                let (_, read) = cells_read(|k| format!("={head}{}{tail}", range(k)));
                // Høyst 2 · 32 celler i endene per utregning, og strekkene leses én gang.
                // Uten deling: minst 7 millioner.
                assert!(read < 70 * (ROWS + ROWS / 2), "{head}: {read} celler lest");
            }
        }
    }

    #[test]
    fn long_ranges_give_the_known_answers() {
        let (sheet, _) = cells_read(|k| format!("=Median(A$1:A{k})"));
        // 1..=99, 0, gjentatt: etter 100 rader er medianen 49,5.
        assert_eq!(sheet.value(cell(1, 99)), &Value::Number(49.5));
        assert_eq!(sheet.value(cell(1, 9998)), &Value::Number(50.0));
        let (sheet, _) = cells_read(|k| format!("=AntallHvis(A$1:A{k}; 7)"));
        assert_eq!(sheet.value(cell(1, 9998)), &Value::Number(100.0));
        let (sheet, _) = cells_read(|k| format!("=Variansp(A{k}:A{})", (k + 99).min(9999)));
        assert_eq!(sheet.value(cell(1, 0)), &Value::Number(833.25));
    }
}
