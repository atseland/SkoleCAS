//! Fasit for matriser, Taylorpolynomer, rekker, prosentregning, vekstformelen og trigonometriske
//! likninger og ulikheter. All regning her er egen; motoren brukes bare til å gi svarene.
#![allow(
    clippy::float_cmp,
    reason = "fasiten sammenlikner som brukeren skrev, med egne toleranser der det trengs"
)]

use skolecas_cas::{Mode, degree_solutions, eval_command, simplify};
use skolecas_expr::{BinaryOp, Env, Expr, RelOp, eval_f64, to_text};

use crate::oracle::{Rng, Vals, ev, p, scan_roots};

fn command(text: &str) -> skolecas_cas::Result<Expr> {
    match p(text) {
        Expr::Call { name, args } => eval_command(&name, &args, Mode::Exact),
        other => simplify(&other),
    }
}

fn answer(text: &str) -> Expr {
    command(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn number(e: &Expr) -> f64 {
    ev(e, &Vals::default())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * (1.0 + a.abs().max(b.abs()))
}

// Matriser.

type Grid = Vec<Vec<f64>>;

fn grid(e: &Expr) -> Grid {
    let Expr::Matrix(rows) = e else { panic!("ikke en matrise: {}", to_text(e)) };
    rows.iter().map(|r| r.iter().map(number).collect()).collect()
}

fn written(m: &Grid) -> String {
    let rows: Vec<String> = m
        .iter()
        .map(|r| {
            let r: Vec<String> = r.iter().map(|x| format!("{}", *x as i64)).collect();
            format!("[{}]", r.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

fn random(rng: &mut Rng, rows: usize, columns: usize) -> Grid {
    let mut m: Grid =
        (0..rows).map(|_| (0..columns).map(|_| rng.below(11) as f64 - 5.0).collect()).collect();
    // Annenhver gang er en rad en kombinasjon av de andre, så singulære matriser forekommer.
    if rows > 1 && rng.below(3) == 0 {
        let (a, b) = (m[0].clone(), m[rows - 2].clone());
        m[rows - 1] = a.iter().zip(&b).map(|(x, y)| x - 2.0 * y).collect();
    }
    m
}

fn times(a: &Grid, b: &Grid) -> Grid {
    a.iter()
        .map(|r| (0..b[0].len()).map(|j| r.iter().zip(b).map(|(x, s)| x * s[j]).sum()).collect())
        .collect()
}

/// Laplace-utvikling; eksakt for små heltallsmatriser.
fn det(m: &Grid) -> f64 {
    if m.len() == 1 {
        return m[0][0];
    }
    (0..m.len())
        .map(|j| {
            let minor: Grid = m[1..]
                .iter()
                .map(|r| r.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, v)| *v).collect())
                .collect();
            let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
            sign * m[0][j] * det(&minor)
        })
        .sum()
}

fn rank(m: &Grid) -> usize {
    let mut m = m.clone();
    let mut r = 0;
    for col in 0..m[0].len() {
        let Some(best) = (r..m.len()).max_by(|a, b| m[*a][col].abs().total_cmp(&m[*b][col].abs()))
        else {
            break;
        };
        if m[best][col].abs() < 1e-8 {
            continue;
        }
        m.swap(r, best);
        for i in r + 1..m.len() {
            let k = m[i][col] / m[r][col];
            for j in 0..m[0].len() {
                m[i][j] -= k * m[r][j];
            }
        }
        r += 1;
    }
    r
}

fn alike(a: &Grid, b: &Grid) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| close(*p, *q)))
}

#[test]
fn matrices() {
    let mut rng = Rng(11);
    for _ in 0..120 {
        let n = 1 + rng.below(4) as usize;
        let (a, b) = (random(&mut rng, n, n), random(&mut rng, n, n));
        let (sa, sb) = (written(&a), written(&b));
        let sum: Grid =
            a.iter().zip(&b).map(|(x, y)| x.iter().zip(y).map(|(p, q)| p + q).collect()).collect();
        assert!(alike(&grid(&answer(&format!("{sa} + {sb}"))), &sum), "{sa} + {sb}");
        assert!(alike(&grid(&answer(&format!("{sa} {sb}"))), &times(&a, &b)), "{sa} {sb}");
        assert!(alike(&grid(&answer(&format!("{sa}^3"))), &times(&times(&a, &a), &a)), "{sa}^3");
        let scaled: Grid = a.iter().map(|r| r.iter().map(|x| 3.0 * x).collect()).collect();
        assert!(alike(&grid(&answer(&format!("3 {sa}"))), &scaled));
        let flipped: Grid = (0..n).map(|j| a.iter().map(|r| r[j]).collect()).collect();
        assert!(alike(&grid(&answer(&format!("Transponer({sa})"))), &flipped));
        let d = det(&a);
        assert!(close(number(&answer(&format!("Determinant({sa})"))), d), "det {sa}");
        match command(&format!("Invers({sa})")) {
            Ok(inverse) => {
                assert!(d != 0.0, "invers av singulær {sa}");
                let unit: Grid =
                    (0..n).map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect()).collect();
                assert!(alike(&times(&a, &grid(&inverse)), &unit), "invers {sa}");
            }
            Err(e) => assert!(d == 0.0, "{sa}: {e}"),
        }
    }
    for _ in 0..120 {
        let (rows, columns) = (1 + rng.below(4) as usize, 1 + rng.below(4) as usize);
        let a = random(&mut rng, rows, columns);
        let sa = written(&a);
        let r = rank(&a);
        assert_eq!(number(&answer(&format!("Rang({sa})"))) as usize, r, "{sa}");
        let e = grid(&answer(&format!("Trappeform({sa})")));
        // Ledende enere lenger og lenger til høyre, nuller ellers i pivotkolonnen.
        let mut last = None;
        for (i, row) in e.iter().enumerate() {
            match row.iter().position(|x| x.abs() > 1e-9) {
                Some(j) => {
                    assert!(i < r && close(row[j], 1.0) && last.is_none_or(|l| j > l), "{sa}");
                    assert!(e.iter().enumerate().all(|(k, s)| k == i || s[j].abs() < 1e-9), "{sa}");
                    last = Some(j);
                }
                None => assert!(i >= r, "{sa}"),
            }
        }
        // Samme radrom.
        let mut stacked = a.clone();
        stacked.extend(e.clone());
        assert_eq!(rank(&stacked), r, "{sa}");
    }
}

