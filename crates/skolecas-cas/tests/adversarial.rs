//! Motstandstester: hvert svar kontrolleres mot en uavhengig numerisk fasit.
//! En ærlig feilmelding er lov; et galt svar er ikke det.

mod corpus;
mod oracle;
mod school;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use oracle::{Check, p};
use skolecas_expr::{Expr, to_text};

/// Resultatet av én oppgave: `Ok(None)` riktig, `Ok(Some(melding))` ærlig feil, `Err` galt.
type Outcome = Result<Option<String>, String>;

fn guarded(label: String, job: impl FnOnce() -> Outcome + Send + 'static) -> Outcome {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .unwrap_or_else(|_| Err("panikk".into()));
            let _ = send.send(result);
        })
        .expect("tråd");
    receive
        .recv_timeout(Duration::from_secs(20))
        .unwrap_or_else(|_| Err(format!("henger: {label}")))
}

struct Report {
    name: &'static str,
    total: usize,
    wrong: Vec<String>,
    refused: Vec<String>,
}

impl Report {
    fn new(name: &'static str) -> Self {
        Report { name, total: 0, wrong: Vec::new(), refused: Vec::new() }
    }

    fn run(&mut self, label: &str, job: impl FnOnce() -> Outcome + Send + 'static) {
        self.total += 1;
        let start = Instant::now();
        match guarded(label.to_owned(), job) {
            Ok(None) => {}
            Ok(Some(m)) => self.refused.push(format!("{label}: {m}")),
            Err(m) => self.wrong.push(format!("{label}: {m}")),
        }
        if start.elapsed() > Duration::from_secs(3) {
            eprintln!("TREG {label}: {:?}", start.elapsed());
        }
    }

    fn finish(self) {
        eprintln!(
            "== {}: {} oppgaver, {} gale, {} avvist",
            self.name,
            self.total,
            self.wrong.len(),
            self.refused.len()
        );
        for r in &self.refused {
            eprintln!("  avvist  {r}");
        }
        for w in &self.wrong {
            eprintln!("  GALT    {w}");
        }
        assert!(self.wrong.is_empty(), "{} gale svar i {}", self.wrong.len(), self.name);
    }
}

fn judged<T>(result: skolecas_cas::Result<T>, check: impl FnOnce(T) -> Check) -> Outcome {
    match result {
        Ok(v) => check(v).map(|()| None),
        Err(e) => Ok(Some(e.to_string())),
    }
}

fn vars_of(input: &Expr, prefer: &str) -> String {
    let s = input.free_symbols();
    if s.contains(prefer) || s.is_empty() {
        prefer.to_owned()
    } else {
        s.into_iter().next().unwrap_or_default()
    }
}

#[test]
fn equations() {
    let mut report = Report::new("likninger");
    for s in corpus::EQUATIONS {
        report.run(s, move || {
            let e = p(s);
            let var = vars_of(&e, "x");
            judged(skolecas_cas::solve(&e, std::slice::from_ref(&var)), |sols| {
                oracle::equation(&e, &var, &sols)
            })
        });
    }
    report.finish();
}

#[test]
fn required_solutions() {
    let mut report = Report::new("påkrevde løsninger");
    for (s, want) in corpus::MUST_SOLVE {
        report.run(s, move || {
            let sols =
                skolecas_cas::solve(&p(s), &["x".into()]).map_err(|e| format!("avvist: {e}"))?;
            let mut got = Vec::new();
            for sol in &sols {
                let skolecas_cas::Solution::Values { values, .. } = sol else {
                    return Err(format!("uventet svar {sol:?}"));
                };
                got.push(oracle::ev(&values[0].1, &oracle::Vals::default()));
            }
            got.sort_by(f64::total_cmp);
            let ok = got.len() == want.len()
                && got.iter().zip(want.iter()).all(|(a, b)| (a - b).abs() < 1e-8);
            if ok { Ok(None) } else { Err(format!("fikk {got:?}, ventet {want:?}")) }
        });
    }
    report.finish();
}

#[test]
fn inequalities() {
    let mut report = Report::new("ulikheter");
    for s in corpus::INEQUALITIES {
        report.run(s, move || {
            let e = p(s);
            judged(skolecas_cas::solve(&e, &["x".into()]), |sols| {
                oracle::inequality(&e, "x", &sols)
            })
        });
    }
    report.finish();
}

#[test]
fn systems() {
    let mut report = Report::new("systemer");
    for s in corpus::SYSTEMS {
        report.run(s, move || {
            let e = p(s);
            let Expr::List(items) = &e else { return Err("ikke en liste".into()) };
            judged(skolecas_cas::solve(&e, &[]), |sols| oracle::system(items, &sols))
        });
    }
    report.finish();
}

#[test]
fn derivatives() {
    let mut report = Report::new("deriverte");
    for s in corpus::DERIVATIVES {
        report.run(s, move || {
            let e = p(s);
            judged(skolecas_cas::derivative(&e, "x", 1), |d| {
                oracle::derivative(&e, "x", &d)?;
                match skolecas_cas::derivative(&e, "x", 2) {
                    Ok(second) => oracle::derivative(&d, "x", &second),
                    Err(_) => Ok(()),
                }
            })
        });
    }
    report.finish();
}

#[test]
fn integrals() {
    let mut report = Report::new("antideriverte");
    for s in corpus::INTEGRALS {
        report.run(s, move || {
            let e = p(s);
            judged(skolecas_cas::integrate(&e, "x"), |g| oracle::is_derivative(&g, &e, "x"))
        });
    }
    report.finish();
}

#[test]
fn definite_integrals() {
    let mut report = Report::new("bestemte integraler");
    for (f, a, b) in corpus::DEFINITE {
        report.run(&format!("∫ {f} [{a}, {b}]"), move || {
            let (e, a, b) = (p(f), p(a), p(b));
            judged(skolecas_cas::integrate_definite(&e, "x", &a, &b), |v| {
                oracle::definite(&e, "x", &a, &b, &v)
            })
        });
    }
    for (f, a, b) in corpus::DIVERGENT {
        report.run(&format!("divergent ∫ {f} [{a}, {b}]"), move || {
            judged(skolecas_cas::integrate_definite(&p(f), "x", &p(a), &p(b)), |v| {
                let t = to_text(&v);
                if t.contains('∞') || t.contains("inf") {
                    Ok(())
                } else {
                    Err(format!("endelig svar {t}"))
                }
            })
        });
    }
    for (f, a, b, want) in corpus::IMPROPER {
        report.run(&format!("uegentlig ∫ {f} [{a}, {b}]"), move || {
            judged(skolecas_cas::integrate_definite(&p(f), "x", &p(a), &p(b)), |v| {
                let got = oracle::ev(&v, &oracle::Vals::default());
                if (got - want).abs() < 1e-8 {
                    Ok(())
                } else {
                    Err(format!("{} ≠ {want}", to_text(&v)))
                }
            })
        });
    }
    report.finish();
}

