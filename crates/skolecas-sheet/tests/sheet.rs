use std::time::{Duration, Instant};

use skolecas_expr::{EmptyEnv, Env, EvalError, Expr, ParseContext, eval_f64};
use skolecas_sheet::{
    Align, CellError, CellRange, CellRef, CsvOptions, Sheet, SheetEnv, SheetError, Value,
    parse_expression,
};

fn at(s: &str) -> CellRef {
    s.parse().unwrap()
}

fn range(s: &str) -> CellRange {
    s.parse().unwrap()
}

fn sheet(cells: &[(&str, &str)]) -> Sheet {
    let mut s = Sheet::new();
    s.set_many(cells.iter().map(|(c, v)| (at(c), *v)), &EmptyEnv);
    s
}

fn num(s: &Sheet, c: &str) -> f64 {
    match s.value(at(c)) {
        Value::Number(v) => *v,
        other => panic!("{c} = {other:?} ({})", s.input(at(c))),
    }
}

fn code(s: &Sheet, c: &str) -> &'static str {
    match s.value(at(c)) {
        Value::Error(e) => e.code(),
        other => panic!("{c} = {other:?} ({})", s.input(at(c))),
    }
}

fn eval(formula: &str, data: &[(&str, &str)]) -> Value {
    let mut s = sheet(data);
    s.set(at("Z1"), formula, &EmptyEnv);
    s.value(at("Z1")).clone()
}

fn assert_number(formula: &str, data: &[(&str, &str)], expected: f64) {
    match eval(formula, data) {
        Value::Number(v) => assert!((v - expected).abs() < 1e-9, "{formula}: {v} != {expected}"),
        other => panic!("{formula}: {other:?}"),
    }
}

#[test]
fn inputs_are_classified() {
    let s = sheet(&[
        ("A1", "3.5"),
        ("A2", " -2e3 "),
        ("A3", "nan"),
        ("A4", "'12"),
        ("A5", "inf"),
        ("A6", "1,2,3"),
        ("A7", "3,5"),
    ]);
    assert_eq!(num(&s, "A1"), 3.5);
    assert_eq!(num(&s, "A2"), -2000.0);
    for (c, t) in [("A3", "nan"), ("A4", "12"), ("A5", "inf"), ("A6", "1,2,3"), ("A7", "3,5")] {
        assert_eq!(s.value(at(c)), &Value::Text(t.into()));
    }
    assert_eq!(s.input(at("A4")), "'12");
}

#[test]
fn formulas_and_incremental_updates() {
    let mut s = sheet(&[("A1", "3"), ("B1", "2"), ("C1", "=A1^2+B$1"), ("D1", "=C1*2")]);
    assert_eq!((num(&s, "C1"), num(&s, "D1")), (11.0, 22.0));
    let changed = s.set(at("A1"), "4", &EmptyEnv);
    assert_eq!(changed, vec![at("A1"), at("C1"), at("D1")]);
    assert_eq!(num(&s, "D1"), 36.0);
    s.set(at("C1"), "=B1", &EmptyEnv);
    assert_eq!(num(&s, "D1"), 4.0);
    // A1 har ikke lenger noen avhengige.
    assert_eq!(s.set(at("A1"), "9", &EmptyEnv), vec![at("A1")]);
    s.set(at("B1"), "", &EmptyEnv);
    assert_eq!(num(&s, "D1"), 0.0);
    assert_eq!(s.input(at("C1")), "=B1");
}

#[test]
fn formulas_defined_before_their_inputs() {
    let mut s = sheet(&[("B1", "=Sum(A1:A3)"), ("C1", "=AA10+1")]);
    assert_eq!((num(&s, "B1"), num(&s, "C1")), (0.0, 1.0));
    s.set(at("A2"), "5", &EmptyEnv);
    s.set(at("AA10"), "5", &EmptyEnv);
    assert_eq!((num(&s, "B1"), num(&s, "C1")), (5.0, 6.0));
}

