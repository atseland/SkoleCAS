//! Tilfeldige uttrykk: motoren skal aldri få panikk, henge eller gi et svar som ikke består den
//! numeriske fasiten. Et utvalg kjøres alltid; hele runden (20 000) med
//! `cargo test --release -p skolecas-cas --test fuzz -- --ignored --nocapture`.

mod oracle;

use std::sync::mpsc;
use std::time::Duration;

use oracle::{Check, Rng};
use skolecas_expr::{Expr, parse};

const CONSTANTS: [&str; 14] =
    ["1", "2", "3", "4", "5", "7", "10", "(1/2)", "(1/3)", "(-2)", "(-1)", "0.5", "pi", "e"];

fn leaf(rng: &mut Rng) -> String {
    if rng.below(5) < 3 {
        "x".into()
    } else {
        CONSTANTS[rng.below(CONSTANTS.len() as u64) as usize].into()
    }
}

fn expression(rng: &mut Rng, depth: u32) -> String {
    if depth == 0 || rng.below(4) == 0 {
        return leaf(rng);
    }
    let d = depth - 1;
    match rng.below(16) {
        0 | 1 => format!("({} + {})", expression(rng, d), expression(rng, d)),
        2 => format!("({} - {})", expression(rng, d), expression(rng, d)),
        3 | 4 => format!("({})*({})", expression(rng, d), expression(rng, d)),
        5 => format!("({})/({})", expression(rng, d), expression(rng, d)),
        6 => format!("({})^{}", expression(rng, d), 2 + rng.below(3)),
        7 => format!("sqrt({})", expression(rng, d)),
        8 => format!("abs({})", expression(rng, d)),
        9 => format!("ln({})", expression(rng, d)),
        10 => format!("e^({})", expression(rng, d)),
        11 => format!("sin({})", expression(rng, d)),
        12 => format!("cos({})", expression(rng, d)),
        13 => format!("cot({})", expression(rng, d)),
        14 => format!("root({}, {})", expression(rng, d), 2 + rng.below(3)),
        _ => format!("({})^(1/3)", expression(rng, d)),
    }
}

/// Likninger av de formene elevene møter: en funksjon av et lite polynom satt lik noe.
fn equation(rng: &mut Rng) -> (String, String) {
    let k = |rng: &mut Rng| rng.below(13) as i64 - 6;
    // To røtter svært tett sammen, også langt fra origo. Lenger ute enn dette skiller
    // ikke fasiten i flyttall røttene fra hverandre.
    if rng.below(12) == 0 {
        let far = ["1", "10^3", "10^6"][rng.below(3) as usize];
        let a = k(rng);
        return (format!("(x - ({a})*{far})*(x - ({a})*{far} - 1/1000)"), "0".to_owned());
    }
    let inner = match rng.below(4) {
        0 => "x".to_owned(),
        1 => format!("({}x + {})", 1 + rng.below(4), k(rng)),
        2 => format!("(x^2 + {}x + {})", k(rng), k(rng)),
        _ => expression(rng, 2),
    };
    let wrap = |rng: &mut Rng, u: &str| match rng.below(11) {
        0 => format!("sqrt({u})"),
        1 => format!("abs({u})"),
        2 => format!("ln({u})"),
        3 => format!("2^({u})"),
        4 => format!("e^({u})"),
        5 => format!("1/({u})"),
        6 => format!("sin({u})"),
        7 => format!("({u})^2"),
        8 => format!("cot({u})"),
        9 => format!("root({u}, {})", 2 + rng.below(3)),
        _ => u.to_owned(),
    };
    let mut left = wrap(rng, &inner);
    if rng.below(3) == 0 {
        let other = wrap(rng, "x");
        left = format!("{left} + {}*{other}", k(rng));
    }
    let right = match rng.below(4) {
        0 => k(rng).to_string(),
        1 => format!("{}x + {}", k(rng), k(rng)),
        2 => {
            let shifted = format!("x + {}", k(rng));
            wrap(rng, &shifted)
        }
        _ => "0".to_owned(),
    };
    (left, right)
}