#[test]
fn limits() {
    let mut report = Report::new("grenser");
    for (f, at, want) in corpus::LIMITS {
        report.run(&format!("lim {f}, x→{at}"), move || {
            judged(skolecas_cas::limit(&p(f), "x", &p(at)), |v| {
                let got = oracle::ev(&v, &oracle::Vals::default());
                match want {
                    Some(w) if w.is_infinite() && got == *w => Ok(()),
                    Some(w) if (got - w).abs() <= 2e-5 * w.abs().max(1.0) => Ok(()),
                    _ => Err(format!("svarte {}, fasit {want:?}", to_text(&v))),
                }
            })
        });
    }
    report.finish();
}

#[test]
fn transforms() {
    type Op = fn(&Expr) -> skolecas_cas::Result<Expr>;
    let operations: [(&str, Op); 3] = [
        ("forenkle", skolecas_cas::simplify),
        ("utvid", skolecas_cas::expand),
        ("faktoriser", skolecas_cas::factor),
    ];
    let mut report = Report::new("omforminger");
    for s in corpus::TRANSFORMS {
        for (name, op) in operations {
            report.run(&format!("{name}({s})"), move || {
                let e = p(s);
                judged(op(&e), |out| oracle::same_function(&e, &out))
            });
        }
    }
    report.finish();
}

/// Formler fra fysikk og matematikk: skal løses, og betingelsene kontrolleres med parametre av
/// begge fortegn.
#[test]
fn formulas() {
    let mut report = Report::new("formler");
    for (equation, var) in corpus::FORMULAS {
        report.run(&format!("Løs({equation}, {var})"), move || {
            let e = p(equation);
            let sols = skolecas_cas::solve(&e, &[(*var).to_owned()])
                .map_err(|m| format!("avvist: {m}"))?;
            oracle::conditional(&e, var, &sols, &[]).map(|()| None)
        });
    }
    for (equation, var, assumed) in corpus::ASSUMED {
        report.run(&format!("Løs({equation}, {var}, {assumed:?})"), move || {
            let e = p(equation);
            let mut assumptions = skolecas_cas::Assumptions::new();
            for (name, sign) in assumed.iter() {
                let op = if *sign > 0.0 { ">" } else { "<" };
                assumptions.add_expr(&p(&format!("{name} {op} 0"))).map_err(|m| m.to_string())?;
            }
            let sols = skolecas_cas::solve_assuming(
                &e,
                &[(*var).to_owned()],
                skolecas_cas::Domain::Real,
                &assumptions,
            )
            .map_err(|m| format!("avvist: {m}"))?;
            oracle::conditional(&e, var, &sols, assumed).map(|()| None)
        });
    }
    report.finish();
}

/// Svar med fasit for de betingede løsningene og de nye kommandoene.
const EXPECTED: &[(&str, &str)] = &[
    ("Løs(v = sqrt(2 g h), h)", "{h = v^2/(2*g) når v ≥ 0 og g ≠ 0}"),
    ("Løs(v = sqrt(2 g h), h, v > 0)", "{h = v^2/(2*g) når g ≠ 0}"),
    ("Løs(v = sqrt(2 g h), h, {v > 0, g > 0})", "{h = v^2/(2*g)}"),
    (
        "Løs(E = 1/2 m v^2, v)",
        "{v = -sqrt(2)*sqrt(E/m) når E/m ≥ 0 og m ≠ 0, v = sqrt(2)*sqrt(E/m) når E/m ≥ 0 og m ≠ 0}",
    ),
    ("Løs(E = 1/2 m v^2, v, {m > 0, E > 0, v > 0})", "{v = sqrt(2)*sqrt(E/m)}"),
    ("Løs(A = π r^2, r)", "{r = -sqrt(A)/sqrt(π) når A ≥ 0, r = sqrt(A)/sqrt(π) når A ≥ 0}"),
    ("Løs(A = π r^2, r, r > 0)", "{r = sqrt(A)/sqrt(π) når A > 0}"),
    ("Løs(s = v0 t + 1/2 a t^2, a)", "{a = (-2*t*v0 + 2*s)/t^2 når t ≠ 0}"),
    ("Løs(1/f = 1/a + 1/b, b)", "{b = a*f/(a - f) når a ≠ 0 og f ≠ 0 og a ≠ f}"),
    ("Løs(p V = n R T, T)", "{T = V*p/(R*n) når R ≠ 0 og n ≠ 0}"),
    ("Løs(y = a x + b, x)", "{x = (-b + y)/a når a ≠ 0}"),
    (
        "Løs(K = K0 (1 + r/100)^n, n)",
        "{n = ln(K/K0)/ln(r/100 + 1) når K/K0 > 0 og K0 ≠ 0 og r ≠ 0 og r > -100}",
    ),
    ("Løs(N = N0 (1/2)^(t/T), t)", "{t = T*ln(N0/N)/ln(2) når N0/N > 0 og T ≠ 0 og N ≠ 0}"),
    ("Løs(sqrt(x) = a, x)", "{x = a^2 når a ≥ 0}"),
    ("Løs(sqrt(x) = a, x, x > 0)", "{x = a^2 når a > 0}"),
    ("Løs(sqrt(x) = a, x, a < 0)", "{}"),
    ("Løs(abs(x) = a, x)", "{x = a når a ≥ 0, x = -a når a ≥ 0}"),
    ("Løs(x^2 = a, x, a > 0)", "{x = -sqrt(a), x = sqrt(a)}"),
    ("Løs(x^2 = 4, x, x > 0)", "{x = 2}"),
    ("Løs(x^2 = 4, x < 0)", "{x = -2}"),
    ("Løs(a x = a b, x)", "{x = b når a ≠ 0}"),
    ("Løs(sign(x) > 0, x)", "{x > 0}"),
    ("Løs(sign(x - 2) <= 0, x)", "{x <= 2}"),
    ("Løs(sign(x) != 0, x)", "{x < 0, x > 0}"),
    ("Løs(sign(x^2 - 4) = 1 or x > 5, x)", ""),
    ("Substituer(Løs(sqrt(x) = a, x), a = 3)", "{x = 9}"),
    ("NLøs(x^2 = 4, x, 0, 5)", "{x = 2}"),
    ("NLøs(x^2 = 4, 0, 5)", "{x = 2}"),
    ("NLøs(x^2 = -1, x, -3, 3)", "{}"),
    ("Nullpunkt(x^2 + 1, -3, 3)", "{}"),
    ("Delbrøk(1/(x^2 - 1))", "-1/(2*(x + 1)) + 1/(2*(x - 1))"),
    ("Delbrøk(1/(x*(x - 1)^3))", "-1/x + 1/(x - 1) - 1/(x - 1)^2 + 1/(x - 1)^3"),
    ("Delbrøk((x - 1)/(x^2 - 1))", "1/(x + 1)"),
    ("PartialFractions(x^2)", "x^2"),
    ("Summer(k, k, 1, n)", "n*(n + 1)/2"),
    ("Sum(k^2, k, 1, n)", "n*(2*n + 1)*(n + 1)/6"),
    ("Sum(2^k, k, 0, n)", "2^(n + 1) - 1"),
    ("Sum(r^k, k, 0, 3)", "r^3 + r^2 + r + 1"),
    ("Sum(a r^k, k, 0, n - 1)", "(a*r^n - a)/(r - 1) når r ≠ 1"),
    ("Sum((1/2)^k, k, 1, inf)", "1"),
    ("Sum(1/k, k, 1, 4)", "25/12"),
    ("Sum(i^2, i, 1, 10)", "385"),
    ("Sum(k, k, 1, 1000000)", "500000500000"),
    ("Sum(k, k, 5, 4)", "0"),
    ("Produkt(k, k, 1, 5)", "120"),
    ("Produkt(1 - 1/k^2, k, 2, 100)", "101/200"),
    ("Produkt(k, k, 3, 2)", "1"),
    ("Fakultet(5)", "120"),
    ("Factorial(0)", "1"),
    ("Forenkle(factorial(5) + fakultet(3))", "126"),
    ("løs(2x = 4)", "{x = 2}"),
];