fn values(solution: &Expr) -> Vec<(String, Expr)> {
    let equation = |e: &Expr| match e {
        Expr::Equation { lhs, rhs } => (to_text(lhs), (**rhs).clone()),
        other => panic!("{}", to_text(other)),
    };
    match solution {
        Expr::List(v) => v.iter().map(equation).collect(),
        other => vec![equation(other)],
    }
}

#[test]
fn linear_systems_and_matrix_equations() {
    let mut rng = Rng(23);
    let (mut none, mut many, mut one) = (0, 0, 0);
    for _ in 0..200 {
        let (rows, unknowns) = (1 + rng.below(3) as usize, 1 + rng.below(3) as usize);
        let m = random(&mut rng, rows, unknowns + 1);
        let a: Grid = m.iter().map(|r| r[..unknowns].to_vec()).collect();
        let consistent = rank(&a) == rank(&m);
        let text = format!("Løs({})", written(&m));
        let Expr::List(solutions) = answer(&text) else { panic!("{text}") };
        let Some(solution) = solutions.first() else {
            assert!(!consistent, "{text}: ingen løsning");
            none += 1;
            continue;
        };
        assert!(consistent, "{text}: {}", to_text(solution));
        if matches!(solution, Expr::Equation { lhs, rhs } if lhs == rhs) {
            assert_eq!(rank(&m), 0);
            continue;
        }
        let found = values(solution);
        assert_eq!(unknowns - found.len(), unknowns - rank(&a), "{text}");
        if found.len() < unknowns {
            many += 1;
        } else {
            one += 1;
        }
        let names = ["x", "y", "z"];
        for round in 0..3 {
            let mut env = Vals::default();
            for (i, name) in names[..unknowns].iter().enumerate() {
                env = env.with(name, 1.7 * f64::from(round) - 0.9 * i as f64);
            }
            let fixed: Vec<(String, f64)> =
                found.iter().map(|(n, e)| (n.clone(), ev(e, &env))).collect();
            for (n, v) in fixed {
                env = env.with(&n, v);
            }
            for row in &m {
                let left: f64 =
                    names[..unknowns].iter().zip(row).map(|(n, k)| k * ev(&p(n), &env)).sum();
                assert!(close(left, row[unknowns]), "{text}: {}", to_text(solution));
            }
        }
    }
    assert!(none > 5 && many > 5 && one > 20, "{none} {many} {one}");
    for _ in 0..80 {
        let n = 1 + rng.below(3) as usize;
        let a = random(&mut rng, n, n);
        let b = random(&mut rng, n, 1);
        let text = format!("Løs({} x = {}; x)", written(&a), written(&b));
        let mut augmented = a.clone();
        for (r, s) in augmented.iter_mut().zip(&b) {
            r.push(s[0]);
        }
        match command(&text) {
            Ok(Expr::List(v)) if v.is_empty() => assert!(rank(&augmented) > rank(&a), "{text}"),
            Ok(Expr::List(v)) => {
                let x = grid(&values(&v[0])[0].1);
                assert!(alike(&times(&a, &x), &b), "{text}");
            }
            Ok(other) => panic!("{text}: {}", to_text(&other)),
            Err(e) => assert!(rank(&augmented) == rank(&a) && rank(&a) < n, "{text}: {e}"),
        }
    }
}

// Taylor.

