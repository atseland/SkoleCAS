//! Uavhengig fasit: alle svar fra motoren kontrolleres numerisk med `eval_f64`.
//! Ingenting her bruker motorens egen forenkling, innsetting eller numerikk.
#![allow(
    clippy::float_cmp,
    reason = "fasiten sammenlikner som brukeren skrev, med egne toleranser der det trengs"
)]
#![allow(dead_code, reason = "delt mellom flere testfiler, og hver bruker bare en del av fasiten")]

pub mod ode;

use skolecas_cas::Solution;
use skolecas_expr::{BinaryOp, Constant, Env, Expr, RelOp, UnaryOp, eval_f64, parse, to_text};

/// Navngitte verdier.
#[derive(Debug, Clone, Default)]
pub struct Vals(pub Vec<(String, f64)>);

impl Env for Vals {
    fn var(&self, name: &str) -> Option<f64> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }
}

impl Vals {
    pub fn one(name: &str, v: f64) -> Self {
        Vals(vec![(name.to_owned(), v)])
    }

    pub fn with(&self, name: &str, v: f64) -> Self {
        let mut out = self.clone();
        out.0.retain(|(n, _)| n != name);
        out.0.push((name.to_owned(), v));
        out
    }
}

pub type Check = Result<(), String>;

pub fn p(s: &str) -> Expr {
    parse(s).unwrap_or_else(|e| panic!("kan ikke tolke «{s}»: {e}"))
}

pub fn ev(e: &Expr, v: &Vals) -> f64 {
    eval_f64(e, v).unwrap_or(f64::NAN)
}

fn mentions_pi(e: &Expr) -> bool {
    matches!(e, Expr::Constant(Constant::Pi)) || e.children().iter().any(|c| mentions_pi(c))
}

/// `sin(π)` er 1,2·10⁻¹⁶ i flyttall og eksakt 0, og under en rot blir forskjellen synlig. En
/// konstant trigonometrisk verdi av π som bare er avrundingsstøy, settes derfor til 0.
fn without_noise(e: &Expr) -> Expr {
    if let Expr::Call { name, args } = e
        && matches!(name.as_str(), "sin" | "cos" | "tan" | "cot")
        && e.free_symbols().is_empty()
        && args.iter().any(mentions_pi)
        && ev(e, &Vals::default()).abs() < 1e-15
    {
        return Expr::int(0);
    }
    e.map_children(without_noise)
}

/// Trigonometri av et stort tall som ikke er skrevet som et tall (`cot(e^30)`): feilen i
/// argumentet slår rett ut i verdien, så to utregninger i flyttall kan gi helt ulike tall.
fn lost_angle(e: &Expr) -> bool {
    let here = match e {
        Expr::Call { name, args } if matches!(name.as_str(), "sin" | "cos" | "tan" | "cot") => {
            args.iter().any(|a| {
                a.free_symbols().is_empty()
                    && !matches!(a, Expr::Number(_))
                    && ev(a, &Vals::default()).abs() > 1e6
            })
        }
        _ => false,
    };
    here || e.children().iter().any(|c| lost_angle(c))
}

/// Er et radikand i `e` null både i `x` og tett på begge sider? Da er kjerneregelens `0/0` der
/// (`root(abs(x) - x, 3)` for `x > 0`), selv om funksjonen er konstant og har en derivert.
fn flat_zero_radicand(e: &Expr, var: &str, x: f64) -> bool {
    let radicand = match e {
        Expr::Call { name, args } if matches!(name.as_str(), "sqrt" | "cbrt" | "root") => {
            args.first()
        }
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs }
            if rhs.free_symbols().is_empty() && ev(rhs, &Vals::default()).fract() != 0.0 =>
        {
            Some(&**lhs)
        }
        _ => None,
    };
    let zero = |u: &Expr| [-1e-3, 0.0, 1e-3].iter().all(|d| ev(u, &Vals::one(var, x + d)) == 0.0);
    radicand.is_some_and(zero) || e.children().iter().any(|c| flat_zero_radicand(c, var, x))
}

fn symbols(e: &Expr) -> Vec<String> {
    e.free_symbols().into_iter().collect()
}

/// Deterministisk tilfeldighet (splitmix64).
#[derive(Debug, Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Prøvepunkter med negative verdier og brøker.
const POINTS: [f64; 18] = [
    -7.3, -4.1, -2.6, -1.7, -1.2, -0.83, -0.41, -0.17, 0.13, 0.37, 0.71, 1.19, 1.61, 2.3, 3.7, 5.9,
    9.4, 17.2,
];