#[test]
fn expected_answers() {
    let mut report = Report::new("påkrevde svar");
    for (input, want) in EXPECTED.iter().filter(|(_, want)| !want.is_empty()) {
        report.run(input, move || match command(input) {
            Ok(got) if skolecas_cas::display_text(&got) == *want => Ok(None),
            Ok(got) => Err(format!("fikk {}, ventet {want}", skolecas_cas::display_text(&got))),
            Err(e) => Err(e.to_string()),
        });
    }
    report.finish();
    let latex = command("Løs(sqrt(x) = v, x)").unwrap();
    assert_eq!(
        skolecas_cas::display_latex(&latex),
        r"\left\{x = v^{2} \text{ når } v \geq 0\right\}"
    );
    // Den lagrede formen kan leses tilbake av tolken.
    assert_eq!(p(&to_text(&latex)), latex);
    let message = command("NLøs(e^x = 2x, x, 0, 5)").unwrap_err().to_string();
    assert_eq!(
        message,
        "Fant ingen løsning i intervallet [0, 5] (numerisk søk – beviser ikke at det ikke \
         finnes løsninger)."
    );
}

/// `sign(u) ⋚ c` mot sannhetsverdien i punktene.
#[test]
fn sign_inequalities() {
    let mut report = Report::new("fortegnsulikheter");
    for s in corpus::SIGN_INEQUALITIES {
        report.run(s, move || {
            let e = p(s);
            let v = skolecas_cas::solve(&e, &["x".into()]).map_err(|m| format!("avvist: {m}"))?;
            oracle::inequality(&e, "x", &v).map(|()| None)
        });
    }
    report.finish();
}

#[test]
fn partial_fractions() {
    let mut report = Report::new("delbrøk");
    for s in corpus::PARTIAL_FRACTIONS {
        report.run(s, move || {
            let e = p(s);
            let out =
                skolecas_cas::partial_fractions(&e, None).map_err(|m| format!("avvist: {m}"))?;
            oracle::same_function(&e, &out)?;
            oracle::partial_form(&out, "x").map(|()| None)
        });
    }
    report.finish();
}

#[test]
fn sums_and_products() {
    let mut report = Report::new("summer og produkter");
    let index = || Expr::symbol("k");
    for (term, from) in corpus::SUMS {
        report.run(&format!("Sum({term}, k, {from}, n)"), move || {
            let t = p(term);
            let got = skolecas_cas::sum(&t, &index(), &Expr::int(*from), &Expr::symbol("n"))
                .map_err(|m| format!("avvist: {m}"))?;
            // En eventuell betingelse (r ≠ 1) står utenpå svaret.
            let value = match &got {
                Expr::Call { name, args } if name == "Når" => args[0].clone(),
                other => other.clone(),
            };
            for upper in [from - 1, *from, from + 1, from + 4, from + 9] {
                for r in [-2.3, -0.5, 0.7, 3.0] {
                    let env = oracle::Vals::one("n", upper as f64).with("r", r).with("x", r + 0.2);
                    let want = oracle::brute(&t, "k", &env, *from, upper, false);
                    let have = oracle::ev(&value, &env);
                    if (want - have).abs() > 1e-8 * (1.0 + want.abs()) {
                        return Err(format!(
                            "{} ved n = {upper}, r = {r}: {have} mot {want}",
                            to_text(&got)
                        ));
                    }
                }
            }
            Ok(None)
        });
        // Tall som grenser, kort og langt.
        for upper in [from + 6, from + 400] {
            report.run(&format!("Sum({term}, k, {from}, {upper})"), move || {
                let t = p(term);
                if upper - from > 50 && t.free_symbols().len() > 1 {
                    return Ok(None);
                }
                let (a, b) = (Expr::int(*from), Expr::int(upper));
                judged(skolecas_cas::sum(&t, &index(), &a, &b), |got| {
                    let value = match &got {
                        Expr::Call { name, args } if name == "Når" => args[0].clone(),
                        other => other.clone(),
                    };
                    let env = oracle::Vals::one("r", 0.9).with("x", 1.1);
                    let want = oracle::brute(&t, "k", &env, *from, upper, false);
                    let have = oracle::ev(&value, &env);
                    let ok = !want.is_finite()
                        || !have.is_finite()
                        || (want - have).abs() <= 1e-8 * (1.0 + want.abs());
                    if ok { Ok(()) } else { Err(format!("{have} mot {want}")) }
                })
            });
        }
    }
    for (term, a, b) in corpus::PRODUCTS {
        report.run(&format!("Produkt({term}, k, {a}, {b})"), move || {
            let t = p(term);
            judged(skolecas_cas::product(&t, &index(), &Expr::int(*a), &Expr::int(*b)), |got| {
                let env = oracle::Vals::one("x", 7.3);
                let want = oracle::brute(&t, "k", &env, *a, *b, true);
                let have = oracle::ev(&got, &env);
                if (want - have).abs() <= 1e-8 * want.abs() + 1e-300 {
                    Ok(())
                } else {
                    Err(format!("{have} mot {want}"))
                }
            })
        });
    }
    for n in 0..=12u32 {
        report.run(&format!("Fakultet({n})"), move || {
            let want: u64 = (1..=u64::from(n)).product();
            for call in [format!("Fakultet({n})"), format!("Forenkle(factorial({n}))")] {
                let got = command(&call).map_err(|m| m.to_string())?;
                if to_text(&got) != want.to_string() {
                    return Err(format!("{} ≠ {want}", to_text(&got)));
                }
            }
            Ok(None)
        });
    }
    report.finish();
}

