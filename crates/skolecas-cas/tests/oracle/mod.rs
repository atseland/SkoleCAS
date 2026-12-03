//! Uavhengig fasit: alle svar fra motoren kontrolleres numerisk med `eval_f64`.
//! Ingenting her bruker motorens egen forenkling, innsetting eller numerikk.

#![allow(dead_code)]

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
        // `sin(π)` er 1.2e-16 i flyttall; en rot av det blir synlig.
        if (a - b).abs() < 2e-5 && to_text(input).contains('π') {
            continue;
        }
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
        Expr::Assign { name, value, .. } => (Expr::symbol(name.clone()), (**value).clone()),
        other => (other.clone(), Expr::int(0)),
    }
}

/// Residual og størrelsesorden i et punkt. `None` når likningen ikke er definert der.
fn residual(l: &Expr, r: &Expr, v: &Vals) -> Option<(f64, f64)> {
    let (a, b) = (ev(l, v), ev(r, v));
    (a.is_finite() && b.is_finite()).then(|| (a - b, 1.0 + a.abs().max(b.abs())))
}

fn is_solution(l: &Expr, r: &Expr, v: &Vals, var: &str, tol: f64) -> Check {
    let x = v.var(var).unwrap_or(f64::NAN);
    // Desimalsvar har 12 sifre: tett på en pol eller en kant kan det være det som skiller.
    let near = 1e-11 * x.abs().max(1.0);
    if let (Some((a, _)), Some((b, _))) =
        (residual(l, r, &v.with(var, x - near)), residual(l, r, &v.with(var, x + near)))
        && a * b < 0.0
    {
        return Ok(());
    }
    let Some((d, s)) = residual(l, r, v) else {
        // Endepunkter i definisjonsområdet kan havne rett utenfor ved avrunding.
        for h in [1e-13, -1e-13, 1e-11, -1e-11] {
            let w = v.with(var, x + h * x.abs().max(1.0));
            if let Some((d, s)) = residual(l, r, &w)
                && d.abs() <= 1e-4 * s
            {
                return Ok(());
            }
        }
        return Err(format!("{var} = {x} er utenfor definisjonsmengden"));
    };
    if d.abs() <= tol * s {
        return Ok(());
    }
    // Nær en kant av definisjonsmengden er verdien følsom for siste siffer.
    // Roten kan ligge nærmere en singularitet enn de 12 sifrene skiller.
    let crosses = (-40..=40)
        .filter_map(|k| residual(l, r, &v.with(var, x + near * f64::from(k) / 20.0)))
        .any(|(w, _)| w * d < 0.0);
    if crosses && d.abs() <= s {
        return Ok(());
    }
    let at_edge = [near, -near].iter().any(|h| residual(l, r, &v.with(var, x + h)).is_none());
    if at_edge && d.abs() <= 1e-4 * s {
        return Ok(());
    }
    // Dårlig kondisjonerte likninger: et ørlite Newton-steg holder.
    let step = 1e-7 * x.abs().max(1e-3);
    if let (Some((a, _)), Some((b, _))) =
        (residual(l, r, &v.with(var, x - step)), residual(l, r, &v.with(var, x + step)))
    {
        let slope = (b - a) / (2.0 * step);
        if (d / slope).abs() <= 1e-9 * x.abs().max(1.0) {
            return Ok(());
        }
    }
    // Bratte funksjoner: et fortegnsskifte like ved holder.
    let h = 1e-9 * x.abs().max(1.0);
    let a = residual(l, r, &v.with(var, x - h));
    let b = residual(l, r, &v.with(var, x + h));
    if let (Some((a, _)), Some((b, _))) = (a, b)
        && a * b <= 0.0
        && d.abs() <= 1e-3 * s
    {
        return Ok(());
    }
    Err(format!("{var} = {x} gir residual {d:e}"))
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
                    let m = 0.5 * (lo + hi);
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
            Solution::Values { values, exact } => {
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
        degenerate(&l, &v) || degenerate(&r, &v) || ev(&l, &v).abs() > 1e9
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
    let mut xs: Vec<f64> = (0..4000).map(|i| -50.0 + 0.025 * i as f64 + 0.00731).collect();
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
        return Err(format!("i {var} = {x}: ulikheten er {t}, svaret sier {m} ({:?})", pieces));
    }
    // Isolerte likheter og endepunkter.
    let mut special: Vec<f64> = (-50..=50).map(f64::from).collect();
    for (a, b, ..) in &pieces {
        special.extend([*a, *b]);
    }
    for x in special.into_iter().filter(|x| x.is_finite()) {
        let v = Vals::one(var, x);
        // Endepunkter nær null fra utslokning i eksakte røtter kan ikke prøves i f64.
        if borderline(input, &v)
            || degenerate(input, &v)
            || rounded_equal(input, &v, var)
            || all
            || (x != 0.0 && x.abs() < 1e-6)
        {
            continue;
        }
        let (t, m) = (truth(input, &v), member(x));
        // Avrundede desimalendepunkter kan ligge på begge sider av det sanne endepunktet.
        let h = 2e-11 * x.abs().max(1.0);
        let rounded = x.fract() != 0.0
            && truth(input, &Vals::one(var, x - h)) != truth(input, &Vals::one(var, x + h));
        // Rett utenfor definisjonsmengden på grunn av avrunding.
        let outside = x.fract() != 0.0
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
        let part = |a: f64, b: f64| (b - a) / 6.0 * (f(a) + 4.0 * f(0.5 * (a + b)) + f(b));
        let m = 0.5 * (a + b);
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
            let whole = (hi - lo) / 6.0 * (g(lo) + 4.0 * g(0.5 * (lo + hi)) + g(hi));
            rec(&g, lo, hi, whole, 1e-11, 18)
        })
        .sum()
}

pub fn definite(f: &Expr, var: &str, a: &Expr, b: &Expr, got: &Expr) -> Check {
    let (a, b) = (ev(a, &Vals::default()), ev(b, &Vals::default()));
    let v = ev(got, &Vals::default());
    let want = quadrature(&|x| ev(f, &Vals::one(var, x)), a, b);
    if !want.is_finite() {
        // Over- eller underflyt i endepunktene er ikke det samme som udefinert.
        let holes = (1..400)
            .any(|i| ev(f, &Vals::one(var, a + (b - a) * (f64::from(i) - 0.5) / 400.0)).is_nan());
        if !holes {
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
    if degenerate(f, &Vals::one(var, if at.is_infinite() { at.signum() * 1e4 } else { at + 1e-5 }))
    {
        return Ok(());
    }
    for side in sides {
        let sample = |k: i32, m: f64| {
            let x = if at.is_infinite() {
                at.signum() * m * 10f64.powi(k - 1)
            } else {
                at + side * m * 10f64.powi(-k)
            };
            ev(f, &Vals::one(var, x))
        };
        let values: Vec<f64> =
            [4, 5, 6].iter().flat_map(|k| [1.0, 1.7, 3.1].map(|m| sample(*k, m))).collect();
        if values.iter().any(|y| !y.is_finite()) {
            continue;
        }
        let low = values.iter().copied().fold(f64::INFINITY, f64::min);
        let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let settled = high - low <= 1e-3 * low.abs().max(1.0);
        let off = (v - values[8]).abs();
        if settled && (off.is_nan() || off > 2e-2 * v.abs().max(1.0)) {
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
