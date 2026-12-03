// Regresjon på data langt fra origo (årstall), gjennom hele konstruksjonen: funksjonen brukeren
// får, skal gi de samme verdiene som den tilpassede modellen (KJ-2, KJ-3).
use skolecas_expr::to_text;
use skolecas_geo::{Construction, ObjectId};

#[track_caller]
fn one(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn points(years: impl Iterator<Item = i32>, f: impl Fn(f64) -> f64) -> String {
    let list: Vec<String> = years.map(|x| format!("({x}, {})", f(f64::from(x)))).collect();
    format!("{{{}}}", list.join(", "))
}

/// Funksjonsteksten brukeren ser.
fn shown(c: &Construction, id: ObjectId) -> String {
    match c.get(id).unwrap().symbolic_result() {
        Some(Ok(e)) => to_text(e),
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn fits(command: &str, years: std::ops::RangeInclusive<i32>, f: impl Fn(f64) -> f64, tol: f64) {
    let mut c = Construction::new();
    let data = points(years.clone(), &f);
    one(&mut c, &format!("l = {data}"));
    let id = one(&mut c, &format!("f = {command}"));
    let text = shown(&c, id);
    for x in years {
        let (got, want) = (c.eval_function(id, &[f64::from(x)]), f(f64::from(x)));
        let got = got.unwrap_or(f64::NAN);
        assert!(
            (got - want).abs() <= tol * want.abs().max(1.0),
            "f({x}) = {got} != {want}; {text}"
        );
    }
    let r2 = c.regression_r_squared(id).unwrap_or(f64::NAN);
    assert!((r2 - 1.0).abs() < 1e-8, "R² = {r2}; {text}");
    // Et uleselig lite eller stort tall i funksjonen hjelper ingen.
    assert!(!text.contains("e-"), "{text}");
    // Teksten kan leses inn igjen og gir den samme funksjonen.
    let again = c.parse(&text.replacen('f', "g", 1)).unwrap_or_else(|e| panic!("{text}: {e}"));
    let g = c.input(again).unwrap()[0];
    let x = [2013.5];
    let (a, b) = (c.eval_function(id, &x).unwrap(), c.eval_function(g, &x).unwrap());
    assert!((a - b).abs() <= 1e-9 * a.abs().max(1.0), "{a} != {b}; {text}");
}

#[test]
fn exponential_on_years() {
    fits("RegEksp(l)", 2005..=2020, |x| 5.0 * 1.5f64.powf(x - 2012.0), 1e-8);
    // Avtakende serie: a ville blitt uendelig.
    fits("RegEksp(l)", 2005..=2020, |x| 5.0 * 0.7f64.powf(x - 2012.0), 1e-8);
    // Renter: 10 000 kr med 3,5 % per år.
    fits("RegEksp(l)", 2010..=2025, |x| 10_000.0 * 1.035f64.powf(x - 2010.0), 1e-8);
    // Befolkning i millioner, 1990–2025.
    fits("RegEksp(l)", 1990..=2025, |x| 4.24 * 1.0077f64.powf(x - 1990.0), 1e-8);
}

#[test]
fn logistic_on_years() {
    fits("RegLogistisk(l)", 2005..=2020, |x| 100.0 / (1.0 + (-0.5 * (x - 2012.0)).exp()), 1e-6);
    fits("RegLogistisk(l)", 1990..=2025, |x| 6.5 / (1.0 + (0.2 * (x - 2000.0)).exp()), 1e-6);
}

#[test]
fn power_on_years() {
    fits("RegPot(l)", 2005..=2020, |x| 3.0 * (x / 2012.0).powf(25.0), 1e-8);
    fits("RegPot(l)", 2005..=2020, |x| 3.0 * (x / 2012.0).powf(120.0), 1e-8);
}

#[test]
fn linear_and_logarithmic_on_years() {
    fits("RegLin(l)", 1990..=2025, |x| 4.24 + 0.037 * (x - 1990.0), 1e-9);
    fits("RegLog(l)", 1990..=2025, |x| -300.0 + 40.0 * x.ln(), 1e-8);
}

#[test]
fn polynomial_on_years() {
    let quartic = |x: f64| {
        let t = x - 2012.0;
        0.01 * t.powi(4) - 0.03 * t.powi(3) + 0.2 * t * t + 2.0 * t + 100.0
    };
    fits("RegPoly(l, 4)", 2005..=2020, quartic, 1e-9);
    fits(
        "RegPoly(l, 2)",
        1990..=2025,
        |x| 4.24 + 0.03 * (x - 1990.0) + 2e-4 * (x - 1990.0).powi(2),
        1e-9,
    );
    fits(
        "RegPoly(l, 3)",
        1990..=2025,
        |x| 500.0 - 3.0 * (x - 2000.0) + 0.01 * (x - 2000.0).powi(3),
        1e-9,
    );
    fits("RegPoly(l, 6)", 2000..=2020, |x| 50.0 + ((x - 2010.0) / 5.0).powi(6), 1e-8);
}

/// Utenfor datapunktene: tallet review-en rapporterte (99,64 i stedet for 100).
#[test]
fn quartic_value_between_noisy_points() {
    let mut c = Construction::new();
    let f = |x: f64| {
        let t = x - 2012.0;
        0.01 * t.powi(4) + 100.0 + 0.001 * (7.0 * t).sin()
    };
    one(&mut c, &format!("l = {}", points(2005..=2020, f)));
    let id = one(&mut c, "f = RegPoly(l, 4)");
    let data: Vec<(f64, f64)> = (2005..=2020).map(|x| (f64::from(x), f(f64::from(x)))).collect();
    let model = skolecas_num_predict(&data);
    for x in [2005.0, 2012.0, 2016.5, 2020.0] {
        let (got, want) = (c.eval_function(id, &[x]).unwrap(), model(x));
        assert!((got - want).abs() <= 1e-8, "f({x}) = {got} != {want}; {}", shown(&c, id));
    }
}

fn skolecas_num_predict(data: &[(f64, f64)]) -> impl Fn(f64) -> f64 + use<> {
    let fit = skolecas_num::polynomial_regression(data, 4).unwrap();
    move |x| fit.curve.predict(x)
}