const TAYLOR: &[(&str, &str)] = &[
    ("e^x", "0"),
    ("e^x", "1"),
    ("sin(x)", "0"),
    ("sin(x)", "π/6"),
    ("cos(x)", "π"),
    ("tan(x)", "0"),
    ("ln(x)", "1"),
    ("ln(1 + x)", "0"),
    ("sqrt(x)", "4"),
    ("cbrt(x)", "-8"),
    ("1/(1 - x)", "0"),
    ("1/x", "-2"),
    ("atan(x)", "0"),
    ("asin(x)", "1/2"),
    ("x e^(-x^2)", "0"),
    ("e^(sin(x))", "0"),
    ("(1 + x)^(1/3)", "0"),
    ("abs(x)", "-3"),
    ("x^4 - 2x + 1", "2"),
    ("x^x", "1"),
    ("1/(1 + x^2)", "1"),
];

#[test]
fn taylor_polynomials() {
    for (f, a) in TAYLOR {
        let function = p(f);
        let at = number(&p(a));
        for order in 0..=5u32 {
            let text = format!("Taylor({f}; x, {a}, {order})");
            let polynomial = answer(&text);
            let error = |h: f64| {
                let env = Vals::one("x", at + h);
                ev(&function, &env) - ev(&polynomial, &env)
            };
            assert!(error(0.0).abs() < 1e-9, "{text}: {}", to_text(&polynomial));
            // Restleddet går mot null som h^(n+1): halveres h, faller det minst så mye.
            for h in [0.08, -0.08] {
                let (big, small) = (error(h).abs(), error(h / 2.0).abs());
                let allowed = big / f64::powi(2.0, order as i32 + 1) * 1.6 + 2e-12;
                assert!(small <= allowed, "{text}: {big:e} → {small:e}, {}", to_text(&polynomial));
            }
        }
    }
}

// Rekker, følger og prosent.

#[test]
fn series_and_sequences() {
    for (term, from) in
        [("1/2^k", 1), ("3 (1/4)^k", 0), ("(-2/3)^k", 0), ("5 (0.9)^k", 2), ("2^k/3^(k+1)", 0)]
    {
        let text = format!("Rekke({term}; k, {from}, inf)");
        let got = number(&answer(&text));
        let t = p(term);
        let partial: f64 = (from..600).map(|k| ev(&t, &Vals::one("k", f64::from(k)))).sum();
        assert!(close(got, partial), "{text}: {got} mot {partial}");
    }
    // Bokstav som kvotient: svaret og konvergensvilkåret.
    for (term, from, ratio) in [
        ("r^k", 0, "r"),
        ("r^k", 1, "r"),
        ("2 (r - 1)^k", 0, "r - 1"),
        ("(r/3)^k", 0, "r/3"),
        ("r^(2k)", 0, "r^2"),
    ] {
        let text = format!("Rekke({term}; k, {from}, inf)");
        let got = answer(&text);
        let Expr::Call { name, args } = &got else { panic!("{text}: {}", to_text(&got)) };
        assert_eq!(name, "Når");
        let t = p(term);
        let q = p(ratio);
        for i in -60..=60 {
            let r = f64::from(i) * 0.0731 + 0.0011;
            let env = Vals::one("r", r);
            let converges = ev(&q, &env).abs() < 1.0;
            let claimed = args[1..].iter().all(|c| match c {
                Expr::Relation { op, lhs, rhs } => {
                    let (a, b) = (ev(lhs, &env), ev(rhs, &env));
                    match op {
                        RelOp::Lt => a < b,
                        RelOp::Ne => a != b,
                        _ => panic!("{}", to_text(c)),
                    }
                }
                other => panic!("{}", to_text(other)),
            });
            assert_eq!(claimed, converges, "{text} i r = {r}");
            if ev(&q, &env).abs() < 0.95 {
                let partial: f64 = (from..900).map(|k| ev(&t, &env.with("k", f64::from(k)))).sum();
                assert!(close(ev(&args[0], &env), partial), "{text} i r = {r}");
            }
        }
    }
    let mut rng = Rng(5);
    for _ in 0..150 {
        let a = rng.below(21) as i64 - 10;
        let d = rng.below(13) as i64 - 6;
        let n = 1 + rng.below(12) as i64;
        let (af, df) = (a as f64, d as f64);
        let term = |i: i64| af + (i - 1) as f64 * df;
        assert!(close(number(&answer(&format!("AritmetiskLedd({a}, {d}, {n})"))), term(n)));
        assert!(close(
            number(&answer(&format!("AritmetiskSum({a}, {d}, {n})"))),
            (1..=n).map(term).sum()
        ));
        let geometric = |i: i64| af * (df / 2.0).powi(i as i32 - 1);
        assert!(close(number(&answer(&format!("GeometriskLedd({a}, {d}/2, {n})"))), geometric(n)));
        assert!(
            close(
                number(&answer(&format!("GeometriskSum({a}, {d}/2, {n})"))),
                (1..=n).map(geometric).sum()
            ),
            "GeometriskSum({a}, {d}/2, {n})"
        );
        if d.abs() < 2 {
            assert!(close(
                number(&answer(&format!("GeometriskSum({a}, {d}/2, inf)"))),
                (1..200).map(geometric).sum()
            ));
        }
    }
    // Med bokstaver.
    for (text, check) in [
        (
            "AritmetiskLedd(a, d, n)",
            Box::new(|a: f64, d: f64, n: i32| a + f64::from(n - 1) * d)
                as Box<dyn Fn(f64, f64, i32) -> f64>,
        ),
        ("AritmetiskSum(a, d, n)", Box::new(|a, d, n| (0..n).map(|i| a + f64::from(i) * d).sum())),
        ("GeometriskLedd(a, d, n)", Box::new(|a, d: f64, n| a * d.powi(n - 1))),
        ("GeometriskSum(a, d, n)", Box::new(|a, d: f64, n| (0..n).map(|i| a * d.powi(i)).sum())),
    ] {
        let got = answer(text);
        let value = match &got {
            Expr::Call { name, args } if name == "Når" => &args[0],
            other => other,
        };
        for n in 1..7 {
            let env = Vals::one("a", 1.3).with("d", -0.7).with("n", f64::from(n));
            assert!(close(ev(value, &env), check(1.3, -0.7, n)), "{text} = {}", to_text(&got));
        }
    }
}