fn point(names: &[String], i: usize) -> Vals {
    Vals(
        names
            .iter()
            .enumerate()
            .map(|(k, n)| (n.clone(), POINTS[(i + 7 * k) % POINTS.len()] + 0.0131 * k as f64))
            .collect(),
    )
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

/// Omforming (forenkle/utvid/faktoriser): lik verdi overalt hvor inndata er definert.
pub fn same_function(input: &Expr, output: &Expr) -> Check {
    let (input, output) = (&without_noise(input), &without_noise(output));
    let mut names = symbols(input);
    for n in symbols(output) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    for i in 0..POINTS.len() {
        let v = point(&names, i);
        let a = ev(input, &v);
        if !a.is_finite() || a.abs() > 1e12 {
            continue;
        }
        let b = ev(output, &v);
        if !close(a, b, 1e-7) {
            // Utslokning: godta når inndata selv er ustabil i punktet.
            let jitter = Vals(v.0.iter().map(|(n, x)| (n.clone(), x * (1.0 + 1e-13))).collect());
            if (ev(input, &jitter) - a).abs() > 1e-9 * (1.0 + a.abs()) {
                continue;
            }
            return Err(format!(
                "{} ≠ {} i {:?}: {a} mot {b}",
                to_text(input),
                to_text(output),
                v.0
            ));
        }
    }
    Ok(())
}

fn sides(e: &Expr) -> (Expr, Expr) {
    match e {
        Expr::Equation { lhs, rhs } => ((**lhs).clone(), (**rhs).clone()),
        Expr::Assign { name, pieces, .. } => (Expr::symbol(name.clone()), pieces[0].value.clone()),
        other => (other.clone(), Expr::int(0)),
    }
}

/// Residual og størrelsesorden i et punkt. `None` når likningen ikke er definert der.
fn residual(l: &Expr, r: &Expr, v: &Vals) -> Option<(f64, f64)> {
    let (a, b) = (ev(l, v), ev(r, v));
    (a.is_finite() && b.is_finite()).then(|| (a - b, 1.0 + a.abs().max(b.abs())))
}

/// Er `x` et «pent» tall (nevner som deler 2520)? Slike svar må stemme nøyaktig.
fn simple(x: f64) -> Option<f64> {
    let p = (x * 2520.0).round() / 2520.0;
    // Nær null må avstanden være liten målt mot `x` selv: `-3e-14` er ikke `0`.
    let allowed = if p == 0.0 { 1e-16 } else { 5e-10 * p.abs().max(1.0) };
    ((p - x).abs() <= allowed).then_some(p)
}

/// Pent helt ned til flyttallsstøy: da er det ingen avrunding å skylde på.
fn exactly_simple(x: f64) -> bool {
    simple(x).is_some_and(|p| (p - x).abs() <= 2e-12 * x.abs().max(1.0))
}

/// Godtar `x` bare når likningen er oppfylt der, eller når det finnes et ekte nullpunkt (liten
/// residual i selve nullpunktet) så nær at avrunding forklarer avviket. Poler og hull avvises.
fn is_solution(l: &Expr, r: &Expr, v: &Vals, var: &str, tol: f64) -> Check {
    let x = v.var(var).unwrap_or(f64::NAN);
    let size = x.abs().max(1.0);
    let at = |t: f64| residual(l, r, &v.with(var, t));
    let both_sides = |t: f64, h: f64| at(t - h).is_some() && at(t + h).is_some();
    // Et svar på (eller helt inntil) et punkt der likningen ikke er definert.
    if let Some(p) = simple(x)
        && at(p).is_none()
        && both_sides(p, 1e-7 * size)
    {
        return Err(format!("{var} = {x} er en pol eller et hull"));
    }
    if let Some((d, s)) = at(x)
        && d.abs() <= tol * s
    {
        return Ok(());
    }
    let w = 1e-9 * size;
    if at(x).is_none() && both_sides(x, w) && both_sides(x, 1e-13 * size) {
        return Err(format!("{var} = {x} er en pol eller et hull"));
    }
    // Et ekte nullpunkt innenfor avrundingsfeilen.
    let mut xs: Vec<f64> = (-200..=200).map(|k| x + w * f64::from(k) / 200.0).collect();
    xs.extend((3..=6).flat_map(|k| [x - w * 10f64.powi(-k), x + w * 10f64.powi(-k)]));
    xs.sort_by(f64::total_cmp);
    let defined: Vec<(f64, f64, f64)> =
        xs.iter().filter_map(|t| at(*t).map(|(d, s)| (*t, d, s))).collect();
    for pair in defined.windows(2) {
        let ((mut a, da, _), (mut b, db, _)) = (pair[0], pair[1]);
        if da * db > 0.0 {
            continue;
        }
        for _ in 0..100 {
            let m = f64::midpoint(a, b);
            let Some((dm, _)) = at(m) else { break };
            if (dm < 0.0) == (da < 0.0) {
                a = m;
            } else {
                b = m;
            }
        }
        // Ved en pol vokser residualen mot skiftet; ved en rot blir den liten, enten målt mot
        // sidene eller mot verdiene i ytterkantene av vinduet.
        let ends = defined[0].1.abs().min(defined[defined.len() - 1].1.abs());
        if [a, b]
            .iter()
            .any(|t| at(*t).is_some_and(|(d, s)| d.abs() <= 1e-4 * s || d.abs() <= 1e-3 * ends))
        {
            return Ok(());
        }
    }
    // Kanten av definisjonsmengden: hele den ene siden er udefinert.
    let edge = [-1.0, 1.0]
        .iter()
        .any(|side| [0.25, 0.5, 1.0].iter().all(|k| at(x + side * w * k).is_none()));
    if edge && defined.iter().any(|(_, d, s)| d.abs() <= 1e-4 * s) {
        return Ok(());
    }
    Err(match at(x) {
        Some((d, _)) => format!("{var} = {x} gir residual {d:e}"),
        None => format!("{var} = {x} er utenfor definisjonsmengden"),
    })
}

/// Tett numerisk rotsøk på `[a, b]`, uavhengig av motoren.
pub fn scan_roots(
    l: &Expr,
    r: &Expr,
    var: &str,
    base: &Vals,
    a: f64,
    b: f64,
    n: usize,
) -> Vec<f64> {
    let f = |x: f64| residual(l, r, &base.with(var, x)).map_or(f64::NAN, |(d, _)| d);
    let good =
        |x: f64| residual(l, r, &base.with(var, x)).is_some_and(|(d, s)| d.abs() <= 1e-9 * s);
    let h = (b - a) / n as f64;
    // Litt forskjøvet så vi ikke alltid treffer heltall, men heltallene prøves også.
    let mut xs: Vec<f64> = (0..=n).map(|i| a + h * i as f64 + h * 0.3137).collect();
    xs.extend((-50..=50).map(f64::from));
    xs.sort_by(f64::total_cmp);
    let ys: Vec<f64> = xs.iter().map(|x| f(*x)).collect();
    let mut out = Vec::new();
    for i in 0..xs.len() {
        let (x, y) = (xs[i], ys[i]);
        if y == 0.0 {
            out.push(x);
            continue;
        }
        if i + 1 < xs.len() {
            let z = ys[i + 1];
            if y.is_finite() && z.is_finite() && z != 0.0 && (y < 0.0) != (z < 0.0) {
                let (mut lo, mut hi, mut flo) = (x, xs[i + 1], y);
                for _ in 0..100 {
                    let m = f64::midpoint(lo, hi);
                    let fm = f(m);
                    if (fm < 0.0) == (flo < 0.0) {
                        lo = m;
                        flo = fm;
                    } else {
                        hi = m;
                    }
                }
                if good(lo) {
                    out.push(lo);
                }
            }
        }
        if i > 0 && i + 1 < xs.len() {
            let (q, s) = (ys[i - 1], ys[i + 1]);
            if y.abs() < q.abs() && y.abs() < s.abs() && y.abs() < 0.1 {
                let (mut lo, mut hi) = (xs[i - 1], xs[i + 1]);
                for _ in 0..90 {
                    let c = lo + (hi - lo) / 3.0;
                    let d = hi - (hi - lo) / 3.0;
                    if f(c).abs() < f(d).abs() {
                        hi = d;
                    } else {
                        lo = c;
                    }
                }
                if f(lo).abs() < 1e-12 {
                    out.push(lo);
                }
            }
        }
    }
    // Flate områder (underflyt, avrunding) gir ikke enkeltrøtter.
    out.retain(|x| {
        let flat = |d: f64| f(x + d).abs() < 1e-13;
        !(flat(2e-3) && flat(-2e-3) && flat(1e-3))
    });
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    out
}

fn contains_i(e: &Expr) -> bool {
    matches!(e, Expr::Constant(Constant::I)) || e.children().iter().any(|c| contains_i(c))
}

/// Løsningene av én likning: hver løsning må passe, og ingen røtter i `[-50, 50]` kan mangle.
pub fn equation(input: &Expr, var: &str, sols: &[Solution]) -> Check {
    if sols.iter().any(|s| !s.conditions().is_empty()) {
        return conditional(input, var, sols, &[]);
    }
    let (l, r) = sides(input);
    let mut params = symbols(input);
    params.retain(|n| n != var);
    let base =
        Vals(params.iter().enumerate().map(|(i, n)| (n.clone(), 2.7 + 1.3 * i as f64)).collect());
    let mut found = Vec::new();
    let mut all = false;
    for s in sols {
        match s {
            Solution::All { .. } => all = true,
            Solution::Interval { .. } => return Err("intervall som svar på en likning".into()),
            Solution::Values { values, exact, .. } => {
                let Some((_, e)) = values.iter().find(|(n, _)| n == var) else {
                    return Err("løsningen mangler den ukjente".into());
                };
                if contains_i(e) {
                    return Err(format!("komplekst svar {} over de reelle tallene", to_text(e)));
                }
                let extra: Vec<String> =
                    symbols(e).into_iter().filter(|n| !params.contains(n)).collect();
                let range: Vec<i64> =
                    if extra.is_empty() { vec![0] } else { (-1500..=1500).collect() };
                let mut real = 0;
                let mut seen = 0;
                for k in range {
                    let mut env = base.clone();
                    for n in &extra {
                        env = env.with(n, k as f64);
                    }
                    let x = ev(e, &env);
                    if !x.is_finite() {
                        if extra.is_empty() && params.is_empty() && !ev(e, &env).is_infinite() {
                            return Err(format!("løsningen {} har ingen reell verdi", to_text(e)));
                        }
                        continue;
                    }
                    real += 1;
                    found.push(x);
                    if k.abs() <= 12 {
                        seen += 1;
                        let tol = if *exact { 1e-7 } else { 1e-6 };
                        is_solution(&l, &r, &env.with(var, x), var, tol)
                            .map_err(|m| format!("{} (svar {}, n={k})", m, to_text(e)))?;
                    }
                }
                let _ = (real, seen);
            }
        }
    }
    if all {
        for x in POINTS {
            if let Some((d, s)) = residual(&l, &r, &base.with(var, x))
                && d.abs() > 1e-7 * s
            {
                return Err(format!("«alle tall» er galt i {var} = {x}"));
            }
        }
        return Ok(());
    }
    // Periodiske familier som vokser sakte (`(nπ)^¼`) rekker ikke ut til 50 for de n vi prøver.
    let periodic = sols.iter().any(|s| {
        matches!(s, Solution::Values { values, .. }
        if symbols(&values[0].1).iter().any(|n| !params.contains(n)))
    });
    let reach =
        if periodic { found.iter().fold(0.0, |m: f64, x| m.max(x.abs())).min(50.0) } else { 50.0 };
    // Overflyt i selve inndataene: flyttall kan ikke avgjøre noe.
    let hopeless = |x: f64| {
        let v = base.with(var, x);
        degenerate(&l, &v) || degenerate(&r, &v) || ev(&l, &v).abs() > 1e12
    };
    for root in scan_roots(&l, &r, var, &base, -reach, reach, 40_000) {
        if hopeless(root) || root.abs() > reach {
            continue;
        }
        if !found.iter().any(|x| (x - root).abs() <= 2e-4 * root.abs().max(1.0)) {
            return Err(format!(
                "mangler roten {var} ≈ {root} (fant {:?})",
                &found[..found.len().min(12)]
            ));
        }
    }
    Ok(())
}

/// Sannhetsverdien til en ulikhet (eller kombinasjon) i et punkt. Udefinert er usant.
fn truth(e: &Expr, v: &Vals) -> bool {
    match e {
        Expr::Relation { op, lhs, rhs } => {
            let (a, b) = (ev(lhs, v), ev(rhs, v));
            if !a.is_finite() || !b.is_finite() {
                return false;
            }
            match op {
                RelOp::Lt => a < b,
                RelOp::Le => a <= b,
                RelOp::Gt => a > b,
                RelOp::Ge => a >= b,
                RelOp::Ne => a != b,
            }
        }
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => truth(lhs, v) && truth(rhs, v),
        Expr::Binary { op: BinaryOp::Or, lhs, rhs } => truth(lhs, v) || truth(rhs, v),
        Expr::List(items) => items.iter().all(|i| truth(i, v)),
        _ => false,
    }
}

fn bound(e: &Expr) -> f64 {
    match e {
        Expr::Constant(Constant::Infinity) => f64::INFINITY,
        Expr::Unary { op: UnaryOp::Neg, expr }
            if matches!(**expr, Expr::Constant(Constant::Infinity)) =>
        {
            f64::NEG_INFINITY
        }
        other => ev(other, &Vals::default()),
    }
}

/// Over- eller underflyt et sted i uttrykket: flyttall sier da ingenting om sannheten.
fn degenerate(e: &Expr, v: &Vals) -> bool {
    if let Ok(x) = eval_f64(e, v) {
        if x.is_infinite() || (x != 0.0 && x.abs() < 1e-290) {
            return true;
        }
        let exponential = matches!(e, Expr::Binary { op: BinaryOp::Pow, lhs, .. }
            if lhs.free_symbols().is_empty() && ev(lhs, v) > 0.0);
        if x == 0.0 && exponential {
            return true;
        }
    }
    e.children().iter().any(|c| degenerate(c, v))
}

/// Divisjon med null, logaritme av et ikke-positivt tall eller rot av et negativt (ikke bare
/// overflyt) et sted i uttrykket.
fn outside_domain(e: &Expr, v: &Vals) -> bool {
    let here = match e {
        Expr::Binary { op: BinaryOp::Div, rhs, .. } => ev(rhs, v) == 0.0,
        Expr::Call { name, args } if args.len() == 1 => match name.as_str() {
            "ln" | "lg" => ev(&args[0], v) <= 0.0 && !degenerate(&args[0], v),
            "sqrt" => ev(&args[0], v) < 0.0,
            _ => false,
        },
        _ => false,
    };
    here || e.children().iter().any(|c| outside_domain(c, v))
}

/// Er sidene eksakt like som flyttall uten å være det matematisk (`e^(1e-20) = 1`)?
fn rounded_equal(e: &Expr, v: &Vals, var: &str) -> bool {
    match e {
        Expr::Relation { lhs, rhs, .. } => {
            let (a, b) = (ev(lhs, v), ev(rhs, v));
            let x = v.var(var).unwrap_or(0.0);
            a == b
                && [x * 0.5 + 0.1, x * 0.01 + 0.3].iter().any(|w| {
                    let w = v.with(var, *w);
                    ev(lhs, &w) != ev(rhs, &w)
                })
        }
        other => other.children().iter().any(|c| rounded_equal(c, v, var)),
    }
}

/// En ulikhet: medlemskap i svaret skal stemme med sannhetsverdien i tette stikkprøver.
pub fn inequality(input: &Expr, var: &str, sols: &[Solution]) -> Check {
    // (nedre, øvre, nedre lukket, øvre lukket)
    let mut pieces = Vec::new();
    for s in sols {
        match s {
            Solution::All { .. } => pieces.push((f64::NEG_INFINITY, f64::INFINITY, false, false)),
            Solution::Values { values, .. } => {
                let x = ev(&values[0].1, &Vals::default());
                pieces.push((x, x, true, true));
            }
            Solution::Interval { interval, .. } => {
                let Expr::Interval { start, end, start_closed, end_closed } = interval else {
                    return Err("ugyldig intervall".into());
                };
                let (a, b) = (bound(start), bound(end));
                if a.is_nan() || b.is_nan() || a > b {
                    return Err(format!("ugyldig intervall {}", to_text(interval)));
                }
                pieces.push((a, b, *start_closed, *end_closed));
            }
        }
    }
    let all = pieces.len() == 1
        && pieces[0].0 == f64::NEG_INFINITY
        && pieces[0].1 == f64::INFINITY
        && matches!(sols[0], Solution::All { .. });
    let member = |x: f64| {
        pieces
            .iter()
            .any(|(a, b, ca, cb)| (x > *a || (*ca && x == *a)) && (x < *b || (*cb && x == *b)))
    };
    let near = |x: f64| {
        pieces.iter().any(|(a, b, ..)| {
            (x - a).abs() <= 1e-6 * x.abs().max(1.0) || (x - b).abs() <= 1e-6 * x.abs().max(1.0)
        })
    };
    let mut xs: Vec<f64> = (0..4000).map(|i| -50.0 + 0.025 * f64::from(i) + 0.00731).collect();
    for (a, b, ..) in &pieces {
        for e in [*a, *b] {
            if e.is_finite() {
                xs.extend([-0.1, -1e-3, -1e-5, 1e-5, 1e-3, 0.1].map(|d| e + d));
            }
        }
    }
    xs.extend([-321.7, -77.7, 77.7, 321.7]);
    for x in xs {
        if near(x) {
            continue;
        }
        let v = Vals::one(var, x);
        let t = truth(input, &v);
        let m = member(x);
        if t == m || (all && !defined(input, &v)) {
            continue;
        }
        if borderline(input, &v) || degenerate(input, &v) || rounded_equal(input, &v, var) {
            continue;
        }
        return Err(format!("i {var} = {x}: ulikheten er {t}, svaret sier {m} ({pieces:?})"));
    }
    // Isolerte likheter og endepunkter.
    let mut special: Vec<f64> = (-50..=50).map(f64::from).collect();
    for (a, b, ..) in &pieces {
        special.extend([*a, *b]);
    }
    for x in special.into_iter().filter(|x| x.is_finite()) {
        let v = Vals::one(var, x);
        // Et pent punkt der uttrykkene ikke finnes, kan aldri være med i svaret.
        if !all && simple(x).is_some() && member(x) && outside_domain(input, &v) {
            return Err(format!("{var} = {x} er med i svaret, men uttrykket er udefinert der"));
        }
        // Endepunkter nær null fra utslokning i eksakte røtter kan ikke prøves i f64.
        if borderline(input, &v)
            || degenerate(input, &v)
            || (x.abs() >= 40.0 && rounded_equal(input, &v, var))
            || all
            || (x != 0.0 && x.abs() < 1e-6)
        {
            continue;
        }
        let (t, m) = (truth(input, &v), member(x));
        // Avrundede desimalendepunkter kan ligge på begge sider av det sanne endepunktet.
        let h = 2e-11 * x.abs().max(1.0);
        let rounded = !exactly_simple(x)
            && truth(input, &Vals::one(var, x - h)) != truth(input, &Vals::one(var, x + h));
        // Rett utenfor definisjonsmengden på grunn av avrunding.
        let outside = !exactly_simple(x)
            && [-h, 0.0, h].iter().any(|d| !defined(input, &Vals::one(var, x + d)));
        if t != m && !rounded && !outside {
            return Err(format!("endepunkt {var} = {x}: ulikheten er {t}, svaret sier {m}"));
        }
    }
    Ok(())
}

fn defined(e: &Expr, v: &Vals) -> bool {
    match e {
        Expr::Relation { lhs, rhs, .. } => ev(lhs, v).is_finite() && ev(rhs, v).is_finite(),
        other => other.children().iter().all(|c| defined(c, v)),
    }
}

/// Er sidene så like at avrunding avgjør sannhetsverdien?
fn borderline(e: &Expr, v: &Vals) -> bool {
    match e {
        Expr::Relation { lhs, rhs, .. } => {
            let (a, b) = (ev(lhs, v), ev(rhs, v));
            a.is_finite() && b.is_finite() && a != b && (a - b).abs() <= 1e-9 * (1.0 + a.abs())
        }
        other => other.children().iter().any(|c| borderline(c, v)),
    }
}

/// Et system: hver løsning må oppfylle alle likningene, og (for to eller tre ukjente) skal
/// et eget Newton-søk ikke finne løsninger som mangler.
pub fn system(equations: &[Expr], sols: &[Solution]) -> Check {
    let mut names: Vec<String> = Vec::new();
    for e in equations {
        for n in symbols(e) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    names.sort();
    let both: Vec<(Expr, Expr)> = equations.iter().map(sides).collect();
    let mut found = Vec::new();
    let mut parametric = false;
    for s in sols {
        let Solution::Values { values, .. } = s else {
            parametric = true;
            continue;
        };
        let mut free = Vals::default();
        for (i, n) in names.iter().enumerate() {
            if !values.iter().any(|(v, _)| v == n) {
                free = free.with(n, 1.9 + 0.77 * i as f64);
                parametric = true;
            }
        }
        let mut env = free.clone();
        for (n, e) in values {
            let x = ev(e, &free);
            if !x.is_finite() || contains_i(e) {
                return Err(format!("{n} = {} har ingen reell verdi", to_text(e)));
            }
            env = env.with(n, x);
        }
        for (l, r) in &both {
            match residual(l, r, &env) {
                Some((d, s)) if d.abs() <= 1e-6 * s => {}
                other => {
                    return Err(format!(
                        "{:?} oppfyller ikke {} = {} ({other:?})",
                        env.0,
                        to_text(l),
                        to_text(r)
                    ));
                }
            }
        }
        found.push(names.iter().map(|n| env.var(n).unwrap_or(f64::NAN)).collect::<Vec<_>>());
    }
    if parametric || names.len() != equations.len() || names.len() > 3 {
        return Ok(());
    }
    for q in newton_system(&both, &names) {
        if !found
            .iter()
            .any(|f| f.iter().zip(&q).all(|(a, b)| (a - b).abs() < 1e-4 * b.abs().max(1.0)))
        {
            return Err(format!("mangler løsningen {names:?} ≈ {q:?} (fant {found:?})"));
        }
    }
    Ok(())
}

fn newton_system(equations: &[(Expr, Expr)], names: &[String]) -> Vec<Vec<f64>> {
    let n = names.len();
    let value = |p: &[f64]| -> Vec<f64> {
        let v = Vals(names.iter().cloned().zip(p.iter().copied()).collect());
        equations.iter().map(|(l, r)| residual(l, r, &v).map_or(f64::NAN, |(d, _)| d)).collect()
    };
    let mut out: Vec<Vec<f64>> = Vec::new();
    let mut rng = Rng(7);
    for _ in 0..150 {
        let mut x: Vec<f64> = (0..n).map(|_| rng.uniform(-12.0, 12.0)).collect();
        for _ in 0..60 {
            let f = value(&x);
            if f.iter().any(|v| !v.is_finite()) {
                break;
            }
            let mut m = vec![vec![0.0; n + 1]; n];
            for k in 0..n {
                let mut y = x.clone();
                y[k] += 1e-7;
                let g = value(&y);
                for i in 0..n {
                    m[i][k] = (g[i] - f[i]) / 1e-7;
                }
            }
            for i in 0..n {
                m[i][n] = f[i];
            }
            let mut ok = true;
            for c in 0..n {
                let p = (c..n).max_by(|a, b| m[*a][c].abs().total_cmp(&m[*b][c].abs())).unwrap();
                if m[p][c].abs() <= 1e-12 || m[p][c].is_nan() {
                    ok = false;
                    break;
                }
                m.swap(c, p);
                for i in 0..n {
                    if i != c {
                        let k = m[i][c] / m[c][c];
                        for j in c..=n {
                            m[i][j] -= k * m[c][j];
                        }
                    }
                }
            }
            if !ok {
                break;
            }
            for i in 0..n {
                x[i] -= m[i][n] / m[i][i];
            }
        }
        let f = value(&x);
        if x.iter().all(|v| v.is_finite() && v.abs() < 1e4)
            && f.iter().all(|v| v.abs() < 1e-10)
            && !out.iter().any(|q| q.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-3))
        {
            out.push(x);
        }
    }
    out
}

/// Numerisk derivert med Richardson-ekstrapolasjon. `None` når den ikke er stabil.
fn central(f: &dyn Fn(f64) -> f64, x: f64) -> Option<f64> {
    let d = |h: f64| (f(x + h) - f(x - h)) / (2.0 * h);
    let h = 1e-4 * x.abs().clamp(0.1, 1.0);
    let rich = |h: f64| (4.0 * d(h / 2.0) - d(h)) / 3.0;
    let (a, b) = (rich(h), rich(h / 4.0));
    (a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-6 * (1.0 + a.abs())).then_some(b)
}

/// `g` skal ha den deriverte `f`.
pub fn is_derivative(primitive: &Expr, f: &Expr, var: &str) -> Check {
    let (primitive, f) = (&without_noise(primitive), &without_noise(f));
    let mut params = symbols(f);
    for n in symbols(primitive) {
        if !params.contains(&n) {
            params.push(n);
        }
    }
    params.retain(|n| n != var);
    let base =
        Vals(params.iter().enumerate().map(|(i, n)| (n.clone(), 1.7 + 0.9 * i as f64)).collect());
    let mut checked = 0;
    let mut defined = 0;
    for x in POINTS {
        let at = |t: f64| ev(primitive, &base.with(var, t));
        let want = ev(f, &base.with(var, x));
        if !want.is_finite() || want.abs() > 1e8 {
            continue;
        }
        defined += 1;
        if !at(x).is_finite() || at(x).abs() > 1e9 {
            if !at(x).is_finite() {
                return Err(format!(
                    "{} er udefinert i {var} = {x}, men det er ikke {}",
                    to_text(primitive),
                    to_text(f)
                ));
            }
            continue;
        }
        let Some(got) = central(&at, x) else { continue };
        checked += 1;
        if !close(got, want, 1e-5) {
            return Err(format!(
                "(d/d{var}) {} ≠ {} i {var} = {x}: {got} mot {want}",
                to_text(primitive),
                to_text(f)
            ));
        }
    }
    // Svært lange uttrykk med motsatte kjempeledd kan ikke prøves i flyttall.
    let huge = ev(primitive, &base.with(var, 1.19)).abs() > 1e5;
    if checked == 0 && defined > 3 && to_text(primitive).len() < 300 && !huge {
        return Err(format!("ingen punkter kunne kontrolleres for {}", to_text(primitive)));
    }
    Ok(())
}

/// `got` skal være den deriverte av `f`.
pub fn derivative(f: &Expr, var: &str, got: &Expr) -> Check {
    let (f, got) = (&without_noise(f), &without_noise(got));
    let mut params = symbols(f);
    params.retain(|n| n != var);
    let base =
        Vals(params.iter().enumerate().map(|(i, n)| (n.clone(), 1.7 + 0.9 * i as f64)).collect());
    for x in POINTS {
        let at = |t: f64| ev(f, &base.with(var, t));
        if !at(x).is_finite() || at(x).abs() > 1e8 {
            continue;
        }
        let Some(want) = central(&at, x) else { continue };
        let v = ev(got, &base.with(var, x));
        if v.is_nan() && flat_zero_radicand(f, var, x) {
            continue;
        }
        if !close(v, want, 1e-5) {
            return Err(format!(
                "({})' = {} er galt i {var} = {x}: {v} mot {want}",
                to_text(f),
                to_text(got)
            ));
        }
    }
    Ok(())
}

/// Tanh-sinh-kvadratur (egen implementasjon), delt i heltallspunktene. Tåler integrerbare
/// singulariteter i delepunktene.
pub fn quadrature(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    if a > b {
        return -quadrature(f, b, a);
    }
    let mut cuts = vec![a, b];
    cuts.extend((-60..=60).map(f64::from).filter(|k| *k > a && *k < b));
    cuts.extend((1..16).map(|i| a + (b - a) * f64::from(i) / 16.0));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    cuts.windows(2).map(|w| tanh_sinh(f, w[0], w[1])).sum()
}

fn tanh_sinh(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let half = 0.5 * (b - a);
    let h = 1.0 / 64.0;
    let mut sum = 0.0;
    for k in -256i32..=256 {
        let t = h * f64::from(k);
        let u = std::f64::consts::FRAC_PI_2 * t.sinh();
        let weight = std::f64::consts::FRAC_PI_2 * t.cosh() / u.cosh().powi(2);
        // Avstanden til nærmeste endepunkt regnes uten utslokning.
        let gap = half * (-u.abs()).exp() / u.cosh();
        let x = if k < 0 {
            a + gap
        } else if k > 0 {
            b - gap
        } else {
            a + half
        };
        if x <= a || x >= b {
            // Ved endepunkt 0 kan gap representeres direkte; ellers er bidraget forsvinnende.
            continue;
        }
        let v = f(x);
        if !v.is_finite() {
            return f64::NAN;
        }
        sum += weight * v;
    }
    sum * h * half
}

/// Adaptiv Simpson (egen implementasjon).
pub fn simpson(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    fn rec(f: &dyn Fn(f64) -> f64, a: f64, b: f64, whole: f64, eps: f64, d: u32) -> f64 {
        let part = |a: f64, b: f64| (b - a) / 6.0 * (f(a) + 4.0 * f(f64::midpoint(a, b)) + f(b));
        let m = f64::midpoint(a, b);
        let (left, right) = (part(a, m), part(m, b));
        if d == 0 || (left + right - whole).abs() <= 15.0 * eps {
            return left + right;
        }
        rec(f, a, m, left, eps / 1.5, d - 1) + rec(f, m, b, right, eps / 1.5, d - 1)
    }
    let g = |x: f64| {
        let v = f(x);
        if v.is_finite() { v } else { f(x + 1e-12) }
    };
    let h = (b - a) / 4000.0;
    (0..4000)
        .map(|i| {
            let (lo, hi) = (a + h * f64::from(i), a + h * f64::from(i + 1));
            let whole = (hi - lo) / 6.0 * (g(lo) + 4.0 * g(f64::midpoint(lo, hi)) + g(hi));
            rec(&g, lo, hi, whole, 1e-11, 18)
        })
        .sum()
}

/// Finnes det en singularitet i `[a, b]` der `|f|` vokser minst som `1/|x - s|`?
/// Da divergerer integralet, selv om symmetriske kvadraturpunkter kan nulle det ut.
pub fn divergent(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<f64> {
    let (a, b) = (a.min(b), a.max(b));
    let n = 4000;
    let h = (b - a) / f64::from(n);
    let size = |x: f64| {
        let v = f(x).abs();
        if v.is_nan() { 0.0 } else { v }
    };
    let values: Vec<f64> = (0..=n).map(|i| size(a + h * f64::from(i))).collect();
    for i in 0..values.len() {
        let before = if i == 0 { 0.0 } else { values[i - 1] };
        let after = values.get(i + 1).copied().unwrap_or(0.0);
        if !(values[i] >= before && values[i] >= after && values[i] > 20.0) {
            continue;
        }
        // Snevre inn toppen.
        let (mut lo, mut hi) =
            ((a + h * (i as f64 - 1.0)).max(a), (a + h * (i as f64 + 1.0)).min(b));
        for _ in 0..200 {
            let c = lo + (hi - lo) / 3.0;
            let d = hi - (hi - lo) / 3.0;
            if size(c) > size(d) {
                hi = d;
            } else {
                lo = c;
            }
        }
        let s = f64::midpoint(lo, hi);
        let weight =
            |d: f64| size(s + d).max(if s - d.abs() >= a { size(s - d) } else { 0.0 }) * d.abs();
        for side in [1.0, -1.0] {
            let (near, nearer) = (side * 1e-5, side * 1e-7);
            if s + near > b || s + near < a {
                continue;
            }
            if weight(nearer) > 0.9 * weight(near) && weight(nearer) > 1e-9 {
                return Some(s);
            }
        }
    }
    None
}

pub fn definite(f: &Expr, var: &str, a: &Expr, b: &Expr, got: &Expr) -> Check {
    if lost_angle(f) {
        return Ok(());
    }
    let (f, got) = (&without_noise(f), &without_noise(got));
    let (a, b) = (ev(a, &Vals::default()), ev(b, &Vals::default()));
    let v = ev(got, &Vals::default());
    if let Some(s) = divergent(&|x| ev(f, &Vals::one(var, x)), a, b) {
        return Err(format!(
            "integralet av {} divergerer ved {s}, men svaret er {}",
            to_text(f),
            to_text(got)
        ));
    }
    let want = quadrature(&|x| ev(f, &Vals::one(var, x)), a, b);
    if !want.is_finite() {
        // Over- eller underflyt i endepunktene er ikke det samme som udefinert.
        let holes = (1..400)
            .any(|i| ev(f, &Vals::one(var, a + (b - a) * (f64::from(i) - 0.5) / 400.0)).is_nan());
        if !holes && close(v, simpson(&|x| ev(f, &Vals::one(var, x)), a, b), 1e-4) {
            return Ok(());
        }
        return Err(format!(
            "integralet av {} har ingen verdi, men svaret er {}",
            to_text(f),
            to_text(got)
        ));
    }
    // Singulariteter inne i et delintervall: kontroller med adaptiv Simpson før dom.
    if !close(v, want, 1e-5) && !close(v, simpson(&|x| ev(f, &Vals::one(var, x)), a, b), 1e-5) {
        return Err(format!(
            "∫{} fra {a} til {b} = {} = {v}, kvadratur gir {want}",
            to_text(f),
            to_text(got)
        ));
    }
    Ok(())
}

/// En grense: funksjonsverdier som tydelig har roet seg nær punktet, må stemme med svaret.
pub fn limit(f: &Expr, var: &str, at: f64, got: &Expr) -> Check {
    let v = ev(got, &Vals::default());
    if v.is_nan() {
        return Err(format!("grensen av {} er svart med {}", to_text(f), to_text(got)));
    }
    let sides: &[f64] = if at.is_infinite() { &[1.0] } else { &[1.0, -1.0] };
    if degenerate(f, &Vals::one(var, if at.is_infinite() { at.signum() * 40.0 } else { at + 1e-5 }))
    {
        return Ok(());
    }
    for side in sides {
        let sample = |k: i32, m: f64| {
            let x = if at.is_infinite() {
                at.signum() * m * 10f64.powi(k + 1)
            } else {
                at + side * m * 10f64.powi(-k)
            };
            ev(f, &Vals::one(var, x))
        };
        let overflow = [4, 5, 6].iter().any(|k| {
            let x = if at.is_infinite() {
                at.signum() * 10f64.powi(k + 1)
            } else {
                at + side * 10f64.powi(-k)
            };
            degenerate(f, &Vals::one(var, x))
        });
        if overflow {
            continue;
        }
        let values: Vec<f64> =
            [4, 5, 6].iter().flat_map(|k| [1.0, 1.7, 3.1].map(|m| sample(*k, m))).collect();
        if values.iter().any(|y| !y.is_finite()) {
            continue;
        }
        let low = values.iter().copied().fold(f64::INFINITY, f64::min);
        let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let spread = high - low;
        let settled = if v.is_infinite() {
            // Mot uendelig vokser verdiene. Små verdier som står stille eller krymper målt mot
            // seg selv, gjør ikke det, selv om utslaget er lite målt mot 1.
            spread <= 1e-3 * low.abs().max(high.abs()) || values[8].abs() <= 0.5 * values[0].abs()
        } else {
            spread <= 1e-3 * low.abs().max(1.0)
        };
        let off = (v - values[8]).abs();
        let far = if v.is_infinite() {
            v != values[8] && values[8].abs() < 1e3
        } else {
            off.is_nan() || off > 2e-2 * v.abs().max(1.0)
        };
        if settled && far {
            return Err(format!(
                "lim {} når {var} → {at} (side {side}) er omtrent {}, svaret er {}",
                to_text(f),
                values[8],
                to_text(got)
            ));
        }
    }
    Ok(())
}

fn tuple(e: &Expr) -> Result<(f64, f64), String> {
    match e {
        Expr::Tuple(v) if v.len() == 2 => {
            Ok((ev(&v[0], &Vals::default()), ev(&v[1], &Vals::default())))
        }
        other => Err(format!("ventet et punkt, fikk {}", to_text(other))),
    }
}

/// Er funksjonen pen (endelig, moderat og uten sprang) i et nabolag av `x`?
fn tame(f: &dyn Fn(f64) -> f64, x: f64) -> bool {
    let y = f(x);
    y.is_finite()
        && y.abs() < 1e5
        && [-0.02, -0.01, -1e-4, 1e-4, 0.01, 0.02].iter().all(|d| {
            let v = f(x + d);
            v.is_finite() && (v - y).abs() < 1.0
        })
}

/// Lokale topp- og bunnpunkter: hvert svar må være et, og ingen i `[a, b]` kan mangle. Svar utenfor
/// `[a, b]` er endepunkter av intervallet og sjekkes bare på verdien.
pub fn extrema(f: &Expr, got: &[Expr], a: f64, b: f64) -> Check {
    let at = |x: f64| ev(f, &Vals::one("x", x));
    let mut found = Vec::new();
    for point in got {
        let (x, y) = tuple(point)?;
        found.push(x);
        if !close(at(x), y, 1e-7) {
            return Err(format!("{}: f({x}) = {}, ikke {y}", to_text(f), at(x)));
        }
        // Et endepunkt av definisjonsmengden ligger utenfor `[a, b]` og har bare én side.
        if x < a || x > b {
            continue;
        }
        let h = if x == 0.0 { 1e-4 } else { (1e-4 * x.abs().max(1.0)).min(x.abs() / 2.0) };
        let (left, right) = (at(x - h) - at(x), at(x + h) - at(x));
        let same = left * right;
        if same.is_nan() || same <= 0.0 {
            return Err(format!(
                "{}: {x} er ikke et ekstremalpunkt ({left:e}, {right:e})",
                to_text(f)
            ));
        }
    }
    let n = ((b - a) * 500.0) as usize;
    for i in 1..n {
        let step = (b - a) / n as f64;
        let x = a + step * i as f64 + 0.000_317;
        let (p, y, q) = (at(x - step), at(x), at(x + step));
        let peak = (y > p + 1e-10 && y > q + 1e-10) || (y < p - 1e-10 && y < q - 1e-10);
        // Et hull tett ved (`x^2 + (x/x)` i 0): bunnen av kurven er ikke med i den.
        let hole = || {
            let (low, high) = ((x - step) * 2520.0, (x + step) * 2520.0);
            (low.ceil() as i64..=high.floor() as i64).any(|k| !at(k as f64 / 2520.0).is_finite())
        };
        if peak && tame(&at, x) && !hole() && !found.iter().any(|v| (v - x).abs() <= 3.0 * step) {
            return Err(format!("{}: mangler ekstremalpunkt nær {x} (fant {found:?})", to_text(f)));
        }
    }
    Ok(())
}

/// Vendepunkter: andrederiverte skifter fortegn i hvert svar, og ingen skifter mangler.
pub fn inflections(f: &Expr, got: &[Expr], a: f64, b: f64) -> Check {
    let at = |x: f64| ev(f, &Vals::one("x", x));
    let bend = |x: f64| (at(x + 1e-3) - 2.0 * at(x) + at(x - 1e-3)) / 1e-6;
    let mut found = Vec::new();
    for point in got {
        let (x, y) = tuple(point)?;
        found.push(x);
        if !close(at(x), y, 1e-7) {
            return Err(format!("{}: f({x}) = {}, ikke {y}", to_text(f), at(x)));
        }
        let (left, right) = (bend(x - 5e-3), bend(x + 5e-3));
        let opposite = left * right;
        if opposite.is_nan() || opposite >= 0.0 {
            return Err(format!("{}: {x} er ikke et vendepunkt ({left:e}, {right:e})", to_text(f)));
        }
    }
    let n = ((b - a) * 50.0) as usize;
    let step = (b - a) / n as f64;
    // Forrige punkt med tydelig krumning; svake verdier tett på vendepunktet hoppes over.
    let mut previous: Option<(f64, f64)> = None;
    for i in 1..n {
        let x = a + step * i as f64 + 0.000_317;
        let q = bend(x);
        if q.is_nan() || q.abs() >= 1e3 || !tame(&at, x) {
            previous = None;
            continue;
        }
        if q.abs() <= 1e-2 {
            continue;
        }
        if let Some((w, p)) = previous
            && p * q < 0.0
            && x - w <= 3.5 * step
            && !found.iter().any(|v| *v >= w - step && *v <= x + step)
        {
            return Err(format!("{}: mangler vendepunkt nær {x} (fant {found:?})", to_text(f)));
        }
        previous = Some((x, q));
    }
    Ok(())
}

/// Nullpunkter `x = …` i `[a, b]`.
pub fn zeros(f: &Expr, got: &[Expr], a: f64, b: f64) -> Check {
    let zero = Expr::int(0);
    let mut found = Vec::new();
    for e in got {
        let Expr::Equation { rhs, .. } = e else { return Err("ventet x = …".into()) };
        let x = ev(rhs, &Vals::default());
        found.push(x);
        is_solution(f, &zero, &Vals::one("x", x), "x", 1e-6)?;
    }
    for root in scan_roots(f, &zero, "x", &Vals::default(), a, b, 20_000) {
        // Underflyt (`e^(1/(x + 3))`) ser ut som et nullpunkt.
        if degenerate(f, &Vals::one("x", root)) {
            continue;
        }
        if root >= a
            && root <= b
            && !found.iter().any(|x| (x - root).abs() <= 2e-4 * root.abs().max(1.0))
        {
            return Err(format!("{}: mangler nullpunktet {root} (fant {found:?})", to_text(f)));
        }
    }
    Ok(())
}

/// Tangenten `y = m·x + b` i `x = at`.
pub fn tangent(f: &Expr, at: f64, line: &Expr) -> Check {
    let f = &without_noise(f);
    let value = |x: f64| ev(f, &Vals::one("x", x));
    if !value(at).is_finite() {
        return Err(format!(
            "{} er udefinert i {at}, men har tangent {}",
            to_text(f),
            to_text(line)
        ));
    }
    let Expr::Equation { rhs, .. } = line else { return Err("ventet y = …".into()) };
    let on = |x: f64| ev(rhs, &Vals::one("x", x));
    let slope = on(at + 1.0) - on(at);
    if !close(on(at), value(at), 1e-7) {
        return Err(format!("tangenten {} går ikke gjennom ({at}, {})", to_text(line), value(at)));
    }
    match central(&value, at) {
        Some(m) if !close(slope, m, 1e-5) => {
            Err(format!("tangenten {} har stigning {slope}, ikke {m}", to_text(line)))
        }
        _ => Ok(()),
    }
}

/// Parameterverdier med begge fortegn, store og små.
const SIGNED: [f64; 12] = [-9.3, -4.1, -2.2, -1.3, -0.7, -0.35, 0.45, 0.8, 1.4, 2.6, 3.9, 8.7];

/// Betingede løsninger av en likning med parametre. I hver stikkprøve (med begge fortegn):
/// hver løsning der betingelsene holder, skal oppfylle likningen, og hver rot likningen har,
/// skal være blant disse. `signs` begrenser prøvene til antatte fortegn (`("v", 1.0)`).
pub fn conditional(input: &Expr, var: &str, sols: &[Solution], signs: &[(&str, f64)]) -> Check {
    let (l, r) = sides(input);
    // På øverste nivå leses `v = …` som en tilordning; venstresiden er likevel en parameter.
    let mut params = symbols(&l);
    params.extend(symbols(&r));
    params.sort();
    params.dedup();
    params.retain(|n| n != var);
    let assumed = |n: &str| signs.iter().find(|(s, _)| *s == n).map(|(_, v)| *v);
    let mut rng = Rng(0x5EED);
    let mut used = 0;
    for _ in 0..150 {
        let env = Vals(
            params
                .iter()
                .enumerate()
                .map(|(k, n)| {
                    let v = SIGNED[rng.below(SIGNED.len() as u64) as usize] + 0.0131 * k as f64;
                    (n.clone(), assumed(n).map_or(v, |s| s * v.abs()))
                })
                .collect(),
        );
        let allowed = |x: f64| assumed(var).is_none_or(|s| s * x > 0.0);
        let mut found = Vec::new();
        // Under betingelsene er alle verdier løsning (`x = x`): da er det ingen rot å lete etter.
        let mut everything = false;
        for s in sols {
            let Solution::Values { values, conditions, .. } = s else {
                return Err(format!("uventet svar {s:?}"));
            };
            // `{}` når a = 0: ingen løsning under betingelsene; røttene sjekkes under.
            let Some((_, e)) = values.first() else {
                if conditions.iter().all(|c| truth(c, &env)) {
                    used += 1;
                }
                continue;
            };
            if matches!(e, Expr::Symbol(v) if v == var) {
                if conditions.iter().all(|c| truth(c, &env)) {
                    used += 1;
                    everything = true;
                }
                continue;
            }
            let extra: Vec<String> =
                symbols(e).into_iter().filter(|n| !params.contains(n)).collect();
            let range: Vec<i64> = if extra.is_empty() { vec![0] } else { (-60..=60).collect() };
            // Grenser på heltallsparameteren (`k ≠ 0`) gjelder hvert medlem for seg.
            let (limits, conditions): (Vec<&Expr>, Vec<&Expr>) =
                conditions.iter().partition(|c| symbols(c).iter().any(|n| extra.contains(n)));
            if !conditions.iter().all(|c| truth(c, &env)) {
                continue;
            }
            used += 1;
            for k in range {
                let mut at = env.clone();
                for n in &extra {
                    at = at.with(n, k as f64);
                }
                if !limits.iter().all(|c| truth(c, &at)) {
                    continue;
                }
                let x = ev(e, &at);
                if !x.is_finite() {
                    return Err(format!(
                        "betingelsene holder i {:?}, men {} har ingen verdi",
                        env.0,
                        to_text(e)
                    ));
                }
                if !allowed(x) {
                    // Periodiske familier har medlemmer på begge sider.
                    if extra.is_empty() {
                        return Err(format!("{var} = {x} strider mot antakelsen i {:?}", env.0));
                    }
                    continue;
                }
                found.push(x);
                if k.abs() <= 3 {
                    is_solution(&l, &r, &env.with(var, x), var, 1e-7)
                        .map_err(|m| format!("{m} (svar {} i {:?})", to_text(e), env.0))?;
                }
            }
        }
        // Periodiske familier rekker bare så langt som de heltallene vi prøver.
        let periodic = sols.iter().any(|s| {
            matches!(s, Solution::Values { values, .. }
                if values.first().is_some_and(|(_, e)| symbols(e).iter().any(|n| !params.contains(n))))
        });
        if everything {
            continue;
        }
        let reach = if periodic {
            found.iter().fold(0.0, |m: f64, x| m.max(x.abs())).min(30.0)
        } else {
            30.0
        };
        // Medlemmer som `1/(kπ)` (`k ≠ 0`) samler seg mot null; de nærmeste ses ikke av en endelig
        // prøve.
        let limited = sols.iter().any(|s| {
            matches!(s, Solution::Values { conditions, .. }
                if conditions.iter().any(|c| symbols(c).iter().any(|n| !params.contains(n))))
        });
        for root in scan_roots(&l, &r, var, &env, -reach, reach, 4_000) {
            if limited && root.abs() < 0.05 {
                continue;
            }
            let v = env.with(var, root);
            // `scan_roots` prøver alltid heltallene opp til 50.
            if root.abs() > reach || !allowed(root) || degenerate(&l, &v) || degenerate(&r, &v) {
                continue;
            }
            if !found.iter().any(|x| (x - root).abs() <= 2e-4 * root.abs().max(1.0)) {
                return Err(format!(
                    "mangler roten {var} ≈ {root} i {:?} (fant {:?})",
                    env.0,
                    &found[..found.len().min(8)]
                ));
            }
        }
    }
    if used == 0 && !sols.is_empty() {
        return Err("betingelsene holdt aldri i stikkprøvene".into());
    }
    Ok(())
}

/// `Σ` eller `Π` regnet ledd for ledd.
pub fn brute(term: &Expr, var: &str, env: &Vals, from: i64, to: i64, product: bool) -> f64 {
    (from..=to).fold(if product { 1.0 } else { 0.0 }, |acc, k| {
        let v = ev(term, &env.with(var, k as f64));
        if product { acc * v } else { acc + v }
    })
}

/// Graden til et polynom skrevet som uttrykk; `None` når det ikke er et polynom.
fn degree(e: &Expr, var: &str) -> Option<u32> {
    if !e.free_symbols().contains(var) {
        return Some(0);
    }
    match e {
        Expr::Symbol(_) => Some(1),
        Expr::Unary { op: UnaryOp::Neg, expr } => degree(expr, var),
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => Some(degree(lhs, var)?.max(degree(rhs, var)?)),
            BinaryOp::Mul => Some(degree(lhs, var)? + degree(rhs, var)?),
            BinaryOp::Div => (!rhs.free_symbols().contains(var)).then(|| degree(lhs, var))?,
            BinaryOp::Pow => {
                let k = ev(rhs, &Vals::default());
                (k.fract() == 0.0 && k >= 0.0).then(|| degree(lhs, var).map(|d| d * k as u32))?
            }
            _ => None,
        },
        _ => None,
    }
}

/// Delbrøkformen: hvert ledd har enten ingen nevner, eller nevneren er en potens av en
/// irreduktibel faktor av grad 1 eller 2, og telleren har lavere grad enn faktoren.
pub fn partial_form(e: &Expr, var: &str) -> Check {
    match e {
        Expr::Binary { op: BinaryOp::Add | BinaryOp::Sub, lhs, rhs }
            if degree(e, var).is_none() =>
        {
            partial_form(lhs, var)?;
            partial_form(rhs, var)
        }
        Expr::Unary { op: UnaryOp::Neg, expr } => partial_form(expr, var),
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } if rhs.free_symbols().contains(var) => {
            let bottom = match &**rhs {
                Expr::Binary { op: BinaryOp::Mul, lhs, rhs } if lhs.free_symbols().is_empty() => {
                    rhs
                }
                other => other,
            };
            let base = match bottom {
                Expr::Binary { op: BinaryOp::Pow, lhs, rhs } if rhs.free_symbols().is_empty() => {
                    lhs
                }
                other => other,
            };
            let d = degree(base, var).ok_or("nevneren er ikke et polynom")?;
            let top = degree(lhs, var).ok_or("telleren er ikke et polynom")?;
            if d == 0 || d > 2 || top >= d {
                return Err(format!("{} er ikke en delbrøk", to_text(e)));
            }
            if d == 2 {
                let at = |x: f64| ev(base, &Vals::one(var, x));
                let (c, p, m) = (at(0.0), at(1.0), at(-1.0));
                let (a, b) = (f64::midpoint(p, m) - c, (p - m) / 2.0);
                let disc = b * b - 4.0 * a * c;
                if disc >= 0.0 && disc.sqrt().fract() == 0.0 {
                    return Err(format!("{} kan faktoriseres", to_text(base)));
                }
            }
            Ok(())
        }
        other => {
            degree(other, var).map(|_| ()).ok_or(format!("{} er ikke en delbrøk", to_text(other)))
        }
    }
}