/// Kommandoer med fasit: hvert tilfelle ga tidligere et galt eller ufullstendig svar.
const REGRESSIONS: &[(&str, &str)] = &[
    // Systemer med rot og absoluttverdi ga falske løsninger.
    ("Løs({y = sqrt(x), y = x - 2})", "{{x = 4, y = 2}}"),
    ("Løs({y = abs(x), y = 2x + 3})", "{{x = -1, y = 1}}"),
    // Faktorisering viste sammensatte tall som primtall.
    ("Faktoriser(1000003*1000033)", "1000003*1000033"),
    ("Faktoriser(10002200057)", "100003*100019"),
    // Trigonometriske likninger ga en avkortet liste som om den var komplett.
    ("Løs(sin(x) + cos(x) = 1)", "{Når(x = 2*π*k, Heltall(k)), Når(x = 2*π*k + π/2, Heltall(k))}"),
    (
        "Løs(sin(2x) = cos(x))",
        "{Når(x = 2*π*k + π/6, Heltall(k)), Når(x = π*k + π/2, Heltall(k)), \
         Når(x = 2*π*k + 5*π/6, Heltall(k))}",
    ),
    // Nøstede substitusjoner blandet variablene.
    ("Integral(cos(sin(10x))*10cos(10x), x)", "sin(sin(10*x))"),
    // Grenser: ∞^0, utenfor definisjonsmengden.
    ("Grense(x^(1/x), inf)", "1"),
    // Utslokning i desimaltall.
    ("Numerisk(10000000 - 3*sqrt(11111111111111))", "0.00000005"),
    // Knekkpunkter manglet.
    ("Ekstremalpunkt(abs(x - 2))", "{(2, 0)}"),
    ("Vendepunkt(cbrt(x))", "{(0, 0)}"),
    // Røtter på kanten av definisjonsmengden manglet i intervallsøk.
    ("Nullpunkt(sqrt(x) - x, -3.5, 7.25)", "{x = 0, x = 1}"),
    ("Nullpunkt(x sqrt(4 - x^2), -3.5, 7.25)", "{x = -2, x = 0, x = 2}"),
    ("NLøs(sqrt(x) = x)", "{x = 0, x = 1}"),
    // Betingelser som forenklingen fjerner, og en dobbeltrot med full presisjon.
    ("Nullpunkt(1/x^2 + 0 ln(x) - 5)", "{x = sqrt(5)/5}"),
    ("Ekstremalpunkt(abs(x^2 + 4x + 4) - 5, -5.5, 6.25)", "{(-2, -5)}"),
    ("Løs(e^(x^2 - 3x + 2) = abs(x - 1))", "{x = 2}"),
    // Delvis utslokning: bare de pålitelige sifrene vises.
    ("Numerisk(1 - cos(0.0001))", "0.000000005"),
    // Smal topp i et bredt intervall ga 0.
    ("Integral(e^(-x^2), 0, 10^9)", "0.886226925453"),
];

