//! Motstandstester: hvert svar kontrolleres mot en uavhengig numerisk fasit.
//! En ærlig feilmelding er lov; et galt svar er ikke det.

mod corpus;
mod oracle;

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