#[test]
fn range_functions() {
    let data = [
        ("A1", "2"),
        ("A2", "4"),
        ("A3", "4"),
        ("A4", "4"),
        ("A5", "5"),
        ("A6", "5"),
        ("A7", "7"),
        ("A8", "9"),
        ("A9", "tekst"),
        ("B1", "10"),
    ];
    for (f, v) in [
        ("=Sum(A1:A10)", 40.0),
        ("=SUMMER(A1:A10; B1)", 50.0),
        ("=sum(A1, A2, 1)", 7.0),
        ("=Snitt(A1:A10)", 5.0),
        ("=Gjennomsnitt($A$1:A$8)", 5.0),
        ("=MEAN(A1 : A8)", 5.0),
        ("=Median(A1:A9)", 4.5),
        ("=Min(A1:B8)", 2.0),
        ("=max(A1:B8)", 10.0),
        ("=Maks(1, 12, A1)", 12.0),
        ("=Count(A1:A10)", 8.0),
        ("=Antall(A1:B10)", 9.0),
        ("=Stdavp(A1:A8)", 2.0),
        ("=Stdav(A1:A8)", (32.0f64 / 7.0).sqrt()),
        ("=Variance(A1:A8)", 32.0 / 7.0),
        ("=Variansp(A1:A8)", 4.0),
        ("=Q1(A1:A8)", 4.0),
        ("=Q3(A1:A8)", 6.0),
        ("=kvartil3(A8:A1)", 6.0),
        ("=CountIf(A1:A9, \">4\")", 4.0),
        ("=AntallHvis(A1:A9; \">=4.5\")", 4.0),
        ("=AntallHvis(A1:A9, 4)", 3.0),
        ("=AntallHvis(A1:A9, A5)", 2.0),
        ("=AntallHvis(A1:A9, \"<>4\")", 6.0),
        ("=AntallHvis(A1:A9, \"Tekst\")", 1.0),
        ("=AntallHvis(A1:A9, x > 4)", 4.0),
        ("=AntallHvis(A1:A9, x = 4)", 3.0),
        ("=AntallHvis(A1:A9, x != 4)", 5.0),
        ("=If(A1=2, 3, 4)", 3.0),
        ("=A1=A2", 0.0),
        ("=A2=A3", 1.0),
        ("=A1<>A2", 1.0),
        ("=Hvis(A1>A2; 1; Sum(A1:A2))", 6.0),
        ("=IF(A9=\"TEKST\", 1, 0)", 1.0),
        ("=If(A10=\"\", 1, 0)", 1.0),
        ("=1+If(A1=1, 10, 20)", 21.0),
        ("=SQRT(A2)+sqrt(A8)", 5.0),
        ("=2A1 + A2(1+1)", 12.0),
        ("=A2²/A1", 8.0),
        ("=Sum(A1:A3)/Count(A1:A3)", 10.0 / 3.0),
        ("=Sum({1,2,3})", 6.0),
        ("=0.1+0.2", 0.3),
    ] {
        assert_number(f, &data, v);
    }
}

#[test]
fn text_results() {
    let data = [("A1", "5"), ("A2", "Ola")];
    for (f, t) in [
        ("=A2", "Ola"),
        ("=\"A1;B2\"", "A1;B2"),
        ("=Hvis(A1>=2; \"bestått\"; \"ikke bestått\")", "bestått"),
        ("=Hvis(A1<2, 1, A2)", "Ola"),
    ] {
        assert_eq!(eval(f, &data), Value::Text(t.into()), "{f}");
    }
    assert_eq!(eval("=Hvis(A1<2, 1)", &data), Value::Empty);
}