#[test]
fn percent_and_growth() {
    let mut rng = Rng(7);
    for _ in 0..200 {
        let p_ = (rng.below(4001) as f64 - 2000.0) / 10.0;
        let g = 1.0 + rng.below(100_000) as f64 / 8.0;
        let new = 1.0 + rng.below(100_000) as f64 / 8.0;
        assert!(close(number(&answer(&format!("Prosent({p_}, {g})"))), p_ / 100.0 * g));
        let factor = number(&answer(&format!("Vekstfaktor({p_})")));
        assert!(close(factor, 1.0 + p_ / 100.0), "Vekstfaktor({p_})");
        assert!(close(number(&answer(&format!("ProsentFraVekstfaktor({factor})"))), p_));
        let change = number(&answer(&format!("Prosentendring({g}, {new})")));
        assert!(close(g * (1.0 + change / 100.0), new));
    }
    // Vekstformelen løst for prosenten, med betingelsene.
    for text in [
        "Løs(K = K0 (1 + r/100)^n; r)",
        "Løs(K = K0*(1 + r/100)^n; r)",
        "Løs(K0 (1 + r/100)^n = K; r)",
    ] {
        let Expr::List(v) = answer(text) else { panic!("{text}") };
        assert_eq!(v.len(), 1, "{text}");
        let Expr::Call { name, args } = &v[0] else { panic!("{text}") };
        assert_eq!(name, "Når");
        let Expr::Equation { rhs, .. } = &args[0] else { panic!("{text}") };
        for _ in 0..300 {
            let k = rng.uniform(1.0, 5000.0);
            let k0 = rng.uniform(1.0, 5000.0);
            let n = rng.uniform(0.7, 20.0) * if rng.below(2) == 0 { 1.0 } else { -1.0 };
            let env = Vals::one("K", k).with("K0", k0).with("n", n);
            let r = ev(rhs, &env);
            assert!(close(k0 * (1.0 + r / 100.0).powf(n), k), "{text}: r = {r} ({k}, {k0}, {n})");
        }
    }
}

// Trigonometri.

const PERIODIC: &[&str] = &[
    "sin(x) = 1/2",
    "sin(x) = 1/3",
    "sin(x) = -sqrt(3)/2",
    "cos(x) = sqrt(2)/2",
    "cos(x) = -1/4",
    "cos(x) = 1",
    "tan(x) = sqrt(3)",
    "tan(x) = -2",
    "sin(2x) = 0",
    "2 cos(3x) = 1",
    "sin(x/2 + π/4) = 1/2",
    "sin(x)^2 = 1/4",
    "sin(x) = cos(x)",
    "2 sin(x)^2 - 3 sin(x) + 1 = 0",
];

fn sides(e: &Expr) -> (Expr, Expr) {
    match e {
        Expr::Equation { lhs, rhs } | Expr::Relation { lhs, rhs, .. } => {
            ((**lhs).clone(), (**rhs).clone())
        }
        other => panic!("{}", to_text(other)),
    }
}

/// Løsningene i svaret: verdien og om den har heltallsparameteren `k`.
fn families(e: &Expr) -> Vec<(Expr, bool)> {
    let Expr::List(v) = e else { panic!("{}", to_text(e)) };
    v.iter()
        .map(|item| {
            let (base, periodic) = match item {
                Expr::Call { name, args } if name == "Når" => {
                    let periodic = args[1..].iter().any(|c| to_text(c) == "Heltall(k)");
                    assert!(
                        args[1..]
                            .iter()
                            .all(|c| ["Heltall(k)", "Grader()"].contains(&to_text(c).as_str()))
                    );
                    (&args[0], periodic)
                }
                other => (other, false),
            };
            (sides(base).1, periodic)
        })
        .collect()
}

struct Degrees(Vals);

impl Env for Degrees {
    fn var(&self, name: &str) -> Option<f64> {
        self.0.var(name)
    }

    fn degrees(&self) -> bool {
        true
    }
}

