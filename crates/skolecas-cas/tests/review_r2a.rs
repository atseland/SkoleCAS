//! Regresjonstester for kodegjennomgangen 3. desember 2026 (docs/review/2026-12-03/cas.md).
//!
//! Et galt svar er aldri lov. Der motoren ikke trenger å klare oppgaven, godtas en feilmelding.

use skolecas_cas::{CasError, Mode, Solution, eval_command};
use skolecas_expr::{BinaryOp, EmptyEnv, Env, Expr, eval_f64, parse, to_text};

fn run_mode(input: &str, mode: Mode) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, mode).map(|e| to_text(&e))
}

fn run(input: &str) -> Result<String, CasError> {
    run_mode(input, Mode::Exact)
}

fn shown(input: &str) -> String {
    run(input).unwrap_or_else(|e| format!("FEIL: {e}"))
}

/// Krev nøyaktig disse svarene; alle avvik rapporteres samlet.
fn exact(table: &[(&str, &str)]) {
    let failures: Vec<String> = table
        .iter()
        .filter(|(input, expected)| shown(input) != *expected)
        .map(|(input, expected)| {
            format!("{input}\n    ventet: {expected}\n    fikk:   {}", shown(input))
        })
        .collect();
    assert!(failures.is_empty(), "{} avvik:\n{}", failures.len(), failures.join("\n"));
}

/// Svaret skal være et av de oppgitte, eller en feilmelding.
fn right_or_refused(table: &[(&str, &[&str])]) {
    let failures: Vec<String> = table
        .iter()
        .filter_map(|(input, accepted)| {
            let got = run(input).ok()?;
            (!accepted.contains(&got.as_str())).then(|| format!("{input} => {got}"))
        })
        .collect();
    assert!(failures.is_empty(), "{} gale svar:\n{}", failures.len(), failures.join("\n"));
}

// ---- CAS-1: definisjonsbetingelser ----------------------------------------------------------

#[test]
fn cas1_divergent_integrals_are_refused() {
    right_or_refused(&[
        ("Integral(cot(x), x, -1, 1)", &[]),
        ("Integral(csc(x), x, -1, 1)", &[]),
        ("Integral(sec(x), x, 1, 2)", &[]),
        ("Integral(root(x, 2), x, -1, 1)", &[]),
        ("Integral(root(x, -3), x, -1, 1)", &["0"]),
    ]);
}

#[test]
fn cas1_no_solutions_outside_the_domain() {
    exact(&[
        ("Løs((x + 1)*root(x, 2) = 0)", "{x = 0}"),
        ("Løs((x + 1)*root(x, 4) = 0)", "{x = 0}"),
        ("Løs({root(x, 4)*(x + 1) = 0, y = x})", "{{x = 0, y = 0}}"),
        ("Løs(x*cot(x) = 0, x, -1, 1)", "{}"),
        ("Løs(root(x, 2) < 2)", &shown("Løs(sqrt(x) < 2)")),
        // Odde rot er definert for negative tall.
        ("Løs((x + 1)*root(x, 3) = 0)", "{x = -1, x = 0}"),
    ]);
    for input in ["Løs(x*cot(x) = 0)", "Løs(sin(x)*cot(x) = 0)", "Løs(x*csc(x) = 0)"] {
        let got = shown(input);
        assert!(!got.contains("x = 0") && !got.contains("x = n*π,"), "{input}: {got}");
        assert!(!got.contains("{x = k*π") && !got.contains("{x = n*π"), "{input}: {got}");
    }
}