#[test]
fn errors() {
    let data = [("A1", "0"), ("A2", "tekst"), ("A3", "=1/A1"), ("A4", "=A3+1")];
    for (f, expected) in [
        ("=1/A1", "#DIV/0"),
        ("=2+0^-1", "#DIV/0"),
        ("=Snitt(B1:B3)", "#DIV/0"),
        ("=Stdav(A1)", "#DIV/0"),
        ("=A3*2", "#DIV/0"),
        ("=A4", "#DIV/0"),
        ("=Sum(A1:A4)", "#DIV/0"),
        ("=sqrt(-1)", "#TALL"),
        ("=ukjent + 1", "#NAVN?"),
        ("=Foo(1)", "#NAVN?"),
        ("=A2+1", "#VERDI"),
        ("=A1:A3", "#VERDI"),
        ("=Median(B1:B3)", "#VERDI"),
        ("=sin(1, 2)", "#SYNTAKS"),
        ("=", "#SYNTAKS"),
        ("=A1+", "#SYNTAKS"),
        ("=A1B1", "#SYNTAKS"),
        ("=a:=2", "#SYNTAKS"),
        ("=A1+$", "#SYNTAKS"),
        ("=#REF+1", "#REF"),
    ] {
        match eval(f, &data) {
            Value::Error(e) => {
                assert_eq!(e.code(), expected, "{f}: {e}");
                assert!(!e.message().is_empty());
            }
            other => panic!("{f}: {other:?}"),
        }
    }
    // Grenen som ikke velges, regnes ikke ut.
    assert_number("=Hvis(A1=0, 7, 1/A1)", &data, 7.0);
    assert_number("=Hvis(A1=0, 7, A3)", &data, 7.0);
    assert_number("=Antall(A1:A4)", &data, 1.0);
}

#[test]
fn cycles() {
    let mut s = sheet(&[("A1", "=B1+1"), ("B1", "=C1"), ("C1", "=A1"), ("D1", "=C1*2")]);
    for c in ["A1", "B1", "C1", "D1"] {
        assert_eq!(code(&s, c), "#SIRKEL");
    }
    s.set(at("B1"), "5", &EmptyEnv);
    assert_eq!((num(&s, "A1"), num(&s, "C1"), num(&s, "D1")), (6.0, 6.0, 12.0));

    let s = sheet(&[("A1", "=A1")]);
    assert_eq!(code(&s, "A1"), "#SIRKEL");

    let mut s = sheet(&[("A1", "1"), ("A3", "=Sum(A1:A3)")]);
    assert_eq!(code(&s, "A3"), "#SIRKEL");
    s.set(at("A3"), "=Sum(A1:A2)", &EmptyEnv);
    assert_eq!(num(&s, "A3"), 1.0);
    // Sirkel som oppstår ved en senere endring.
    s.set(at("A2"), "=A3", &EmptyEnv);
    assert_eq!((code(&s, "A2"), code(&s, "A3")), ("#SIRKEL", "#SIRKEL"));
    s.set(at("A2"), "2", &EmptyEnv);
    assert_eq!(num(&s, "A3"), 3.0);
}

#[test]
fn fill_relative_and_absolute() {
    let mut s = sheet(&[("A1", "1"), ("A2", "2"), ("B1", "=A1*$A$1 + A$2 + $A1")]);
    s.fill_down(range("B1"), 3, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B2")), "=A2*$A$1 + A$2 + $A2");
    assert_eq!(s.input(at("B4")), "=A4*$A$1 + A$2 + $A4");
    assert_eq!(num(&s, "B2"), 6.0);

    s.fill_right(range("B1"), 2, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("D1")), "=C1*$A$1 + C$2 + $A1");

    let mut s = sheet(&[("A1", "=SUM( B1 : $C3 ;D$1)")]);
    s.copy_paste(range("A1"), at("B3"), &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B3")), "=SUM( C3:$C5 ;E$1)");
}

#[test]
fn fill_continues_number_series() {
    let mut s = sheet(&[("A1", "0"), ("A2", "0.1"), ("B1", "=A1^2"), ("C1", "7"), ("D1", "x")]);
    s.fill_down(range("A1:A2"), 4, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("A4")), "0.3");
    assert_eq!(s.input(at("A6")), "0.5");
    s.fill_down(range("B1:D1"), 5, &EmptyEnv).unwrap();
    assert!((num(&s, "B6") - 0.25).abs() < 1e-12);
    assert_eq!(num(&s, "C6"), 7.0);
    assert_eq!(s.value(at("D6")), &Value::Text("x".into()));
    // Uregelmessige tall gjentas.
    let mut s = sheet(&[("A1", "1"), ("A2", "2"), ("A3", "4")]);
    s.fill_down(range("A1:A3"), 4, &EmptyEnv).unwrap();
    assert_eq!(s.column_values(range("A4:A7")), vec![1.0, 2.0, 4.0, 1.0]);
}