/// `sin(x)` skrevet om til `sin(x°)`, slik gradmodus sender likningen til motoren.
fn in_degrees(e: &Expr) -> Expr {
    match e {
        Expr::Call { name, args } if ["sin", "cos", "tan"].contains(&name.as_str()) => Expr::call(
            name.clone(),
            vec![Expr::unary(skolecas_expr::UnaryOp::Degree, args[0].clone())],
        ),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, in_degrees(lhs), in_degrees(rhs)),
        Expr::Equation { lhs, rhs } => Expr::equation(in_degrees(lhs), in_degrees(rhs)),
        Expr::Relation { op, lhs, rhs } => Expr::relation(*op, in_degrees(lhs), in_degrees(rhs)),
        other => other.clone(),
    }
}

fn complete(equation: &Expr, found: &[f64], reach: (f64, f64), what: &str) {
    let (l, r) = sides(equation);
    for root in scan_roots(&l, &r, "x", &Vals::default(), reach.0, reach.1, 20_000) {
        if root < reach.0 + 1e-6 || root > reach.1 - 1e-6 {
            continue;
        }
        assert!(
            found.iter().any(|x| (x - root).abs() < 2e-4),
            "{what}: mangler {root} blant {:?}",
            &found[..found.len().min(20)]
        );
    }
}

#[test]
fn periodic_solutions() {
    for text in PERIODIC {
        let equation = p(text);
        let (l, r) = sides(&equation);
        let got = answer(&format!("Løs({text}; x)"));
        let mut found = Vec::new();
        for (value, periodic) in families(&got) {
            assert!(periodic, "{text}: {}", to_text(&got));
            for k in -40..=40 {
                let x = ev(&value, &Vals::one("k", f64::from(k)));
                let env = Vals::one("x", x);
                assert!(close(ev(&l, &env), ev(&r, &env)), "{text}: x = {x}");
                found.push(x);
            }
        }
        complete(&equation, &found, (-20.0, 20.0), text);
    }
}

/// Gradmodus: svaret lest i grader (der `asin` gir grader) løser likningen lest i grader.
#[test]
fn periodic_solutions_in_degrees() {
    for text in [
        "sin(x) = 1/2",
        "sin(x) = 1/3",
        "cos(x) = -1/4",
        "tan(x) = 3",
        "sin(2x) = 0",
        "2 cos(3x) = 1",
        "cos(x - 30) = sqrt(2)/2",
        "sin(x)^2 = 1/4",
    ] {
        let written = p(text);
        let asked =
            Expr::call("Løs", vec![in_degrees(&written), Expr::options(vec![Expr::symbol("x")])]);
        let Expr::Call { name, args } = &asked else { unreachable!() };
        let engine = eval_command(name, args, Mode::Exact).unwrap();
        let read =
            degree_solutions(&asked, &engine).unwrap_or_else(|| panic!("{text}: ikke merket"));
        assert!(to_text(&read).contains("Grader()"));
        let (l, r) = sides(&written);
        let mut found = Vec::new();
        for (value, periodic) in families(&read) {
            assert!(periodic);
            for k in -8..=8 {
                let x = eval_f64(&value, &Degrees(Vals::one("k", f64::from(k)))).unwrap();
                let env = Degrees(Vals::one("x", x));
                let (a, b) = (eval_f64(&l, &env).unwrap(), eval_f64(&r, &env).unwrap());
                assert!(close(a, b), "{text}: x = {x}° ({})", to_text(&value));
                found.push(x);
            }
        }
        let (a, b) = sides(&in_degrees(&written));
        complete(&Expr::equation(a, b), &found, (-720.0, 720.0), text);
    }
}

const INTERVALS: &[(&str, &str)] =
    &[("0", "2π"), ("0", "π"), ("-π", "π"), ("1", "10"), ("-13/2", "29/3")];

#[test]
fn equations_on_intervals() {
    for text in PERIODIC.iter().copied().chain([
        "x^2 = 4",
        "x^3 - x = 0",
        "e^x = 5",
        "sin(x) = 0",
        "cos(x) = 0",
    ]) {
        let equation = p(text);
        let (l, r) = sides(&equation);
        for (low, high) in INTERVALS {
            let what = format!("Løs({text}, {low} <= x <= {high}; x)");
            let got = answer(&what);
            let (a, b) = (number(&p(low)), number(&p(high)));
            let found: Vec<f64> = families(&got)
                .into_iter()
                .map(|(v, periodic)| {
                    assert!(!periodic, "{what}");
                    number(&v)
                })
                .collect();
            for x in &found {
                let env = Vals::one("x", *x);
                assert!(*x >= a - 1e-9 && *x <= b + 1e-9, "{what}: {x} utenfor");
                assert!(close(ev(&l, &env), ev(&r, &env)), "{what}: x = {x}");
            }
            assert!(found.windows(2).all(|w| w[0] + 1e-7 < w[1]), "{what}: {found:?}");
            complete(&equation, &found, (a, b), &what);
            // Røtter på kantene.
            for edge in [a, b] {
                let env = Vals::one("x", edge);
                if (ev(&l, &env) - ev(&r, &env)).abs() < 1e-12 {
                    assert!(found.iter().any(|x| (x - edge).abs() < 1e-9), "{what}: kanten {edge}");
                }
            }
        }
    }
}