/// Kall som skal feile med melding i stedet for å svare galt.
const MUST_REFUSE: &[&str] = &[
    "Løs(x = sqrt(-4))",
    "Løs((sqrt(ln(1/2)))^2 = ln(x + 5))",
    "Løs((-2)^x = -9)",
    // Betingelser som ikke kan skrives eller ikke består kontrollen.
    "Løs(abs(x) = x + a + abs(x - b))",
    "Løs(floor(x) = a)",
    "Løs(x^2 = a, x, a > 1)",
    "Løs(x^2 = 4, x, y > 0)",
    "Løs(x^2 = a, x, {a > 0, a < 0})",
    "Løs(sin(x) = 0, x, x > 0)",
    // Et numerisk søk uten treff er ingen tom løsningsmengde.
    "NLøs(e^x = 2x, x, 0, 5)",
    "NLøs(x^2 = -1)",
    "Nullpunkt(e^x - 2x)",
    "Nullpunkt(e^x - 2x, 0, 5)",
    "Delbrøk(1/(x^3 - 2))",
    "Delbrøk(1/(x - a))",
    "Delbrøk(sin(x)/(x - 1))",
    "Sum(1/k, k, 1, n)",
    "Sum(1/k, k, 0, 4)",
    "Sum((k^2 - 1)/(k - 1), k, 0, 3)",
    "Sum(2^k, k, 0, inf)",
    "Sum(k, k, 1, 5/2)",
    "Produkt(k, k, 1, n)",
    "Produkt(k, k, 1, 100000)",
    "Fakultet(1/2, 3)",
    "Løs(sin(x)/x = 0)",
    "Løs(sin(5x)/sin(x) = 0)",
    "Løs(floor(x) > 2)",
    "KLøs(e^x = -1)",
    "NLøs(sin(x) = 0)",
    "Nullpunkt(sin(x), 0, 100000)",
    "Grense(sin(2 pi x), inf)",
    "Grense(x sin(x), inf)",
    "Grense(sqrt(x - 1), 0)",
    "Grense(ln(x), -1)",
    // Bare den ene siden går mot uendelig.
    "Grense(1/abs(x) - 1/x, 0)",
    "Integral((sqrt(x) x)^4, -2, 0)",
    "Integral(e^(ln(x)), -1, 0)",
    "Tangent(-1, ln(x))",
    "Numerisk(1 - cos(10^(-9)))",
    "Numerisk(10^400)",
    "Numerisk(1/10^400)",
    // Matriser, rekker, Taylor og intervaller.
    "Invers([[1, 2], [2, 4]])",
    "Invers([[1, 2, 3], [4, 5, 6]])",
    "Determinant([[1, 2, 3], [4, 5, 6]])",
    "Invers([[a, 0], [0, 1]])",
    "Rang([[a, 1], [1, 1]])",
    "Trappeform([[sqrt(2), 1], [1, 1]])",
    "Løs([[1, 2], [2, 4]] x = [[1], [2]], x)",
    "Løs([[1, 2], [3, 4]] x = [[1], [2], [3]], x)",
    "Løs([[a, 0], [0, 1]] x = [[1], [1]], x)",
    "Løs(x [[1, 2], [3, 4]] = x, x)",
    "Taylor(ln(x), x, 0, 3)",
    "Taylor(ln(x), x, -1, 3)",
    "Taylor(sqrt(x), x, 0, 1)",
    "Taylor(cbrt(x), x, 0, 1)",
    "Taylor(abs(x), x, 0, 1)",
    "Taylor(sqrt(x^2), x, 0, 2)",
    "Taylor(floor(x), x, 0, 2)",
    "Taylor(sin(x)/x, x, 0, 2)",
    "Taylor(asin(x), x, 1, 1)",
    "Taylor(1/x, x, 0, 2)",
    "Taylor(tan(x), x, π/2, 2)",
    "Taylor(x, x, y, 2)",
    "Rekke(2^k, k, 0, inf)",
    "Rekke(1/k, k, 1, inf)",
    "Rekke((-1)^k, k, 0, inf)",
    "GeometriskSum(1, 2, inf)",
    "GeometriskSum(1, -1, inf)",
    "AritmetiskSum(1, 1, 0)",
    "AritmetiskSum(1, 1, 5/2)",
    "Prosentendring(0, 5)",
    "Vekstfaktor(15%)",
    "Løs(sin(x) > 1/2, x)",
    "Løs(sin(x) = 1/2, x, 0, inf)",
    "Løs(sin(x) = 1/2, x, 6, 0)",
    "Løs(sin(x) = a, x, 0, 6)",
    "Løs(x = x, x, 0, 1)",
    "Løs(floor(x) > 1, x, 0, 6)",
    "Løs(sin(1/x) > 0, x, 0, 1)",
    "Løs(sin(x) = 0, x, 0, 10^9)",
    "Løs(x^n = 16, x, x < 0)",
    "Løs(x^n = -4, x)",
    "Løs(x^n = 0, x)",
    "Løs(x^n = a, x, a < 0)",
    "Løs((x + 1)^n = -1, x)",
    "KLøs(x^2 = 1, x, 0, 1)",
    // Ressursvakter.
    "Utvid((x + y + z + w)^100)",
];