#[test]
fn copy_paste_tiles_formats_and_bounds() {
    let mut s = sheet(&[("A1", "1"), ("B2", "=A1")]);
    s.update_format(range("A1"), |f| f.bold = true);
    s.copy_paste(range("A1:B2"), range("D1:G4"), &EmptyEnv).unwrap();
    assert_eq!(s.input(at("G4")), "=F3");
    assert!(s.format(at("F3")).bold);
    assert_eq!(num(&s, "G4"), 1.0);
    // Tomme celler i kilden tømmer målet.
    s.copy_paste(range("C1"), at("D1"), &EmptyEnv).unwrap();
    assert_eq!(s.input(at("D1")), "");
    assert!(!s.format(at("D1")).bold);
    // Overlappende kilde og mål.
    let mut s = sheet(&[("A1", "1"), ("A2", "2")]);
    s.copy_paste(range("A1:A2"), at("A2"), &EmptyEnv).unwrap();
    assert_eq!(s.column_values(range("A1:A3")), vec![1.0, 1.0, 2.0]);
    // Relative referanser utenfor arket.
    let mut s = sheet(&[("B2", "=A1+Sum(A1:B1)")]);
    s.copy_paste(range("B2"), at("A1"), &EmptyEnv).unwrap();
    assert_eq!(s.input(at("A1")), "=#REF+Sum(#REF)");
    assert_eq!(code(&s, "A1"), "#REF");
    let mut gone = sheet(&[("A1", "=#REF!+Sum(A1:#REF)")]);
    assert_eq!(code(&gone, "A1"), "#REF");
    gone.insert_rows(0, 1, &EmptyEnv).unwrap();
    assert_eq!(gone.input(at("A2")), "=#REF!+Sum(A1:#REF)");
    assert_eq!(s.copy_paste(range("A1:B2"), at("ZZ1"), &EmptyEnv), Err(SheetError::OutOfBounds));
    assert_eq!(s.fill_down(range("A9999"), 1, &EmptyEnv), Err(SheetError::OutOfBounds));
}

#[test]
fn insert_rows_and_columns_shift_references() {
    let mut s = sheet(&[
        ("A1", "1"),
        ("A2", "2"),
        ("A3", "3"),
        ("B1", "=Sum(A1:A3)"),
        ("B3", "=$A$3*10 + A1"),
    ]);
    s.insert_rows(1, 2, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("A4")), "2");
    assert_eq!(s.input(at("B1")), "=Sum(A1:A5)");
    assert_eq!(s.input(at("B5")), "=$A$5*10 + A1");
    s.set(at("A2"), "100", &EmptyEnv);
    assert_eq!((num(&s, "B1"), num(&s, "B5")), (106.0, 31.0));

    s.insert_cols(0, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("C1")), "=Sum(B1:B5)");
    assert_eq!(num(&s, "C1"), 106.0);
    // Nederste rad i et område: innsetting under utvider ikke.
    s.insert_rows(5, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("C1")), "=Sum(B1:B5)");
}