/// Likninger uten eksakt metode: løsningene er tilnærminger fra det numeriske søket.
#[test]
fn approximate_roots_on_intervals() {
    let mut answered = 0;
    for (text, low, high) in [
        ("sin(x) = x/10", "0", "6"),
        ("sin(x) = x/10", "-13/2", "29/3"),
        ("sin(x) = x/10", "-10", "10"),
        ("sin(x) = x/200", "101", "199"),
        ("sin(x) = x/200", "-250", "250"),
        ("sin(x) = (x - 500)/10", "480", "520"),
        ("cos(x) = x/1000", "150", "400"),
        ("e^x = 3x + sin(x)", "-5", "5"),
        ("x^5 - x - 1 = 0", "-3", "3"),
        ("x^3 - 3x + 1 = 0", "-1/2", "2"),
        ("ln(x) = sin(x)", "1/10", "30"),
        ("x + sin(5x) = 130", "120", "140"),
    ] {
        let what = format!("Løs({text}, {low} <= x <= {high}; x)");
        let got = match command(&what) {
            Ok(got) => got,
            Err(e) => {
                eprintln!("avvist {what}: {e}");
                continue;
            }
        };
        answered += 1;
        let equation = p(text);
        let (l, r) = sides(&equation);
        let (a, b) = (number(&p(low)), number(&p(high)));
        let found: Vec<f64> = families(&got).into_iter().map(|(v, _)| number(&v)).collect();
        for x in &found {
            let env = Vals::one("x", *x);
            assert!(*x >= a - 1e-9 && *x <= b + 1e-9, "{what}: {x} utenfor");
            assert!((ev(&l, &env) - ev(&r, &env)).abs() < 1e-6, "{what}: x = {x}");
        }
        complete(&equation, &found, (a, b), &what);
    }
    assert!(answered >= 3, "{answered}");
}

/// Eksakte verdier ved multipler av 30° og 45°.
#[test]
fn special_angles() {
    for degrees in [0, 30, 45, 60, 90, 120, 135, 150, 180, 210, 225, 240, 270, 300, 315, 330] {
        for name in ["sin", "cos", "tan"] {
            if name == "tan" && degrees % 180 == 90 {
                continue;
            }
            let text = format!("{name}({degrees}°)");
            let value = simplify(&p(&text)).unwrap();
            let want = eval_f64(&p(&text), &Vals::default()).unwrap();
            assert!(close(number(&value), want), "{text} = {}", to_text(&value));
            assert!(!to_text(&value).contains(name), "{text} = {}", to_text(&value));
        }
    }
    // Og tilbake: likningene gir vinklene eksakt i gradmodus.
    for (value, want) in [
        ("sin(x) = 1/2", vec![30.0, 150.0]),
        ("sin(x) = sqrt(2)/2", vec![45.0, 135.0]),
        ("sin(x) = -sqrt(3)/2", vec![240.0, 300.0]),
        ("cos(x) = -1/2", vec![120.0, 240.0]),
        ("cos(x) = sqrt(3)/2", vec![30.0, 330.0]),
        ("tan(x) = 1", vec![45.0, 225.0]),
        ("tan(x) = -sqrt(3)", vec![120.0, 300.0]),
        ("tan(x) = sqrt(3)/3", vec![30.0, 210.0]),
    ] {
        let written = p(value);
        let x = Expr::symbol("x");
        let range = Expr::binary(
            BinaryOp::And,
            Expr::relation(RelOp::Le, Expr::int(0), x.clone()),
            Expr::relation(RelOp::Le, x, Expr::int(360)),
        );
        let asked = Expr::call(
            "Løs",
            vec![in_degrees(&written), range, Expr::options(vec![Expr::symbol("x")])],
        );
        let Expr::Call { name, args } = &asked else { unreachable!() };
        let engine = eval_command(name, args, Mode::Exact).unwrap();
        let read = degree_solutions(&asked, &engine).unwrap();
        let found: Vec<f64> = families(&read)
            .into_iter()
            .map(|(v, _)| {
                assert!(!to_text(&v).contains('a'), "{value}: {}", to_text(&v));
                number(&v)
            })
            .collect();
        assert!(
            found.len() == want.len() && found.iter().zip(&want).all(|(a, b)| close(*a, *b)),
            "{value}: {found:?}"
        );
    }
}

