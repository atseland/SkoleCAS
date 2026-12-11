//! Aggregater over mange overlappende områder gir de svarene statistikken i `skolecas-num` gir for
//! de samme tallene.

use skolecas_expr::EmptyEnv;
use skolecas_sheet::{CellRange, CellRef, Sheet, Value};

const ROWS: u16 = 600;

fn cell(col: u16, row: u16) -> CellRef {
    CellRef::new(col, row).unwrap()
}

/// Gjentatte tall, tall med mange desimaler, hull og tekst.
fn input(row: u16) -> String {
    let k = f64::from(row + 1);
    match row % 11 {
        3 => String::new(),
        7 => "ja".to_owned(),
        5 => "2.5".to_owned(),
        _ => format!("{}", (k * 0.37).sin() * 50.0 + 0.1),
    }
}

fn range(row: u16, shape: usize) -> (u16, u16) {
    match shape {
        0 => (0, row),
        1 => (row, ROWS - 1),
        _ => (row, (row + 130).min(ROWS - 1)),
    }
}

type Reference = fn(&[f64]) -> Option<f64>;

#[expect(clippy::float_cmp, reason = "2.5 er en verdi som står urørt i dataene")]
#[test]
fn overlapping_ranges_agree_with_the_statistics_functions() {
    // Medianen, kvartilene og tellingene skal være like ned til siste bit. Snitt og spredning
    // rundes av én gang i regnearket og kan skille seg i de siste sifrene.
    let exact: &[(&str, &str, Reference)] = &[
        ("Median(", ")", skolecas_num::median),
        ("Q1(", ")", |v| skolecas_num::quartiles(v).map(|q| q.q1)),
        ("Q3(", ")", |v| skolecas_num::quartiles(v).map(|q| q.q3)),
        ("AntallHvis(", "; \">2.5\")", |v| Some(v.iter().filter(|&&x| x > 2.5).count() as f64)),
        ("AntallHvis(", "; 2.5)", |v| Some(v.iter().filter(|&&x| x == 2.5).count() as f64)),
        ("AntallHvis(", "; x <= 0.1)", |v| Some(v.iter().filter(|&&x| x <= 0.1).count() as f64)),
    ];
    let close: &[(&str, &str, Reference)] = &[
        ("Sum(", ")", |v| Some(skolecas_num::sum(v))),
        ("Snitt(", ")", skolecas_num::mean),
        ("Stdev(", ")", skolecas_num::stddev_sample),
        ("Variansp(", ")", skolecas_num::variance_population),
    ];
    let mut sheet = Sheet::new();
    let mut inputs: Vec<(CellRef, String)> = (0..ROWS).map(|r| (cell(0, r), input(r))).collect();
    let all: Vec<_> = exact.iter().chain(close).collect();
    for (f, (head, tail, _)) in all.iter().enumerate() {
        for shape in 0..3 {
            for row in 0..ROWS {
                let (a, b) = range(row, shape);
                let formula = format!("={head}A{}:A{}{tail}", a + 1, b + 1);
                inputs.push((cell(1 + (3 * f + shape) as u16, row), formula));
            }
        }
    }
    sheet.set_many(inputs, &EmptyEnv);
    let mut checked = 0;
    for (f, (head, tail, reference)) in all.iter().enumerate() {
        for shape in 0..3 {
            for row in 0..ROWS {
                let (a, b) = range(row, shape);
                let numbers = sheet.column_values(CellRange::new(cell(0, a), cell(0, b)));
                let Some(wanted) = reference(&numbers).filter(|_| !numbers.is_empty()) else {
                    continue;
                };
                let found = sheet.value(cell(1 + (3 * f + shape) as u16, row));
                let Value::Number(found) = *found else { panic!("{head}{a}:{b}{tail}: {found:?}") };
                if f < exact.len() {
                    assert_eq!(found.to_bits(), (wanted + 0.0).to_bits(), "{head}{a}:{b}{tail}");
                } else {
                    let slack = 1e-12 * wanted.abs().max(1.0);
                    assert!((found - wanted).abs() <= slack, "{head}{a}:{b}{tail}: {found}");
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 17_000, "{checked}");
}

/// Svarene rundes av én gang, også der mellomregningen i flyttall mister alt.
#[test]
fn sums_and_spreads_are_exact_until_rounded() {
    let at = |s: &str| s.parse::<CellRef>().unwrap();
    let shown = |data: &[&str], formula: &str| {
        let mut sheet = Sheet::new();
        for (row, v) in data.iter().enumerate() {
            sheet.set(cell(0, row as u16), v, &EmptyEnv);
        }
        sheet.set(at("B1"), formula, &EmptyEnv);
        sheet.value(at("B1")).clone()
    };
    assert_eq!(shown(&["1e308", "1e308", "-1e308"], "=Sum(A1:A3)"), Value::Number(1e308));
    assert_eq!(shown(&["0.1", "0.2", "0.3"], "=Snitt(A1:A3)"), Value::Number(0.2));
    assert_eq!(shown(&["0.1", "0.1", "0.1"], "=Stdev(A1:A3)"), Value::Number(0.0));
    let years = ["1000000001", "1000000002", "1000000003"];
    assert_eq!(shown(&years, "=Variansp(A1:A3)"), Value::Number(2.0 / 3.0));
}

/// Bare et område teller tekst; i en liste teller tallene.
#[test]
fn counting_in_a_list_sees_only_numbers() {
    let at = |s: &str| s.parse::<CellRef>().unwrap();
    let mut sheet = Sheet::new();
    for (name, input) in [("A1", "1"), ("A2", "ja"), ("A3", "2")] {
        sheet.set(at(name), input, &EmptyEnv);
    }
    for (formula, wanted) in [
        ("=AntallHvis(A1:A3; \"<>1\")", 2.0),
        ("=AntallHvis({A1:A3, 7}; \"<>1\")", 2.0),
        ("=AntallHvis(A1:A3; \"ja\")", 1.0),
        ("=AntallHvis({A1:A3}; \"ja\")", 0.0),
    ] {
        sheet.set(at("B1"), formula, &EmptyEnv);
        assert_eq!(sheet.value(at("B1")), &Value::Number(wanted), "{formula}");
    }
}

/// Et ukjent eller uendelig tall i et vilkår teller som før.
#[test]
fn counting_against_undefined_and_infinite_thresholds() {
    let mut sheet = Sheet::new();
    let mut inputs: Vec<(CellRef, String)> =
        (0..100).map(|r| (cell(0, r), "1".to_owned())).collect();
    let formulas = [
        ("=AntallHvis(A1:A100; x > sqrt(-1))", 0.0),
        ("=AntallHvis(A1:A100; x != sqrt(-1))", 0.0),
        ("=AntallHvis(A1:A100; x < 1/0)", 100.0),
        ("=AntallHvis(A1:A100; x > 1/0)", 0.0),
        ("=AntallHvis(A1:A100; sqrt(-1))", 0.0),
        // Likhet med slingringsmonn mot uendelig slår til for alt.
        ("=AntallHvis(A1:A100; x = 1/0)", 100.0),
        ("=AntallHvis(A1:A100; 1/0)", 100.0),
    ];
    for (row, (formula, _)) in formulas.iter().enumerate() {
        // To like, så den andre bruker det den første leste.
        for col in [1, 2] {
            inputs.push((cell(col, row as u16), (*formula).to_owned()));
        }
    }
    sheet.set_many(inputs, &EmptyEnv);
    for (row, (formula, wanted)) in formulas.iter().enumerate() {
        for col in [1, 2] {
            assert_eq!(sheet.value(cell(col, row as u16)), &Value::Number(*wanted), "{formula}");
        }
    }
}