#[test]
fn delete_rows_and_columns() {
    let data = [
        ("A1", "1"),
        ("A2", "2"),
        ("A3", "3"),
        ("A4", "4"),
        ("C1", "=Sum(A1:A4)"),
        ("C5", "=A2"),
        ("C6", "=A4+Sum(A2:A3)"),
        ("D1", "=Sum(A$4:A2)"),
    ];
    let mut s = sheet(&data);
    s.delete_rows(1, 2, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("C1")), "=Sum(A1:A2)");
    assert_eq!(num(&s, "C1"), 5.0);
    assert_eq!(s.input(at("C3")), "=#REF");
    assert_eq!(code(&s, "C3"), "#REF");
    assert_eq!(s.input(at("C4")), "=A2+Sum(#REF)");
    assert_eq!(s.input(at("D1")), "=Sum(A$2:A2)");

    let mut s = sheet(&data);
    s.delete_rows(3, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("C1")), "=Sum(A1:A3)");
    assert_eq!(s.input(at("D1")), "=Sum(A$3:A2)");
    assert_eq!(num(&s, "D1"), 5.0);

    let mut s = sheet(&[("B1", "2"), ("C1", "=B1+D1"), ("D1", "3"), ("E1", "=Sum(A1:D1)")]);
    s.delete_cols(1, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B1")), "=#REF+C1");
    assert_eq!(s.input(at("D1")), "=Sum(A1:C1)");
    assert_eq!(code(&s, "D1"), "#REF");

    let mut s = sheet(&[("A9999", "1")]);
    assert_eq!(s.insert_rows(0, 1, &EmptyEnv), Err(SheetError::OutOfBounds));
    assert_eq!(s.input(at("A9999")), "1");
    s.delete_rows(0, u16::MAX, &EmptyEnv).unwrap();
    assert!(s.used_range().is_none());
}

struct App {
    a: f64,
}

impl Env for App {
    fn var(&self, name: &str) -> Option<f64> {
        (name == "a").then_some(self.a)
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        (name == "f").then(|| args[0] * 100.0)
    }
    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        match (name, args) {
            ("x", [Expr::Symbol(p)]) if p == "P" => Some(Ok(8.0)),
            _ => None,
        }
    }
}

#[test]
fn external_names() {
    let mut s = Sheet::new();
    let mut ctx = ParseContext::new();
    ctx.define_point("P");
    s.set_parse_context(ctx, &App { a: 1.0 });
    s.set_many(
        [(at("A1"), "=a*2"), (at("A2"), "=A1+1"), (at("A3"), "=f(A2)+x(P)"), (at("A4"), "5")],
        &App { a: 1.0 },
    );
    assert_eq!((num(&s, "A2"), num(&s, "A3")), (3.0, 308.0));
    assert_eq!(s.external_names().into_iter().collect::<Vec<_>>(), ["P", "a", "f", "x"]);
    let changed = s.recalculate_external(["a"], &App { a: 5.0 });
    assert_eq!(changed, vec![at("A1"), at("A2"), at("A3")]);
    assert_eq!(num(&s, "A3"), 1108.0);
    s.recalculate(&EmptyEnv);
    assert_eq!(code(&s, "A3"), "#NAVN?");
}

#[test]
fn cells_as_variables_in_the_app() {
    let s = sheet(&[("A1", "2"), ("A2", "4"), ("AB1", "10"), ("A3", "t"), ("A4", "=1/0")]);
    let app = App { a: 3.0 };
    let env = SheetEnv::new(&s, &app);
    let mut ctx = ParseContext::new();
    s.define_names(&mut ctx);
    let direct = skolecas_expr::parse_with("AB1*a + A1", &ctx).unwrap();
    assert_eq!(eval_f64(&direct, &env).unwrap(), 32.0);
    let e = parse_expression("Snitt(A1:A2) + $A$1 + f(A2) + x(P)", &{
        let mut c = ParseContext::new();
        c.define_point("P");
        c
    })
    .unwrap();
    assert_eq!(eval_f64(&e, &env).unwrap(), 413.0);
    let run = |t: &str| eval_f64(&parse_expression(t, &ctx).unwrap(), &env);
    assert_eq!(run("B7 + 1").unwrap(), 1.0);
    assert!(run("A4").unwrap().is_nan());
    assert!(run("Sum(A1:A4)").unwrap().is_nan());
    assert!(run("A3").is_err());
}