/// Matriser med brøker og bokstaver, og alle formene en matriselikning kan ha.
#[test]
fn fraction_and_symbolic_matrices_and_equation_forms() {
    let mut rng = Rng(31);
    for _ in 0..60 {
        let n = 1 + rng.below(3) as usize;
        let mut entry = || format!("{}/{}", rng.below(13) as i64 - 6, 1 + rng.below(5));
        let text: Vec<String> = (0..n)
            .map(|_| format!("[{}]", (0..n).map(|_| entry()).collect::<Vec<_>>().join(", ")))
            .collect();
        let text = format!("[{}]", text.join(", "));
        let a = grid(&answer(&text));
        let d = det(&a);
        assert!(close(number(&answer(&format!("Determinant({text})"))), d), "{text}");
        match command(&format!("Invers({text})")) {
            Ok(inverse) => {
                let unit = times(&a, &grid(&inverse));
                for (i, row) in unit.iter().enumerate() {
                    for (j, x) in row.iter().enumerate() {
                        assert!((x - f64::from(u8::from(i == j))).abs() < 1e-8, "{text}");
                    }
                }
            }
            Err(e) => assert!(d.abs() < 1e-9, "{text}: {e}"),
        }
    }
    for text in [
        "[[a]]",
        "[[a, b], [c, d]]",
        "[[a, 1], [1, a]]",
        "[[a, b, c], [d, a, b], [c, d, a]]",
        "[[x - 1, 2], [3, x + 1]]",
        "[[a, 0, 1, 2], [1, b, 0, 1], [0, 1, c, 0], [2, 0, 1, d]]",
        "[[sqrt(2), 1], [1, sqrt(2)]]",
    ] {
        let determinant = answer(&format!("Determinant({text})"));
        let matrix = p(text);
        let Expr::Matrix(rows) = &matrix else { panic!("{text}") };
        for round in 0..5 {
            let mut env = Vals::default();
            for (i, name) in ["a", "b", "c", "d", "x"].iter().enumerate() {
                env = env.with(name, 0.7 * f64::from(round) - 1.3 + 0.61 * i as f64);
            }
            let numbers: Grid =
                rows.iter().map(|r| r.iter().map(|e| ev(e, &env)).collect()).collect();
            assert!(
                close(ev(&determinant, &env), det(&numbers)),
                "{text}: {}",
                to_text(&determinant)
            );
            let squared = answer(&format!("{text}^2"));
            let Expr::Matrix(s) = &squared else { panic!("{text}") };
            let got: Grid = s.iter().map(|r| r.iter().map(|e| ev(e, &env)).collect()).collect();
            assert!(alike(&got, &times(&numbers, &numbers)), "{text}^2");
        }
    }
    let a: Grid = vec![vec![2.0, 1.0], vec![5.0, 3.0]];
    let c: Grid = vec![vec![1.0, -2.0], vec![0.0, 4.0]];
    let b: Grid = vec![vec![7.0, 3.0], vec![-1.0, 2.0]];
    let (sa, sb, sc) = (written(&a), written(&b), written(&c));
    let plus = |x: &Grid, y: &Grid, k: f64| -> Grid {
        x.iter().zip(y).map(|(r, s)| r.iter().zip(s).map(|(p_, q)| p_ + k * q).collect()).collect()
    };
    type Side<'a> = Box<dyn Fn(&Grid) -> Grid + 'a>;
    let forms: Vec<(String, Side)> = vec![
        (format!("{sa} X = {sb}"), Box::new(|x| times(&a, x))),
        (format!("X {sa} = {sb}"), Box::new(|x| times(x, &a))),
        (format!("{sa} X + {sc} = {sb}"), Box::new(|x| plus(&times(&a, x), &c, 1.0))),
        (format!("{sa} X - {sc} = {sb}"), Box::new(|x| plus(&times(&a, x), &c, -1.0))),
        (format!("{sc} + X {sa} = {sb}"), Box::new(|x| plus(&times(x, &a), &c, 1.0))),
        (format!("{sb} = {sa} X"), Box::new(|x| times(&a, x))),
        (format!("2 X = {sb}"), Box::new(|x| plus(x, x, 1.0))),
        (format!("X + {sc} = {sb}"), Box::new(|x| plus(x, &c, 1.0))),
        (format!("X - {sc} = {sb}"), Box::new(|x| plus(x, &c, -1.0))),
    ];
    for (equation, side) in &forms {
        let text = format!("Løs({equation}; X)");
        let Expr::List(v) = answer(&text) else { panic!("{text}") };
        assert_eq!(v.len(), 1, "{text}");
        let x = grid(&values(&v[0])[0].1);
        assert!(alike(&side(&x), &b), "{text}: {x:?}");
    }
    for refused in [
        format!("Løs({sc} - X = {sb}; X)"),
        format!("Løs(X X = {sb}; X)"),
        format!("Løs({sa} X {sa} = {sb}; X)"),
    ] {
        assert!(command(&refused).is_err(), "{refused}");
    }
}

const INEQUALITIES: &[&str] = &[
    "sin(x) > 1/2",
    "sin(x) >= 1/2",
    "sin(x) < 1/3",
    "cos(x) <= -sqrt(2)/2",
    "tan(x) > 1",
    "tan(x) <= 0",
    "sin(2x) > 0",
    "sin(x) > cos(x)",
    "sin(x) >= 1",
    "sin(x) < 1",
    "sin(x) > 1",
    "cos(x) >= -1",
    "sin(x) != 0",
    "sin(x)^2 < 1/4",
    "2 sin(x)^2 - 3 sin(x) + 1 <= 0",
    "sin(x) cos(x) > 0",
    "1/sin(x) > 2",
    "x sin(x)^2 >= 0",
    "sqrt(sin(x)) > 1/2",
    "ln(sin(x)) < -1",
    "x^2 > 4",
    "(x - 1)/(x - 2) >= 0",
    "0 < sin(x) < 1/2",
];