fn command(text: &str) -> skolecas_cas::Result<Expr> {
    match p(text) {
        Expr::Call { name, args } => {
            skolecas_cas::eval_command(&name, &args, skolecas_cas::Mode::Exact)
        }
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn regressions() {
    let mut report = Report::new("regresjoner");
    for (input, want) in REGRESSIONS {
        report.run(input, move || match command(input) {
            Ok(got) if to_text(&got) == *want => Ok(None),
            Ok(got) => Err(format!("fikk {}, ventet {want}", to_text(&got))),
            Err(e) => Err(e.to_string()),
        });
    }
    for input in MUST_REFUSE {
        report.run(input, move || match command(input) {
            Ok(got) => Err(format!("skulle gitt feilmelding, fikk {}", to_text(&got))),
            Err(_) => Ok(None),
        });
    }
    report.finish();
}

/// Utmultipliserte, dårlig kondisjonerte polynomer: flyttall alene ga helt gale røtter.
#[test]
fn ill_conditioned_polynomials() {
    let mut report = Report::new("dårlig kondisjonerte polynomer");
    let root = |a: f64, k: u32| a.powf(1.0 / f64::from(k));
    let cases: [(&str, Vec<f64>); 5] = [
        ("(x + 1)^14 - 2", vec![-1.0 - root(2.0, 14), root(2.0, 14) - 1.0]),
        ("(x + 1)^30 - 2", vec![-1.0 - root(2.0, 30), root(2.0, 30) - 1.0]),
        ("(x + 1)^50 - 3", vec![-1.0 - root(3.0, 50), root(3.0, 50) - 1.0]),
        ("(x - 10)^9 - 1/1000", vec![10.0 + root(0.001, 9)]),
        ("(x - 5)^12 - 1/10^9", vec![5.0 - root(1e-9, 12), 5.0 + root(1e-9, 12)]),
    ];
    for (inner, want) in cases {
        for numeric in [false, true] {
            let want = want.clone();
            report.run(&format!("utvidet {inner}, numerisk: {numeric}"), move || {
                let expanded = skolecas_cas::expand(&p(inner)).map_err(|e| e.to_string())?;
                let equation = Expr::equation(expanded, Expr::int(0));
                let result = if numeric {
                    skolecas_cas::nsolve(&equation, &["x".into()])
                } else {
                    skolecas_cas::solve(&equation, &["x".into()])
                };
                judged(result, |sols| {
                    let got: Vec<f64> = sols
                        .iter()
                        .map(|s| match s {
                            skolecas_cas::Solution::Values { values, .. } => {
                                oracle::ev(&values[0].1, &oracle::Vals::default())
                            }
                            _ => f64::NAN,
                        })
                        .collect();
                    let ok = got.len() == want.len()
                        && got.iter().zip(&want).all(|(a, b)| (a - b).abs() <= 1e-10 * b.abs());
                    if ok { Ok(()) } else { Err(format!("fikk {got:?}, ventet {want:?}")) }
                })
            });
        }
    }
    report.finish();
}

/// Antiderivert, ulikheter og røtter som tidligere var gale.
#[test]
fn regression_oracle() {
    let mut report = Report::new("regresjoner mot fasit");
    for s in ["cos(sin(10x))", "ln(ln(-x))", "ln(x/(x*x))", "ln(sin(x/2))", "(ln((1/2)/x))^4"] {
        report.run(s, move || {
            let e = p(s);
            judged(skolecas_cas::integrate(&e, "x"), |g| oracle::is_derivative(&g, &e, "x"))
        });
    }
    for s in [
        "e^(ln(7/x)) <= -2",
        "(sqrt(x + 7))^2 < 3",
        "1/x + 0 ln(x) >= 5x + 3",
        "(4x - 4)^2 + 3 ln(x) >= 1",
        "ln(5 - x^2) + 2x^2 > 0",
        "e^((x^2)^(1/3)) >= 5x + 1",
        "asin(x) > 0",
        "(x - 30)(x - 31)(x - 32)(x - 33)(x - 34) > 1",
    ] {
        report.run(s, move || {
            let e = p(s);
            judged(skolecas_cas::solve(&e, &["x".into()]), |v| oracle::inequality(&e, "x", &v))
        });
    }
    for s in [
        "ln(x) = 6x - 5",
        "ln(x + abs(x)) = 5x - 4",
        "ln(x) - 4 sqrt(x) = -6",
        "ln((1/2 + x) cos(x)) + 6 abs(x) = 0",
        "1/(x - 4) + 6 e^x = 0",
        "1/(x^2 - 2x - 6) - 5 e^x = 0",
        "sin(x)^2 = cos(x)",
        "2cos(x)^2 + 3sin(x) = 3",
        "sin(x) + sqrt(3) cos(x) = 1",
        "3 sin(2x) + 4 cos(2x) = 2",
        "cos(2x) + sin(x) = 0",
        "ln(x) + ln(x - 2) = ln(a)",
    ] {
        report.run(s, move || {
            let e = p(s);
            judged(skolecas_cas::solve(&e, &["x".into()]), |v| oracle::equation(&e, "x", &v))
        });
    }
    report.finish();
}

#[test]
fn exactness_and_equality() {
    let same = |a: &str, b: &str| skolecas_cas::is_equal(&p(a), &p(b)).unwrap();
    assert!(!same("10^20", "10^20 + 1"));
    assert!(!same("1/10^15", "0"));
    assert!(!same("x + 1/10^20", "x"));
    assert!(!same("x + 1/10^70", "x"));
    assert!(!same("10^80", "10^80 + 1"));
    assert!(!same("10^200", "10^200 + 1"));
    assert!(!same("x + sqrt(2)/10^70", "x"));
    assert!(same("sqrt(8) x", "2 sqrt(2) x"));
    assert!(same("0.1 + 0.2", "3/10"));
    assert!(same("(x + 1)^2", "x^2 + 2x + 1"));
    assert!(same("ln(x^2)", "2 ln(abs(x))"));
    // For store uttrykk til å utvides avgjøres likhet med eksakte stikkprøver.
    assert!(same("(x + y + z)^40 (x + y - z)^40", "((x + y)^2 - z^2)^40"));
    assert!(!same("(x + y + z)^40 (x + y - z)^40", "((x + y)^2 - z^2)^40 + 1"));
    assert_eq!(to_text(&skolecas_cas::simplify(&p("0.1 + 0.2")).unwrap()), "3/10");
}

/// Fiendtlige inndata skal gi svar eller feilmelding, på en liten stakk og uten å henge.
#[test]
fn hostile_sizes() {
    let jobs: [&str; 14] = [
        "Forenkle(2^(10^9))",
        "Forenkle(10^10^10)",
        "Forenkle(((2^10000)^10000)^10000)",
        "Utvid((x + 1)^100000)",
        "Faktoriser(x^100000 - 1)",
        "Faktoriser(10^60 + 1)",
        "Løs(x^100000 = 1)",
        "Løs((x + 1)^100 = 2)",
        // Svaret eller en feilmelding, avhengig av hvor rask maskinen er.
        "Forenkle(((x + y + z)^12 - 1)/((x - y + z)^11 + 2))",
        "Løs(x^123456789012 = 2)",
        "Deriver(x^x^x^x, x, 8)",
        "Integral(x^100000 e^x, x)",
        "Grense(x^100000/e^x, x, inf)",
        "NLøs(sin(x^3) = 0, x, 0, 1000000)",
    ];
    let mut report = Report::new("ressursbruk");
    for input in jobs {
        report.run(input, move || match command(input) {
            Ok(_) => Ok(None),
            Err(e) => Ok(Some(e.to_string())),
        });
    }
    // Lange summer og dype nøstinger fra tolken.
    let long = vec!["x"; 480].join(" + x^2 + ");
    let nested = format!("{}x{}", "sin(".repeat(45), ")".repeat(45));
    for input in [long, nested] {
        report.run("dypt uttrykk", move || {
            let Ok(e) = skolecas_expr::parse(&input) else { return Ok(None) };
            let _ = skolecas_cas::simplify(&e);
            let _ = skolecas_cas::derivative(&e, "x", 1);
            let _ = skolecas_cas::solve(&e, &["x".into()]);
            Ok(None)
        });
    }
    report.finish();
}

/// Trær dypere enn tolken lager avvises før de når de rekursive delene av motoren.
#[test]
fn too_deep_is_refused() {
    let mut deep = Expr::symbol("x");
    for _ in 0..5000 {
        deep = Expr::call("sin", vec![deep]);
    }
    assert_eq!(skolecas_cas::simplify(&deep), Err(skolecas_cas::CasError::TooLarge));
    assert!(skolecas_cas::solve(&deep, &[]).is_err());
    assert!(skolecas_cas::derivative(&deep, "x", 1).is_err());
    // Selve `Expr` frigjøres rekursivt.
    std::mem::forget(deep);
}

/// Funksjonsdrøfting og numerisk løsning mot egen fasit.
#[test]
fn analysis() {
    let mut report = Report::new("drøfting");
    for s in corpus::FUNCTIONS {
        report.run(&format!("Ekstremalpunkt({s})"), move || {
            let e = p(s);
            judged(skolecas_cas::extrema(&e, "x", None), |v| oracle::extrema(&e, &v, -40.0, 40.0))
        });
        report.run(&format!("Vendepunkt({s})"), move || {
            let e = p(s);
            judged(skolecas_cas::inflection_points(&e, "x", None), |v| {
                oracle::inflections(&e, &v, -40.0, 40.0)
            })
        });
        report.run(&format!("Nullpunkt({s})"), move || {
            let e = p(s);
            judged(skolecas_cas::roots(&e, "x", None), |v| oracle::zeros(&e, &v, -50.0, 50.0))
        });
        report.run(&format!("Nullpunkt({s}, -3.5, 7.25)"), move || {
            let e = p(s);
            judged(skolecas_cas::roots(&e, "x", Some((-3.5, 7.25))), |v| {
                oracle::zeros(&e, &v, -3.5, 7.25)
            })
        });
        report.run(&format!("Ekstremalpunkt({s}, -3.5, 7.25)"), move || {
            let e = p(s);
            judged(skolecas_cas::extrema(&e, "x", Some((-3.5, 7.25))), |v| {
                oracle::extrema(&e, &v, -3.4, 7.2)
            })
        });
        for at in ["-2", "0", "1/2", "3"] {
            report.run(&format!("Tangent({s}, {at})"), move || {
                let (e, a) = (p(s), p(at));
                judged(skolecas_cas::tangent(&e, "x", &a), |line| {
                    oracle::tangent(&e, oracle::ev(&a, &oracle::Vals::default()), &line)
                })
            });
        }
        report.run(&format!("NLøs({s} = 1)"), move || {
            let e = p(&format!("{s} = 1"));
            judged(skolecas_cas::nsolve(&e, &["x".into()]), |v| oracle::equation(&e, "x", &v))
        });
    }
    for (s, a, b) in [
        ("sin(x)", 0.0, 100.0),
        ("sin(50x)", 0.0, 10.0),
        ("sin(x)", 0.0, 1e5),
        ("cos(20x) - x/50", -40.0, 40.0),
    ] {
        report.run(&format!("Nullpunkt({s}, {a}, {b})"), move || {
            let e = p(s);
            judged(skolecas_cas::roots(&e, "x", Some((a, b))), |v| {
                oracle::zeros(&e, &v, a, b.min(200.0))
            })
        });
    }
    for (s, a, b) in [("sin(x)", 0.0, 20.0), ("sin(50x)", 0.0, 4.0)] {
        report.run(&format!("Ekstremalpunkt({s}, {a}, {b})"), move || {
            let e = p(s);
            judged(skolecas_cas::extrema(&e, "x", Some((a, b))), |v| {
                oracle::extrema(&e, &v, a + 0.05, b - 0.05)
            })
        });
    }
    report.finish();
}

/// Trær tett oppunder dybdegrensen regnes på en egen stakk og må ikke sprenge kallerens.
#[test]
fn near_the_depth_limit() {
    type Wrap = fn(Expr) -> Expr;
    let shapes: [Wrap; 4] = [
        |e| Expr::call("sin", vec![e]),
        |e| Expr::unary(skolecas_expr::UnaryOp::Neg, e),
        |e| Expr::binary(skolecas_expr::BinaryOp::Add, e, Expr::symbol("x")),
        |e| Expr::binary(skolecas_expr::BinaryOp::Pow, e, Expr::int(2)),
    ];
    for wrap in shapes {
        let deep = (0..595).fold(Expr::symbol("x"), |e, _| wrap(e));
        std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(2 << 20)
                .spawn_scoped(s, || {
                    let _ = skolecas_cas::simplify(&deep);
                    let _ = skolecas_cas::derivative(&deep, "x", 1);
                })
                .expect("tråd")
                .join()
                .expect("ingen panikk");
        });
        std::mem::forget(deep);
    }
}