/// Orakel: en løsning `x = c` av `(x - c)·f(x) = 0` er bare lov når `f(c)` er et tall.
#[test]
fn cas1_every_builtin_function_keeps_its_domain() {
    let calls = [
        "ln(x)",
        "lg(x)",
        "log2(x)",
        "log(3, x)",
        "log(x, 3)",
        "sqrt(x)",
        "root(x, 2)",
        "root(x, 4)",
        "root(x, -2)",
        "root(x, -3)",
        "root(3, x)",
        "asin(x)",
        "acos(x)",
        "acosh(x)",
        "atanh(x)",
        "tan(pi x/2)",
        "sec(pi x/2)",
        "cot(x)",
        "csc(x)",
        "mod(3, x)",
        "x^pi",
        "x^x",
        "1/x",
    ];
    let points = ["-2", "-1", "0", "1/2", "1", "2"];
    let mut wrong = Vec::new();
    for call in calls {
        for c in points {
            let f = parse(call).unwrap();
            let at = eval_f64(&parse(c).unwrap(), &EmptyEnv).unwrap();
            let value = eval_f64(&f, &At(at)).unwrap();
            if value.is_finite() {
                continue;
            }
            let input = format!("(x - ({c}))*{call} = 0");
            let Ok(solutions) = skolecas_cas::solve(&parse(&input).unwrap(), &["x".into()]) else {
                continue;
            };
            for s in &solutions {
                let Solution::Values { values, .. } = s else { continue };
                let root = eval_f64(&values[0].1, &EmptyEnv).unwrap_or(f64::NAN);
                if (root - at).abs() < 1e-9 {
                    wrong.push(format!("{input} => {}", to_text(&s.to_expr())));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

struct At(f64);

impl Env for At {
    fn var(&self, name: &str) -> Option<f64> {
        (name == "x").then_some(self.0)
    }
}

// ---- CAS-4: eksakte løsninger slås ikke sammen ----------------------------------------------

#[test]
fn cas4_close_exact_roots_are_kept() {
    exact(&[
        ("Løs((x - 10^12)*(x - 10^12 - 1) = 0)", "{x = 1000000000000, x = 1000000000001}"),
        ("Løs((x - 10^(-11))*(x - 2*10^(-11)) = 0)", "{x = 1/100000000000, x = 1/50000000000}"),
        ("Løs(x^2 = 10^(-22))", "{x = -1/100000000000, x = 1/100000000000}"),
        ("Løs({x = 10^(-10), y = 1/x})", "{{x = 1/10000000000, y = 10000000000}}"),
    ]);
    for input in [
        "Løs((x - 1)*(x - 1 - 10^(-11)) < 0)",
        "Løs(x^2 < 10^(-22))",
        "Løs((x - 10^12)*(x - 10^12 - 1) < 0)",
    ] {
        let got = run(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        assert!(got.contains('<') && got != "{}", "{input}: {got}");
    }
    let got = shown("Løs((x - 10^12)*(x - 10^12 - 1) > 0)");
    assert!(got.contains("1000000000000") && got.contains("1000000000001"), "{got}");
}

// ---- CAS-2 og CAS-3: grenser ----------------------------------------------------------------

#[test]
fn cas2_no_limit_where_the_function_does_not_exist() {
    right_or_refused(&[
        ("Grense(1/sqrt(x), x, -∞)", &[]),
        ("Grense(1/x^(1/2), x, -∞)", &[]),
        ("Grense(e^(1/sqrt(x)), x, -∞)", &[]),
        ("Grense(ln(x), x, -∞)", &[]),
        ("Grense(1/ln(x), x, -∞)", &[]),
        ("Grense(asin(x), x, ∞)", &[]),
        ("Grense(1/sqrt(5 - x), x, ∞)", &[]),
        ("Grense(root(x, 4)/x, x, -∞)", &[]),
    ]);
    exact(&[
        ("Grense(1/sqrt(x), x, ∞)", "0"),
        ("Grense(1/sqrt(-x), x, -∞)", "0"),
        ("Grense(1/sqrt(x^2 + 1), x, -∞)", "0"),
        ("Grense(ln(-x), x, -∞)", "∞"),
    ]);
}

#[test]
fn cas3_growth_is_ranked_symbolically() {
    exact(&[
        ("Grense(ln(x) - x^(1/20), x, ∞)", "-∞"),
        ("Grense(x^(1/100) - ln(x), x, ∞)", "∞"),
        ("Grense(ln(x)^20/sqrt(x), x, ∞)", "0"),
        ("Grense(ln(x)^100/x, x, ∞)", "0"),
        ("Grense(x^50/e^x, x, ∞)", "0"),
        ("Grense(e^x - x^100, x, ∞)", "∞"),
        ("Grense(x - ln(x)^3, x, ∞)", "∞"),
        ("Grense(ln(x) + 1/x - sqrt(x), x, ∞)", "-∞"),
        ("Grense(ln(2x)/ln(x), x, ∞)", "1"),
        ("Grense(x^2 - 2^x, x, ∞)", "-∞"),
    ]);
}

#[test]
fn cas3_numeric_estimates_do_not_guess() {
    right_or_refused(&[
        ("Grense(sin(ln(x))/10^6, x, ∞)", &[]),
        ("Grense(cos(ln(x))/10^7, x, 0)", &[]),
        ("Grense(sin(ln(x))/10^12, x, ∞)", &[]),
        ("Grense(ln(x) - x^(1/20) + sin(x), x, ∞)", &["-∞"]),
        ("Grense(ln(ln(x)) - 3, x, ∞)", &["∞"]),
        ("Grense(x - sqrt(x^2 + x), x, ∞)", &["-0.5", "-1/2"]),
        ("Grense(ln(x)^20*sqrt(x), x, 0)", &["0"]),
        ("Grense(ln(x) + x^(-1/20), x, 0)", &["∞"]),
    ]);
    // Anslag som skal bestå.
    exact(&[
        ("Grense((1 + 1/x)^x, x, ∞)", "2.71828"),
        ("Grense(sin(x)/x, x, ∞)", "0"),
        ("Grense(x ln(x), x, 0)", "0"),
        ("Grense(ln(x), x, 0)", "-∞"),
    ]);
}

// ---- CAS-5: trigonometri av store tall ------------------------------------------------------

#[test]
fn cas5_trig_of_huge_numbers_is_not_guessed() {
    right_or_refused(&[
        ("Numerisk(sin(10^23))", &["0.7011406398"]),
        ("Numerisk(sin(10^40))", &["-0.5696334009"]),
        ("Numerisk(cos(10^30))", &[]),
        ("Numerisk(1 + tan(10^25))", &[]),
        ("Numerisk(sin(10^15*pi + 1))", &["0.8414709848"]),
    ]);
    let got = shown("Forenkle(abs(sin(10^40)))");
    assert!(got.starts_with("abs("), "{got}");
    // Argumenter som er eksakte flyttall, går fortsatt.
    assert!(run("Numerisk(sin(1000000))").is_ok());
    let message = shown("Numerisk(sin(10^23))");
    assert!(!message.contains("for stor eller for liten"), "{message}");
}

// ---- CAS-6: numerisk integrasjon ------------------------------------------------------------

fn close_or_refused(input: &str, expected: f64) -> bool {
    match run(input) {
        Err(_) => false,
        Ok(got) => {
            let v = eval_f64(&parse(&got).unwrap(), &EmptyEnv).unwrap();
            assert!((v - expected).abs() <= 1e-8 * expected.abs(), "{input}: {got}");
            true
        }
    }
}

#[test]
fn cas6_narrow_peaks_are_found() {
    let a = "Integral(e^(-100000*(x - 0.31234)^2), x, -10000, 10000)";
    let b = "Integral(e^(-(x - 50)^2*10000), x, 0, 1000)";
    assert!(close_or_refused(a, 0.005_604_991_216_397_929), "{}", shown(a));
    assert!(close_or_refused(b, 0.017_724_538_509_055_16), "{}", shown(b));
    // Smal topp der stasjonære punkter ikke kan finnes symbolsk: aldri et selvsikkert galt svar.
    right_or_refused(&[(
        "Integral(e^(-10^6*(x - 7.123456)^2 + sin(x)/10^9), x, -900, 1000)",
        &["0.00177245385091", "0.00177245385255", "0.00177245385325"],
    )]);
}

#[test]
fn cas6_small_integrals_are_not_rounded_to_zero() {
    let got = shown("Integral(e^(-x^2), x, 10, 11)");
    assert!(got != "0", "{got}");
    // En ekte null skal fortsatt være null.
    exact(&[("Integral(sin(x^3), x, -1, 1)", "0")]);
}

#[test]
fn cas6_convergent_improper_integrals_are_not_called_divergent() {
    let got = shown("Integral(e^(-x^2), x, -∞, ∞)");
    assert!(!got.contains("uegentlig eller divergerer"), "{got}");
    assert!(got.starts_with("FEIL") || got.contains('π') || got.starts_with("1.77245"), "{got}");
    assert_eq!(run("Integral(1/x, x, 1, ∞)"), Err(CasError::DivergentIntegral));
}

// ---- CAS-7: faktorisering innenfor budsjettet -----------------------------------------------

#[test]
fn cas7_many_big_roots_respect_the_budget() {
    // Satt sammen utenom tolken, som begrenser lengden på inntastet tekst.
    let mut terms: Vec<Expr> =
        (1..=500).map(|k| parse(&format!("sqrt(10^60 + {k})")).unwrap()).collect();
    while terms.len() > 1 {
        terms = terms
            .chunks(2)
            .map(|c| match c {
                [a, b] => Expr::binary(BinaryOp::Add, a.clone(), b.clone()),
                _ => c[0].clone(),
            })
            .collect();
    }
    let e = terms.remove(0);
    let start = std::time::Instant::now();
    let _ = skolecas_cas::simplify(&e);
    // Budsjettet er 4 s. Romslig margin for en travel maskin; uten telling tar dette det dobbelte og mer.
    assert!(start.elapsed().as_secs_f64() < 8.0, "{:?}", start.elapsed());
}

// ---- CAS-8: én kombinatorikk ----------------------------------------------------------------

#[test]
fn cas8_exact_and_float_combinatorics_agree() {
    let mut calls = Vec::new();
    for n in -6..=8 {
        calls.push(format!("factorial({n})"));
        for k in -6..=8 {
            for name in ["nCr", "binom", "nPr", "gcd", "lcm"] {
                calls.push(format!("{name}({n}, {k})"));
            }
        }
    }
    calls.extend(
        ["nCr(1001, 1)", "nCr(200, 2)", "nPr(1001, 2)", "gcd(0, 0)", "gcd(84, 36, 18)"]
            .map(str::to_owned),
    );
    let mut wrong = Vec::new();
    for call in calls {
        let e = parse(&call).unwrap();
        let exact = skolecas_cas::simplify(&e).map(|x| to_text(&x));
        let float = eval_f64(&e, &EmptyEnv);
        let Ok(float) = float else {
            wrong.push(format!("{call}: eval_f64 gir {float:?}"));
            continue;
        };
        let number = exact.as_ref().ok().and_then(|t| t.parse::<f64>().ok());
        let agree = match number {
            Some(v) => (v - float).abs() <= 1e-9 * v.abs().max(1.0),
            None => !float.is_finite(),
        };
        if !agree {
            wrong.push(format!("{call}: eksakt {exact:?}, eval_f64 {float}"));
        }
    }
    assert!(wrong.is_empty(), "{} uenigheter:\n{}", wrong.len(), wrong.join("\n"));
    exact(&[("Forenkle(nCr(1001, 1))", "1001"), ("Forenkle(nCr(5, -1))", "0")]);
}

// ---- CAS-12: uendelig i uttrykk -------------------------------------------------------------

#[test]
fn cas12_infinite_terms_do_not_cancel() {
    right_or_refused(&[
        ("Forenkle(x*inf - x*inf)", &[]),
        ("Forenkle(2x*inf - 2x*inf)", &[]),
        ("Forenkle(inf + x*inf - x*inf)", &[]),
        ("Forenkle(1^inf)", &[]),
        ("Forenkle(inf^0)", &[]),
        ("Forenkle(1^(-inf))", &[]),
        ("Forenkle((x*inf)^0)", &[]),
    ]);
    let got = shown("Forenkle(inf + x*inf)");
    assert!(got != "∞", "{got}");
}

// ---- CAS-13: heltallsparameteren ------------------------------------------------------------

#[test]
fn cas13_the_integer_parameter_never_collides() {
    for input in [
        "sin(x + n) = 0",
        "sin(x + m + k) = 0",
        "sin(x + n + k) = 0",
        "sin(x + n + k + m + j + h) = 0",
        "(x - n)*sin(x) = 0",
        "(x - k - n)*cos(x) = 0",
    ] {
        let e = parse(input).unwrap();
        let used = e.free_symbols();
        let solutions =
            skolecas_cas::solve(&e, &["x".into()]).unwrap_or_else(|err| panic!("{input}: {err}"));
        let mut periodic = 0;
        for s in &solutions {
            let Solution::Values { values, .. } = s else { panic!("{input}: {s:?}") };
            let value = &values[0].1;
            if to_text(value).contains('π') {
                periodic += 1;
                let new = value.free_symbols().into_iter().filter(|v| !used.contains(v)).count();
                assert_eq!(new, 1, "{input}: {}", to_text(value));
            }
        }
        assert!(periodic > 0, "{input}");
        let command = shown(&format!("Løs({input}, x)"));
        assert!(!command.starts_with("FEIL"), "{input}: {command}");
    }
}

// ---- CAS-19: feilmeldinger ------------------------------------------------------------------

#[test]
fn cas19_limits_are_named_in_the_message() {
    let sum = shown("Sum(k, k, 1, 10^13)");
    assert!(sum.contains("10^12") && !sum.contains("må være hele tall"), "{sum}");
    let derivative = shown("Deriver(x^2, x, 25)");
    assert!(derivative.contains("20") && !derivative.contains("Feil bruk"), "{derivative}");
    assert!(shown("Sum(k, k, 1, 5/2)").contains("hele tall"));
}

// ---- Etterkontroll av fiksene ---------------------------------------------------------------

#[test]
fn cas4_roots_beyond_float_resolution_are_not_decided_by_samples() {
    // Et stort endepunkt der de fleste prøvepunktene faller sammen med det, skal fortsatt gå.
    exact(&[("Løs(ln(x) > 100)", "{x > e^100}")]);
    // Endepunktene er samme flyttall; stikkprøver mellom dem finnes ikke.
    let got = shown("Løs((x - 10^20)*(x - 10^20 - 1) < 0)");
    assert!(got != "{}", "{got}");
    exact(&[(
        "Løs((x - 10^20)*(x - 10^20 - 1) = 0)",
        "{x = 100000000000000000000, x = 100000000000000000001}",
    )]);
}

#[test]
fn cas4_one_root_written_two_ways_is_listed_once() {
    for input in [
        "(x - sqrt(3 + 2 sqrt(2)))*(x - 1 - sqrt(2)) = 0",
        "(x - ln(6)/ln(2))*(x - 1 - ln(3)/ln(2)) = 0",
    ] {
        let found = skolecas_cas::solve(&parse(input).unwrap(), &["x".into()]).unwrap();
        assert_eq!(found.len(), 1, "{input}: {found:?}");
    }
}

#[test]
fn cas6_flat_integrands_are_zero_only_when_that_is_certain() {
    exact(&[("Integral(floor(x), x, 0, 1/2)", "0"), ("Integral(max(x, 0), x, -2, -1)", "0")]);
    let narrow = "Integral(e^(-(x - 50)^2*10^30), x, 0, 100)";
    assert!(!matches!(run(narrow).as_deref(), Ok("0")), "{}", shown(narrow));
}

#[test]
fn cas13_the_internal_parameter_name_never_leaks() {
    for input in ["Løs(a*sin(x - a) = 0, x)", "Løs(sin(a x) = 0, x)", "Løs(sin(x) = a, x)"] {
        let got = shown(input);
        assert!(!got.chars().any(char::is_control), "{input}: {got:?}");
    }
}