fn holds(e: &Expr, x: f64, slack: f64) -> bool {
    match e {
        Expr::Relation { op, lhs, rhs } => {
            let env = Vals::one("x", x);
            let (a, b) = (ev(lhs, &env), ev(rhs, &env));
            if !a.is_finite() || !b.is_finite() {
                return false;
            }
            match op {
                RelOp::Lt => a < b - slack,
                RelOp::Le => a <= b + slack,
                RelOp::Gt => a > b + slack,
                RelOp::Ge => a >= b - slack,
                RelOp::Ne => (a - b).abs() > slack,
            }
        }
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
            holds(lhs, x, slack) && holds(rhs, x, slack)
        }
        other => panic!("{}", to_text(other)),
    }
}

fn relation_leaf(e: &Expr) -> Expr {
    match e {
        Expr::Binary { op: BinaryOp::And, lhs, .. } => relation_leaf(lhs),
        other => other.clone(),
    }
}

#[test]
fn inequalities_on_intervals() {
    let mut refused = Vec::new();
    for text in INEQUALITIES {
        let relation = p(text);
        for (low, high) in INTERVALS {
            let what = format!("Løs({text}, {low} <= x <= {high}; x)");
            let (a, b) = (number(&p(low)), number(&p(high)));
            let expr = p(&format!("Løs({text}, {low} <= x <= {high}; x)"));
            let Expr::Call { name, args } = &expr else { unreachable!() };
            let sols = match eval_command(name, args, Mode::Exact) {
                Ok(Expr::List(v)) => v,
                Ok(other) => panic!("{what}: {}", to_text(&other)),
                Err(e) => {
                    refused.push(format!("{what}: {e}"));
                    continue;
                }
            };
            // (nedre, øvre, nedre lukket, øvre lukket)
            let pieces: Vec<(f64, f64, bool, bool)> = sols
                .iter()
                .map(|s| match s {
                    Expr::Equation { rhs, .. } => (number(rhs), number(rhs), true, true),
                    Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
                        let (
                            Expr::Relation { op: p_, lhs: l, .. },
                            Expr::Relation { op: q, rhs: h, .. },
                        ) = (&**lhs, &**rhs)
                        else {
                            panic!("{what}: {}", to_text(s))
                        };
                        (number(l), number(h), *p_ == RelOp::Le, *q == RelOp::Le)
                    }
                    other => panic!("{what}: {}", to_text(other)),
                })
                .collect();
            let member = |x: f64| {
                pieces.iter().any(|(l, h, lc, hc)| {
                    (x > *l || (*lc && x == *l)) && (x < *h || (*hc && x == *h))
                })
            };
            for i in 0..=4000 {
                let x = a + (b - a) * (f64::from(i) + 0.3137) / 4001.0;
                if pieces.iter().any(|(l, h, ..)| (x - l).abs() < 1e-7 || (x - h).abs() < 1e-7) {
                    continue;
                }
                assert_eq!(member(x), holds(&relation, x, 0.0), "{what} i x = {x}: {pieces:?}");
            }
            // En pol eller kant av definisjonsmengden i flyttall (`tan(π/2)`, `ln(sin(π))`): der
            // endrer verdien seg voldsomt for et ørlite steg, og den sier ingenting.
            let pole = |x: f64| {
                let (l, r) = sides(&relation_leaf(&relation));
                [l, r].iter().any(|side| {
                    let at = |t: f64| ev(side, &Vals::one("x", t));
                    let here = at(x);
                    [x - 1e-12, x + 1e-12].iter().any(|t| {
                        let step = (at(*t) - here).abs();
                        step.is_nan() || step >= 1e-3
                    })
                })
            };
            for (l, h, lc, hc) in &pieces {
                assert!(*l >= a - 1e-9 && *h <= b + 1e-9, "{what}: utenfor intervallet");
                for (x, closed) in [(*l, *lc), (*h, *hc)] {
                    if closed {
                        assert!(
                            holds(&relation, x, 1e-9) || holds(&relation, x, -1e-9),
                            "{what}: {x} er med"
                        );
                    } else if (x - a).abs() > 1e-9 && (x - b).abs() > 1e-9 && !pole(x) {
                        assert!(!holds(&relation, x, 1e-9), "{what}: {x} mangler");
                    }
                }
            }
            // Isolerte punkter og kanter som svaret utelater.
            for x in [a, b] {
                if pole(x) {
                    assert!(!member(x), "{what}: polen {x}");
                    continue;
                }
                assert_eq!(
                    member(x)
                        || pieces.iter().any(|(l, h, lc, hc)| (*lc && (x - l).abs() < 1e-9)
                            || (*hc && (x - h).abs() < 1e-9)),
                    holds(&relation, x, 1e-9) || (holds(&relation, x, -1e-9) && member(x)),
                    "{what}: kanten {x}: {pieces:?}"
                );
            }
        }
    }
    eprintln!("avvist: {refused:#?}");
    assert!(refused.len() <= 6, "{} avvist: {refused:#?}", refused.len());
}