#[test]
fn data_helpers() {
    let s = sheet(&[
        ("A1", "x"),
        ("B1", "y"),
        ("A2", "1"),
        ("B2", "2"),
        ("A3", "2"),
        ("A4", "3"),
        ("B3", "-"),
        ("B4", "=A4*2"),
    ]);
    assert_eq!(s.column_values(range("A1:A100")), vec![1.0, 2.0, 3.0]);
    assert_eq!(s.points_from_ranges(range("A1:A4"), range("B1:B4")), vec![(1.0, 2.0), (3.0, 6.0)]);
    let points = s.points_from_ranges(range("A1:A4"), range("B1:B4"));
    assert!(skolecas_num::linear_regression(&points).is_ok());
}

#[test]
fn formats_and_display() {
    let mut s = sheet(&[("A1", "=1/3"), ("A2", "=1/0")]);
    assert_eq!(s.display_text(at("A1")), "0.3333333333");
    s.update_format(range("A1:B1"), |f| {
        f.decimals = Some(2);
        f.align = Align::Center;
    });
    assert_eq!(s.display_text(at("A1")), "0.33");
    assert_eq!(s.display_text(at("A2")), "#DIV/0");
    assert_eq!(s.format(at("B1")).align, Align::Center);
    // Formatering overlever at innholdet tømmes.
    s.clear(range("A1:A2"), &EmptyEnv);
    assert_eq!(s.format(at("A1")).decimals, Some(2));
    assert_eq!(s.cells().collect::<Vec<_>>(), vec![at("A1"), at("B1")]);
    s.update_format(range("A1:C3"), |f| *f = Default::default());
    assert_eq!(s.cells().count(), 0);
}