/// Uttrykk som nesten overalt er enorme eller udefinerte kan ikke prøves i flyttall.
fn testable(e: &Expr) -> bool {
    let sizes: Vec<f64> = [-2.3, -0.7, 0.4, 1.3, 2.9]
        .iter()
        .map(|x| oracle::ev(e, &oracle::Vals::one("x", *x)).abs())
        .collect();
    sizes.iter().all(|v| !v.is_finite() || *v < 1e7)
}

fn case(seed: u64) -> (String, Box<dyn FnOnce() -> Check + Send>) {
    let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x1234_5678);
    let kind = rng.below(14);
    let text = expression(&mut rng, 3);
    match kind {
        0..=2 => {
            let (name, op): (_, fn(&Expr) -> skolecas_cas::Result<Expr>) = match kind {
                0 => ("forenkle", skolecas_cas::simplify),
                1 => ("utvid", skolecas_cas::expand),
                _ => ("faktoriser", skolecas_cas::factor),
            };
            let label = format!("{name}({text})");
            let job = move || {
                let e = parse(&text).map_err(|e| e.to_string())?;
                match op(&e) {
                    Ok(out) if testable(&e) => oracle::same_function(&e, &out),
                    _ => Ok(()),
                }
            };
            (label, Box::new(job))
        }
        3 => (
            format!("deriver({text})"),
            Box::new(move || {
                let e = parse(&text).map_err(|e| e.to_string())?;
                match skolecas_cas::derivative(&e, "x", 1) {
                    Ok(d) if testable(&e) => oracle::derivative(&e, "x", &d),
                    _ => Ok(()),
                }
            }),
        ),
        4 => (
            format!("integrer({text})"),
            Box::new(move || {
                let e = parse(&text).map_err(|e| e.to_string())?;
                match skolecas_cas::integrate(&e, "x") {
                    Ok(g) if testable(&e) => oracle::is_derivative(&g, &e, "x"),
                    _ => Ok(()),
                }
            }),
        ),
        5 | 6 => {
            let (l, r) = equation(&mut rng);
            let text = format!("{l} = {r}");
            (
                format!("løs({text})"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    if !e.free_symbols().contains("x") || !testable(&e) {
                        return Ok(());
                    }
                    match skolecas_cas::solve(&e, &["x".into()]) {
                        Ok(s) => oracle::equation(&e, "x", &s),
                        Err(_) => Ok(()),
                    }
                }),
            )
        }
        7 => {
            let at = ["0", "1", "-2", "inf", "-inf", "(1/2)"][rng.below(6) as usize];
            let top = expression(&mut rng, 2);
            let text = if rng.below(2) == 0 { text } else { format!("({text})/({top})") };
            (
                format!("grense({text}, {at})"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    let point = parse(at).map_err(|e| e.to_string())?;
                    match skolecas_cas::limit(&e, "x", &point) {
                        Ok(v) if testable(&e) => {
                            let a = oracle::ev(&point, &oracle::Vals::default());
                            oracle::limit(&e, "x", a, &v)
                        }
                        _ => Ok(()),
                    }
                }),
            )
        }
        8 => {
            let a = rng.below(9) as i64 - 4;
            let b = a + 1 + rng.below(4) as i64;
            (
                format!("integral({text}, {a}, {b})"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    let (a, b) = (parse(&a.to_string()).unwrap(), parse(&b.to_string()).unwrap());
                    match skolecas_cas::integrate_definite(&e, "x", &a, &b) {
                        Ok(v) if testable(&e) => oracle::definite(&e, "x", &a, &b, &v),
                        _ => Ok(()),
                    }
                }),
            )
        }
        9 => {
            let k = |rng: &mut Rng| rng.below(11) as i64 - 5;
            let linear = format!("{}x + {}y = {}", k(&mut rng), k(&mut rng), k(&mut rng));
            let other = match rng.below(7) {
                0 => format!("y = x^2 + {}x + {}", k(&mut rng), k(&mut rng)),
                1 => format!("x^2 + y^2 = {}", 1 + rng.below(30)),
                2 => format!("x*y = {}", k(&mut rng)),
                3 => format!("y = sqrt(x + {})", k(&mut rng)),
                4 => format!("y = abs(x + {})", k(&mut rng)),
                5 => format!("x*y + {}x = {}y", k(&mut rng), k(&mut rng)),
                _ => format!("{}x + {}y = {}", k(&mut rng), k(&mut rng), k(&mut rng)),
            };
            let text = format!("{{{linear}, {other}}}");
            (
                format!("løs({text})"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    let Expr::List(items) = &e else { return Ok(()) };
                    match skolecas_cas::solve(&e, &["x".into(), "y".into()]) {
                        Ok(s) => oracle::system(items, &s),
                        Err(_) => Ok(()),
                    }
                }),
            )
        }
        11 => {
            let (l, r) = equation(&mut rng);
            let text = format!("{l} - ({r})");
            let extremum = rng.below(2) == 0;
            let name = if extremum { "ekstremalpunkt" } else { "nullpunkt" };
            (
                format!("{name}({text}, -5.5, 6.25)"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    if !e.free_symbols().contains("x") || !testable(&e) {
                        return Ok(());
                    }
                    let range = Some((-5.5, 6.25));
                    if extremum {
                        match skolecas_cas::extrema(&e, "x", range) {
                            Ok(v) => oracle::extrema(&e, &v, -5.4, 6.2),
                            Err(_) => Ok(()),
                        }
                    } else {
                        match skolecas_cas::roots(&e, "x", range) {
                            Ok(v) => oracle::zeros(&e, &v, -5.5, 6.25),
                            Err(_) => Ok(()),
                        }
                    }
                }),
            )
        }
        12 => {
            let at = rng.below(9) as i64 - 4;
            (
                format!("tangent({text}, {at})"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    let point = parse(&at.to_string()).map_err(|e| e.to_string())?;
                    match skolecas_cas::tangent(&e, "x", &point) {
                        Ok(line) if testable(&e) => oracle::tangent(&e, at as f64, &line),
                        _ => Ok(()),
                    }
                }),
            )
        }
        _ => {
            let (l, r) = equation(&mut rng);
            let op = ["<", "<=", ">", ">="][rng.below(4) as usize];
            let text = format!("{l} {op} {r}");
            (
                format!("løs({text})"),
                Box::new(move || {
                    let e = parse(&text).map_err(|e| e.to_string())?;
                    if !e.free_symbols().contains("x") || !testable(&e) {
                        return Ok(());
                    }
                    match skolecas_cas::solve(&e, &["x".into()]) {
                        Ok(s) => oracle::inequality(&e, "x", &s),
                        Err(_) => Ok(()),
                    }
                }),
            )
        }
    }
}

fn run(seeds: std::ops::Range<u64>) {
    let mut failures = Vec::new();
    let total = seeds.end - seeds.start;
    for seed in seeds {
        let (label, job) = case(seed);
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                    .unwrap_or_else(|_| Err("panikk".into()));
                let _ = send.send(result);
            })
            .expect("tråd");
        match receive.recv_timeout(Duration::from_secs(30)) {
            Ok(Ok(())) => {}
            Ok(Err(m)) => failures.push(format!("frø {seed} {label}: {m}")),
            Err(_) => failures.push(format!("frø {seed} {label}: henger")),
        }
    }
    for f in &failures {
        eprintln!("GALT {f}");
    }
    assert!(failures.is_empty(), "{} av {total} tilfeller feilet", failures.len());
}

#[test]
fn fuzz_quick() {
    run(0..400);
}

#[test]
#[ignore = "hele runden tar noen minutter; kjør med --release -- --ignored"]
fn fuzz_full() {
    run(0..20_000);
}