// --- ode ---
/// `LøsODE` med likningen og betingelsene; svaret settes inn i likningen numerisk.
fn ode_task(
    report: &mut Report,
    equation: String,
    var: &'static str,
    dep: &'static str,
    given: Vec<oracle::ode::Given>,
    required: bool,
) {
    let order = if equation.contains("''") { 2 } else { 1 };
    let conditions: String = given
        .iter()
        .map(|(d, at, v)| format!(", {dep}{}({at}) = {v}", "'".repeat(*d as usize)))
        .collect();
    let label = format!("LøsODE({equation}{conditions})");
    report.run(&label.clone(), move || {
        let Expr::Call { args, .. } = p(&label) else { return Err("tolkes ikke som kall".into()) };
        let result = skolecas_cas::solve_ode(&args);
        if let (true, Err(e)) = (required, &result) {
            return Err(format!("avvist: {e}"));
        }
        judged(result, |answer| {
            oracle::ode::solution(&p(&equation), var, dep, order, &given, &answer)
        })
    });
}

#[test]
fn differential_equations() {
    let mut report = Report::new("differensiallikninger");
    // Skal løses.
    for e in [
        "y' = 2y",
        "y' = x^2 - 1",
        "y' = cos(x) e^x",
        "y' + 2y = 4",
        "y' - y = e^x",
        "y' + 2y = sin(x)",
        "y' - 3y = x^2 cos(2x)",
        "y' + y = x e^(-x)",
        "y' + y/x = x",
        "x y' + 2y = x^3",
        "y' = 2x y",
        "y' = x y + x",
        "y' + tan(x) y = cos(x)",
        "y' = y/(x + 1) + 1",
        "y' = y/(2x)",
        "y' = k (y - 20)",
        "y' = x y^2",
        "y' = y^2",
        "y' = y^3",
        "y' = x/y",
        "y y' = x",
        "y' = 0.2 y (1 - y/100)",
        "y' = k y (1 - y/M)",
        "y' = y^2 - 1",
        "y' = (y - 1)(y - 3) x",
        "y' = x (1 + y^2)",
        "y' = y^2 + 2y + 5",
        "y y' = y",
        "y y' = x y^2",
        "y' = x (y - 2)^2",
        "y' = sqrt(y)",
        "y' = x e^(-y)",
        "y' = e^(x + y)",
        "y' = x e^(2y)",
        "y'' - 5y' + 6y = 0",
        "y'' + 4y' + 4y = 0",
        "y'' + 2y' + 5y = 0",
        "y'' - 2y' - y = 0",
        "y'' + 9y = 0",
        "2y'' + 3y' - 2y = 4",
        // Resonans: høyresiden løser den homogene likningen.
        "y'' - y = e^x",
        "y'' - y = x e^(-x)",
        "y'' + 4y' + 4y = e^(-2x)",
        "y'' + 4y' + 4y = x e^(-2x)",
        "y'' + y = sin(x)",
        "y'' + y = x cos(x)",
        "y'' + 4y = cos(2x)",
        "y'' - 2y' + 5y = e^x sin(2x)",
        "y'' - 3y' = 2x + 1",
        "y'' = 5",
        "y'' = x^2",
        "y'' + y' - 2y = x^2 + 3e^(2x)",
        "y'' - 2y = sin(3x + 1)",
        "y'' + y' = 2^x",
        "y'' + y = cos(-3x) + 1",
    ] {
        ode_task(&mut report, e.to_owned(), "x", "y", Vec::new(), true);
    }
    // Med betingelser.
    let with: &[(&str, &[oracle::ode::Given])] = &[
        ("y' = 2y", &[(0, 0.0, 3.0)]),
        ("y' = 2y", &[(0, 1.0, -2.0)]),
        ("y' = cos(x)", &[(0, 0.0, 2.0)]),
        ("y' + y/x = x", &[(0, -1.0, 4.0)]),
        ("x y' + 2y = x^3", &[(0, 1.0, 1.0)]),
        ("y' = y^2", &[(0, 0.0, 1.0)]),
        // Betingelsen ligger på en løsning konstanten ikke gir.
        ("y' = y^2", &[(0, 0.0, 0.0)]),
        ("y' = y^3", &[(0, 0.0, -1.0)]),
        ("y' = y^3", &[(0, 0.0, 0.0)]),
        ("y' = x/y", &[(0, 0.0, -2.0)]),
        ("y' = -x/y", &[(0, 0.0, 5.0)]),
        ("y' = 0.2 y (1 - y/100)", &[(0, 0.0, 10.0)]),
        ("y' = 0.2 y (1 - y/100)", &[(0, 0.0, 250.0)]),
        ("y' = 0.2 y (1 - y/100)", &[(0, 2.0, -5.0)]),
        ("y' = 0.2 y (1 - y/100)", &[(0, 0.0, 100.0)]),
        ("y' = 0.2 y (1 - y/100)", &[(0, 0.0, 0.0)]),
        ("y' = y^2 - 1", &[(0, 0.0, 0.0)]),
        ("y' = y^2 - 1", &[(0, 0.0, -1.0)]),
        ("y' = 1 + y^2", &[(0, 0.0, 1.0)]),
        ("y' = sqrt(y)", &[(0, 0.0, 4.0)]),
        ("y' = x e^(-y)", &[(0, 0.0, 1.0)]),
        ("y' = e^(x + y)", &[(0, 0.0, -2.0)]),
        ("y'' + 4y' + 4y = 0", &[(0, 0.0, 1.0), (1, 0.0, 0.0)]),
        ("y'' + y = 0", &[(0, 0.0, 0.0), (1, 0.0, 1.0)]),
        ("y'' - 5y' + 6y = 0", &[(0, 1.0, 2.0), (1, 1.0, -1.0)]),
        ("y'' - y = e^x", &[(0, 0.0, 0.0), (1, 0.0, 0.0)]),
        ("y'' + 4y = cos(2x)", &[(0, 0.0, 0.0), (1, 0.0, 0.0)]),
        // To funksjonsverdier (randverdier).
        ("y'' + y = 0", &[(0, 0.0, 1.0), (0, 1.0, 2.0)]),
        ("y'' - y = x", &[(0, 0.0, 1.0), (0, 2.0, 0.0)]),
        ("y'' + 4y' + 13y = 26", &[(0, 0.0, 3.0), (1, 0.0, 1.0)]),
        ("y'' = -9.81", &[(0, 0.0, 100.0), (1, 0.0, 0.0)]),
    ];
    for (e, given) in with {
        ode_task(&mut report, (*e).to_owned(), "x", "y", given.to_vec(), true);
    }
    // Løsningen divisjonen med y tar bort, skal være med.
    report.run("LøsODE(y y' = y) har y = 0", || {
        let Expr::Call { args, .. } = p("LøsODE(y y' = y)") else { return Err("kall".into()) };
        let answer = to_text(&skolecas_cas::solve_ode(&args).map_err(|e| e.to_string())?);
        if answer.contains("y = 0") { Ok(None) } else { Err(answer) }
    });
    // Andre navn og skrivemåter.
    ode_task(&mut report, "N' = 0.2 N (1 - N/500)".into(), "x", "N", vec![(0, 0.0, 50.0)], true);
    ode_task(&mut report, "v' = 9.81 - 0.5 v".into(), "x", "v", vec![(0, 0.0, 0.0)], true);
    ode_task(&mut report, "P' = 3t P".into(), "t", "P", Vec::new(), true);
    // Tilfeldige likninger med konstante koeffisienter, ofte med resonans.
    let mut rng = oracle::Rng(0x0de);
    let mut pick = move |list: &[&str]| list[rng.below(list.len() as u64) as usize].to_owned();
    for _ in 0..60 {
        let (r, s) = (pick(&["-2", "-1", "0", "1", "2"]), pick(&["-2", "-1", "0", "1", "3"]));
        let forced = pick(&[
            "0",
            "1",
            "x",
            "x^2 - 1",
            "e^x",
            "e^(-2x)",
            "x e^(2x)",
            "sin(x)",
            "cos(2x)",
            "e^x cos(x)",
            "3 sin(2x) + x",
            "e^(-x) sin(x)",
        ]);
        let a = pick(&["-4", "-2", "0", "2", "4"]);
        let b = pick(&["-3", "0", "1", "4", "5", "8"]);
        ode_task(
            &mut report,
            format!("y'' + ({a}) y' + ({b}) y = {forced}"),
            "x",
            "y",
            Vec::new(),
            true,
        );
        ode_task(
            &mut report,
            format!("y'' - ({r} + {s}) y' + ({r})({s}) y = {forced}"),
            "x",
            "y",
            vec![(0, 0.0, 1.0), (1, 0.0, -1.0)],
            true,
        );
        ode_task(
            &mut report,
            format!("y' + ({r}) y = {forced}"),
            "x",
            "y",
            vec![(0, 0.0, 2.0)],
            true,
        );
    }
    // Får gjerne avvises, men ikke besvares galt.
    for e in [
        "y' = x + y^2",
        "y' = sin(x y)",
        "y' = y^4",
        "y' = cos(y)",
        "y' = y (1 - y) (2 - y)",
        "y' = y^2 - a",
        "y' = x y^2 + 1",
        "y' = sqrt(x y)",
        "y' = y ln(y)",
        "y' = (x + y)^2",
        "y' = y^(1/3)",
        "y' = abs(y)",
        "y' = x^2 y^(-2)",
        "y' = 1/y^2",
        "y' = 2 sqrt(y - 1)",
        "y' = x sqrt(1 - y^2)",
        "y'' + k^2 y = 0",
        "y'' + x y = 0",
        "y'' + y = tan(x)",
        "y'' + y = 1/x",
        "y' = e^(y^2)",
        "x^2 y' = y",
        "y' + y/x^2 = 0",
        "y' + y = ln(x)",
    ] {
        ode_task(&mut report, e.to_owned(), "x", "y", Vec::new(), false);
        ode_task(&mut report, e.to_owned(), "x", "y", vec![(0, 1.0, 0.5)], false);
        ode_task(&mut report, e.to_owned(), "x", "y", vec![(0, 1.0, -2.0)], false);
    }
    report.finish();
}
// --- /ode ---