#[test]
fn serde_round_trip() {
    let mut s = sheet(&[("A1", "2.5"), ("B2", "=A1*2"), ("C3", "'=ikke formel")]);
    s.update_format(range("A1"), |f| f.bold = true);
    s.update_format(range("D4"), |f| f.decimals = Some(3));
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("\"value\""));
    let back: Sheet = serde_json::from_str(&json).unwrap();
    assert_eq!(num(&back, "B2"), 5.0);
    assert!(back.format(at("A1")).bold);
    assert_eq!(back.format(at("D4")).decimals, Some(3));
    assert_eq!(back.value(at("C3")), &Value::Text("=ikke formel".into()));
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
    assert!(serde_json::from_str::<Sheet>(r#"{"cells":[{"cell":"A0"}]}"#).is_err());
    // Ranges er også tekst.
    assert_eq!(serde_json::to_string(&range("B2:A1")).unwrap(), "\"A1:B2\"");
}

#[test]
fn csv_keeps_a_decimal_comma_as_text() {
    let text = "\u{feff}x;y;merknad\r\n1.5;2;\"a;b\"\r\n1 234.5;-3.25;\"sa \"\"hei\"\"\"\r\n;=A2+B2;\"to\nlinjer\"\r\n2,5;1 234,5;\r\n";
    let s = Sheet::from_csv(text, &EmptyEnv).unwrap();
    assert_eq!(num(&s, "A2"), 1.5);
    assert_eq!(num(&s, "A3"), 1234.5);
    assert_eq!(s.input(at("A3")), "1234.5");
    assert_eq!(num(&s, "B3"), -3.25);
    assert_eq!(num(&s, "B4"), 3.5);
    assert_eq!(s.value(at("C2")), &Value::Text("a;b".into()));
    assert_eq!(s.value(at("C3")), &Value::Text("sa \"hei\"".into()));
    assert_eq!(s.value(at("C4")), &Value::Text("to\nlinjer".into()));
    assert_eq!(s.value(at("A4")), &Value::Empty);
    // Et komma gjør ikke feltet til et tall, verken nå eller når dokumentet åpnes igjen.
    assert_eq!(s.input(at("A5")), "'2,5");
    assert_eq!(s.value(at("A5")), &Value::Text("2,5".into()));
    assert_eq!(s.input(at("B5")), "'1234,5");

    let semicolon = CsvOptions { delimiter: ';', ..CsvOptions::default() };
    let out = s.export_csv(semicolon);
    assert!(out.starts_with("x;y;merknad\r\n1.5;2;\"a;b\"\r\n1234.5;-3.25;"), "{out}");
    let again = Sheet::from_csv(&out, &EmptyEnv).unwrap();
    assert_eq!(again.export_csv(semicolon), out);
    let formulas = s.export_csv(CsvOptions { formulas: true, ..semicolon });
    assert!(formulas.contains(";=A2+B2;"), "{formulas}");
}

#[test]
fn csv_with_comma_delimiter() {
    let mut s = Sheet::new();
    s.import_csv("a,b\n1.5,\"2.5\"\n3", at("B2"), &EmptyEnv).unwrap();
    assert_eq!((num(&s, "B3"), num(&s, "C3"), num(&s, "B4")), (1.5, 2.5, 3.0));
    assert_eq!(s.export_csv(CsvOptions::default()), ",,\r\n,a,b\r\n,1.5,2.5\r\n,3,\r\n");
    assert_eq!(Sheet::from_csv("1\t2.5", &EmptyEnv).map(|s| num(&s, "B1")), Ok(2.5));
    assert_eq!(s.import_csv("\"åpen", at("A1"), &EmptyEnv), Err(SheetError::UnterminatedQuote));
    assert_eq!(s.import_csv("1,2", at("ZZ1"), &EmptyEnv), Err(SheetError::OutOfBounds));
}

/// 10 000 formler: en lang kjede, enkeltreferanser og noen områder.
fn big_sheet() -> Sheet {
    let mut inputs = vec![(at("A1"), "1".to_owned())];
    for row in 2..=5000 {
        inputs.push((at(&format!("A{row}")), format!("=A{}+1", row - 1)));
    }
    for row in 1..=4900 {
        inputs.push((at(&format!("B{row}")), format!("=A{row}*$A$1+sqrt(A{row})")));
    }
    for row in 1..=100 {
        inputs.push((at(&format!("C{row}")), "=Sum(A$1:A$5000)+Snitt(B1:B100)".to_owned()));
    }
    let mut s = Sheet::new();
    s.set_many(inputs, &EmptyEnv);
    s
}

#[test]
fn recalculates_ten_thousand_cells() {
    let mut s = big_sheet();
    assert_eq!(num(&s, "A5000"), 5000.0);
    let start = Instant::now();
    let changed = s.set(at("A1"), "2", &EmptyEnv);
    let incremental = start.elapsed();
    assert_eq!(changed.len(), 10_000);
    assert_eq!(num(&s, "A5000"), 5001.0);
    assert!(num(&s, "C100") > 0.0);
    let start = Instant::now();
    s.recalculate(&EmptyEnv);
    let full = start.elapsed();
    println!("inkrementell: {incremental:?}, full: {full:?}");
    if !cfg!(debug_assertions) {
        assert!(incremental < Duration::from_millis(100), "{incremental:?}");
        assert!(full < Duration::from_millis(100), "{full:?}");
    }
}

#[test]
fn long_cycle_does_not_overflow() {
    let mut s = big_sheet();
    s.set(at("A1"), "=A5000", &EmptyEnv);
    assert_eq!(s.value(at("A2500")), &Value::Error(CellError::Cycle));
    s.set(at("A1"), "1", &EmptyEnv);
    assert_eq!(num(&s, "A2500"), 2500.0);
}
