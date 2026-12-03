//! Numeriske metoder. All flyttallsevaluering går gjennom [`skolecas_expr::eval_f64`].

use skolecas_expr::{EmptyEnv, Env, Expr, Number, eval_f64};

use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Cn, Node};
use crate::precise;

/// Verdien til et konstant uttrykk, også når den er uendelig eller udefinert (NaN).
pub(crate) fn raw_value(node: &Node) -> Option<f64> {
    eval_f64(&convert::to_expr(node).ok()?, &EmptyEnv).ok()
}

/// Verdien til et konstant uttrykk, når den er endelig og til å stole på.
pub(crate) fn value(node: &Node) -> Option<f64> {
    match reliable(node) {
        Value::Good(v) => Some(v).filter(|v| v.is_finite()),
        // Fortegn og størrelse kan fortsatt brukes grovt når leddene nuller ut hverandre.
        Value::Cancelled(v) => Some(v).filter(|v| v.is_finite()),
        Value::Failed => None,
    }
}

pub(crate) enum Value {
    Good(f64),
    /// Leddene nuller nesten ut hverandre, og høyere presisjon er ikke tilgjengelig.
    Cancelled(f64),
    Failed,
}

fn float(node: &Node) -> Option<f64> {
    eval_f64(&convert::to_expr(node).ok()?, &EmptyEnv).ok()
}

/// Størst mulig tap av siffer i en sum inne i uttrykket: `min |sum| / max |ledd|`.
fn cancellation(node: &Node) -> f64 {
    let mut worst = node.children().iter().map(|c| cancellation(c)).fold(1.0, f64::min);
    if let Node::Add(terms) = node
        && !node.has_symbols()
        && let Some(sum) = float(node)
    {
        let largest = terms.iter().filter_map(float).map(f64::abs).fold(0.0, f64::max);
        if largest > 0.0 && largest.is_finite() {
            worst = worst.min(sum.abs() / largest);
        }
    }
    worst
}

/// Største argument en periodisk funksjon kan få når det ikke er et eksakt flyttall. Feilen i
/// argumentet er omtrent `|x|·10^-16`, og den slår rett ut i funksjonsverdien.
const MAX_INEXACT_ANGLE: f64 = 1e6;

/// Har uttrykket en periodisk funksjon av et så stort tall at flyttallsverdien er meningsløs?
fn lost_period(node: &Node) -> bool {
    node.any(&|n| {
        let Node::Func(name, args) = n else { return false };
        let periodic = matches!(name.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc");
        let [a] = args.as_slice() else { return false };
        if !periodic || a.has_symbols() {
            return false;
        }
        let Some(v) = float(a) else { return false };
        // Et tall som er nøyaktig et flyttall, reduseres riktig uansett størrelse.
        v.abs() > MAX_INEXACT_ANGLE
            && !a.as_num().is_some_and(|r| BigRational::from_float(v).as_ref() == Some(r))
    })
}

pub(crate) fn reliable(node: &Node) -> Value {
    if crate::budget::charge(node.size() as u64 / 8) || lost_period(node) {
        return Value::Failed;
    }
    let Some(v) = float(node) else { return Value::Failed };
    let loss = cancellation(node);
    let degenerate = v == 0.0 || !v.is_finite() || v.abs() < f64::MIN_POSITIVE;
    if loss >= 1e-3 && !degenerate {
        return Value::Good(v);
    }
    if let Some(exact) = precise::evaluate(node) {
        return match num_traits::ToPrimitive::to_f64(&exact) {
            // En verdi som ikke er null, men blir 0 eller ∞, kan ikke skrives som flyttall.
            Some(w) if w.is_finite() && (w != 0.0 || exact.is_zero()) => Value::Good(w),
            _ => Value::Failed,
        };
    }
    if loss < 1e-11 { Value::Cancelled(v) } else { Value::Good(v) }
}

/// Et polynom med brøkkoeffisienter, regnet ut slik at utslokning ikke ødelegger verdien.
struct Polynomial {
    exact: Vec<BigRational>,
    float: Vec<f64>,
}

impl Polynomial {
    /// `node` som sum av ledd `c·var^k`, med minst grad 2.
    fn new(node: &Node, var: &str) -> Option<Polynomial> {
        let Node::Add(terms) = node else { return None };
        let mut exact: Vec<BigRational> = Vec::new();
        for t in terms {
            let (c, rest) = node::split_coeff(t);
            let k = match &rest {
                r if r.is_one() => 0,
                Node::Sym(s) if s == var => 1,
                Node::Pow(b, e) if matches!(&**b, Node::Sym(s) if s == var) => e
                    .as_num()
                    .filter(|r| r.is_integer())?
                    .numer()
                    .to_usize()
                    .filter(|k| *k <= 200)?,
                _ => return None,
            };
            if exact.len() <= k {
                exact.resize(k + 1, BigRational::zero());
            }
            exact[k] += c;
        }
        if exact.len() < 3 {
            return None;
        }
        let float = exact.iter().map(|c| c.to_f64()).collect::<Option<Vec<_>>>()?;
        Some(Polynomial { exact, float })
    }

    fn at(&self, x: f64) -> f64 {
        let value = horner(&self.float, x);
        if !value.is_finite() {
            return value;
        }
        let size = self.float.iter().rev().fold(0.0, |acc, c| acc * x.abs() + c.abs());
        let noise = size * f64::EPSILON * self.float.len() as f64 * 2.0;
        // Minst ti riktige sifre i flyttall; ellers regnes det eksakt.
        if value.abs() >= noise * 1e10 {
            return value;
        }
        let Some(x) = BigRational::from_float(x) else { return value };
        if crate::budget::charge(self.exact.len() as u64 * 2) {
            return f64::NAN;
        }
        let exact = self.exact.iter().rev().fold(BigRational::zero(), |acc, c| acc * &x + c);
        exact.to_f64().unwrap_or(value)
    }
}

/// Bytt ut polynomdelene med hjelpenavn, så de kan regnes nøyaktig.
fn extract_polynomials(node: &Node, var: &str, out: &mut Vec<Polynomial>) -> Node {
    if let Some(p) = Polynomial::new(node, var) {
        out.push(p);
        return node::sym(&format!("\u{2}p{}", out.len() - 1));
    }
    match node {
        Node::Func(name, args) => Node::Func(
            name.clone(),
            args.iter().map(|a| extract_polynomials(a, var, out)).collect(),
        ),
        Node::Pow(b, x) => Node::Pow(
            Box::new(extract_polynomials(b, var, out)),
            Box::new(extract_polynomials(x, var, out)),
        ),
        Node::Add(a) => Node::Add(a.iter().map(|c| extract_polynomials(c, var, out)).collect()),
        Node::Mul(a) => Node::Mul(a.iter().map(|c| extract_polynomials(c, var, out)).collect()),
        other => other.clone(),
    }
}

/// En funksjon av én variabel.
pub(crate) struct Fun {
    expr: Expr,
    var: String,
    polynomials: Vec<Polynomial>,
    /// Arbeidsenheter per utregning.
    cost: u64,
}

struct Point<'a> {
    fun: &'a Fun,
    x: f64,
}

impl Env for Point<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        if name == self.fun.var {
            return Some(self.x);
        }
        let index: usize = name.strip_prefix("\u{2}p")?.parse().ok()?;
        self.fun.polynomials.get(index).map(|p| p.at(self.x))
    }
}

impl Fun {
    /// Feiler når uttrykket har andre ukjente enn `var`, eller ikke kan regnes ut.
    pub(crate) fn new(node: &Node, var: &str) -> Result<Fun> {
        let cost = 1 + node.size() as u64 / 4;
        let mut polynomials = Vec::new();
        let node = extract_polynomials(node, var, &mut polynomials);
        let expr = convert::to_expr(&node)?;
        let f = Fun { expr, var: var.to_owned(), polynomials, cost };
        eval_f64(&f.expr, &Point { fun: &f, x: 0.5 })?;
        Ok(f)
    }

    pub(crate) fn at(&self, x: f64) -> f64 {
        // Uten budsjett igjen blir hele kallet forkastet; da er det ingen grunn til å regne.
        if crate::budget::charge(self.cost) {
            return f64::NAN;
        }
        eval_f64(&self.expr, &Point { fun: self, x }).unwrap_or(f64::NAN)
    }
}

/// Halveringsmetoden i et intervall med fortegnsskifte. `None` hvis skiftet skyldes en pol.
fn bisect(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> Option<f64> {
    if crate::budget::charge(200) {
        return None;
    }
    let (mut fa, fb) = (f(a), f(b));
    let reference = fa.abs().min(fb.abs());
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if m <= a || m >= b {
            break;
        }
        let fm = f(m);
        if fm == 0.0 {
            return Some(m);
        }
        if !fm.is_finite() {
            return None;
        }
        if (fm < 0.0) == (fa < 0.0) {
            a = m;
            fa = fm;
        } else {
            b = m;
        }
    }
    let m = 0.5 * (a + b);
    let fm = f(m).abs();
    (fm <= 1e-6 || fm < 1e-3 * reference).then_some(m)
}

/// Minste verdi av `|f|` i et intervall (gyllent snitt), for røtter uten fortegnsskifte.
fn minimize_abs(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    const R: f64 = 0.618_033_988_749_894_9;
    for _ in 0..100 {
        let c = b - R * (b - a);
        let d = a + R * (b - a);
        if f(c).abs() < f(d).abs() {
            b = d;
        } else {
            a = c;
        }
    }
    0.5 * (a + b)
}

/// Punktet mellom `a` (der `holds(f)` gjelder) og `b` (der det ikke gjelder).
fn edge(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64, holds: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..100 {
        let m = 0.5 * (a + b);
        if m == a || m == b {
            break;
        }
        let v = f(m);
        if v.is_finite() && holds(v) { a = m } else { b = m }
    }
    0.5 * (a + b)
}

/// Let etter fortegnsskifter i punkter som nærmer seg `edge` logaritmisk fra `from`.
fn approach_edge(f: &dyn Fn(f64) -> f64, edge: f64, from: f64, out: &mut Vec<f64>) {
    let width = from - edge;
    let mut previous = (from, f(from));
    for k in 1..=40 {
        let x = edge + width * 10f64.powf(-0.35 * f64::from(k));
        if x == previous.0 || x == edge {
            break;
        }
        let y = f(x);
        let (p, q) = previous;
        if y.is_finite() && q.is_finite() && y != 0.0 && q != 0.0 && (y < 0.0) != (q < 0.0) {
            out.extend(bisect(f, x.min(p), x.max(p)));
        }
        previous = (x, y);
    }
}

/// En rot uten fortegnsskifte finnes bare med halve presisjonen av `|f|` alene. Prøv et pent
/// tall i nærheten, ellers nullpunktet for den numeriske deriverte.
fn refine_tangent(f: &dyn Fn(f64) -> f64, m: f64) -> f64 {
    let simple = (m * 2520.0).round() / 2520.0;
    if (simple - m).abs() <= 1e-6 && f(simple).abs() <= f(m).abs() {
        return simple;
    }
    let slope = |x: f64| f(x + 1e-5) - f(x - 1e-5);
    let (mut a, mut b) = (m - 1e-6, m + 1e-6);
    let rising = slope(a) > 0.0;
    if (slope(b) > 0.0) == rising {
        return m;
    }
    for _ in 0..40 {
        let c = 0.5 * (a + b);
        if (slope(c) > 0.0) == rising { a = c } else { b = c }
    }
    let c = 0.5 * (a + b);
    if f(c).abs() < 1e-10 { c } else { m }
}

fn scan_points(f: &dyn Fn(f64) -> f64, points: &[f64], out: &mut Vec<f64>) {
    let values: Vec<f64> = points.iter().map(|x| f(*x)).collect();
    for i in 0..points.len() {
        let (x, y) = (points[i], values[i]);
        if y == 0.0 {
            // En rot nummer to kan ligge tett inntil.
            for j in [i.checked_sub(1), Some(i + 1)].into_iter().flatten() {
                if j < points.len() && values[j] != 0.0 {
                    approach_edge(f, x, points[j], out);
                }
            }
            // Områder der funksjonen er konstant null gir ingen enkeltrøtter.
            let flat =
                i > 0 && values[i - 1] == 0.0 || i + 1 < points.len() && values[i + 1] == 0.0;
            if !flat {
                out.push(x);
            }
            continue;
        }
        if i + 1 < points.len() {
            let z = values[i + 1];
            let next = points[i + 1];
            if y.is_finite() && z.is_finite() && z != 0.0 && (y < 0.0) != (z < 0.0) {
                match bisect(f, x, next) {
                    Some(root) => out.push(root),
                    // En pol: det kan ligge røtter tett inntil den.
                    None => {
                        let pole = edge(f, x, next, |v| (v < 0.0) == (y < 0.0));
                        approach_edge(f, pole, x, out);
                        approach_edge(f, pole, next, out);
                    }
                }
            }
            // Kanten av definisjonsmengden (eller en pol i et prøvepunkt).
            if y.is_finite() != z.is_finite() {
                let (inside, outside) = if y.is_finite() { (x, next) } else { (next, x) };
                let border = edge(f, inside, outside, f64::is_finite);
                approach_edge(f, border, inside, out);
            }
        }
        if i > 0 && i + 1 < points.len() {
            let (p, q) = (values[i - 1], values[i + 1]);
            if y.abs() < p.abs() && y.abs() < q.abs() && (p < 0.0) == (q < 0.0) && y.abs() < 1.0 {
                let m = minimize_abs(f, points[i - 1], points[i + 1]);
                if f(m).abs() < 1e-10 {
                    out.push(refine_tangent(f, m));
                }
            }
        }
    }
}

/// Av røtter som ligger nesten oppå hverandre (avrundingsstøy rundt en dobbeltrot) beholdes
/// den med minst `|f|`, eller et pent tall like ved som passer minst like godt.
fn closest(f: &dyn Fn(f64) -> f64, mut roots: Vec<f64>) -> Vec<f64> {
    roots.retain(|r| r.is_finite());
    roots.sort_by(f64::total_cmp);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b.abs().max(1.0);
    let mut out = Vec::new();
    let mut i = 0;
    while i < roots.len() {
        let mut best = roots[i];
        let mut value = f(best).abs();
        let mut j = i + 1;
        while j < roots.len() && near(roots[j - 1], roots[j]) {
            let v = f(roots[j]).abs();
            if v < value {
                (best, value) = (roots[j], v);
            }
            j += 1;
        }
        let simple = (best * 2520.0).round() / 2520.0;
        if near(simple, best) && f(simple).abs() <= value {
            best = simple;
        }
        out.push(best);
        i = j;
    }
    out
}

fn dedupe(mut roots: Vec<f64>) -> Vec<f64> {
    roots.retain(|r| r.is_finite());
    roots.sort_by(f64::total_cmp);
    roots.dedup_by(|a, b| (*a - *b).abs() <= 1e-6 * b.abs().max(1.0));
    roots
        .into_iter()
        .map(|r| {
            // Rydd bort avrundingsstøy.
            let near = (r * 1e9).round() / 1e9;
            // Bare ren avrundingsstøy: små røtter skal ikke miste sifre.
            if (near - r).abs() <= 1e-13 * r.abs() || r.abs() < 1e-13 { near + 0.0 } else { r }
        })
        .collect()
}

/// Flest røtter et intervallsøk lister opp.
const MAX_INTERVAL_ROOTS: usize = 1000;

/// Alle røtter i `[a, b]`: oppløsningen økes til antallet står stille.
pub(crate) fn all_roots_in(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Result<Vec<f64>> {
    let mut found = sampled_roots(f, a, b, 4000);
    for steps in [11_003, 31_009, 90_001] {
        if found.len() > MAX_INTERVAL_ROOTS || crate::budget::charge(steps as u64) {
            break;
        }
        let finer = sampled_roots(f, a, b, steps);
        if finer.len() == found.len() && finer.len() <= MAX_INTERVAL_ROOTS {
            return Ok(finer);
        }
        found = finer;
    }
    unsupported("Røttene ligger for tett til å finnes sikkert. Velg et mindre intervall.")
}

/// Røtter i `[a, b]`.
pub(crate) fn roots_in(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Vec<f64> {
    sampled_roots(f, a, b, 4000)
}

fn sampled_roots(f: &dyn Fn(f64) -> f64, a: f64, b: f64, steps: usize) -> Vec<f64> {
    let h = (b - a) / steps as f64;
    let points: Vec<f64> = (0..=steps).map(|i| a + h * i as f64).collect();
    let mut out = Vec::new();
    scan_points(f, &points, &mut out);
    dedupe(closest(f, out))
}

pub(crate) const MAX_ROOTS: usize = 20;

/// Har uttrykket trigonometriske funksjoner av `var`?
pub(crate) fn has_trig(f: &Node, var: &str) -> bool {
    f.any(&|x| {
        matches!(x, Node::Func(n, _)
            if matches!(n.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc"))
            && x.depends_on(var)
    })
}

/// Har uttrykket funksjoner med sprang?
pub(crate) fn has_steps(f: &Node) -> bool {
    f.any(&|x| {
        matches!(x, Node::Func(n, _)
            if matches!(n.as_str(), "floor" | "ceil" | "round" | "sign" | "mod" | "If"))
    })
}

/// Skifter `f` fortegn et sted langt forbi den ytterste kjente roten i retning `side`?
pub(crate) fn changes_far_out(f: &dyn Fn(f64) -> f64, root: f64, side: f64) -> bool {
    let near = f(root + side * (1.0 + root.abs() * 1e-2));
    if !near.is_finite() || near == 0.0 {
        return false;
    }
    [1e7, 1e9, 1e12, 1e20, 1e40, 1e90]
        .into_iter()
        .filter(|x| *x > root.abs() * 2.0)
        .map(|x| f(side * x))
        .any(|v| !v.is_nan() && v != 0.0 && (v < 0.0) != (near < 0.0))
}

/// Røtter på hele tallinja: tett rundt origo og logaritmisk utover.
pub(crate) fn roots_global(f: &dyn Fn(f64) -> f64) -> Vec<f64> {
    roots_global_counted(f).0
}

/// Som [`roots_global`], og om det fantes flere røtter enn [`MAX_ROOTS`].
pub(crate) fn roots_global_counted(f: &dyn Fn(f64) -> f64) -> (Vec<f64>, bool) {
    roots_global_around(f, &[])
}

/// Som [`roots_global_counted`], med ekstra tette prøver rundt `special` (poler og kanter), der
/// to fortegnsskifter ellers kan gjemme seg mellom to prøvepunkter.
pub(crate) fn roots_global_around(f: &dyn Fn(f64) -> f64, special: &[f64]) -> (Vec<f64>, bool) {
    let mut points: Vec<f64> = Vec::new();
    let far: Vec<f64> = (1..=600).map(|i| 100.0 * 10f64.powf(4.0 * i as f64 / 600.0)).collect();
    points.extend(far.iter().rev().map(|x| -x));
    // Forskyvningen hindrer at prøvepunktene treffer poler i heltall.
    points.extend((-10_000..=10_000).map(|i| i as f64 * 0.01));
    points.extend(far.iter());
    if !special.is_empty() {
        for s in special {
            let size = s.abs().max(1.0);
            points.push(*s);
            for k in 2..=13 {
                for m in [1.0, 3.0] {
                    let d = size * m * 10f64.powi(-k);
                    points.extend([s - d, s + d]);
                }
            }
        }
        points.sort_by(f64::total_cmp);
        points.dedup();
    }
    let mut out = Vec::new();
    scan_points(f, &points, &mut out);
    let mut out = dedupe(closest(f, out));
    // Ved uendelig mange røtter beholdes de nærmest origo.
    let truncated = out.len() > MAX_ROOTS;
    if truncated {
        out.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        out.truncate(MAX_ROOTS);
        out.sort_by(f64::total_cmp);
    }
    (out, truncated)
}

/// Newtons metode med numerisk derivert, startet i `x0`.
pub(crate) fn newton(f: &dyn Fn(f64) -> f64, x0: f64) -> Option<f64> {
    let mut x = x0;
    for _ in 0..100 {
        let y = f(x);
        if !y.is_finite() {
            return None;
        }
        if y == 0.0 {
            return is_root(f, x).then_some(x);
        }
        let h = 1e-6 * x.abs().max(1.0);
        let d = (f(x + h) - f(x - h)) / (2.0 * h);
        if !d.is_finite() || d == 0.0 {
            x += h * 10.0;
            continue;
        }
        let mut step = y / d;
        // Demping: godta bare steg som gjør |f| mindre.
        let mut next = x - step;
        for _ in 0..30 {
            if f(next).abs() < y.abs() {
                break;
            }
            step *= 0.5;
            next = x - step;
        }
        if (next - x).abs() <= 1e-14 * x.abs().max(1.0) {
            x = next;
            break;
        }
        x = next;
    }
    is_root(f, x).then_some(x)
}

/// Er `x` et nullpunkt, og ikke bare et sted der `f` er liten (som `1/x` langt ute)?
fn is_root(f: &dyn Fn(f64) -> f64, x: f64) -> bool {
    let y = f(x);
    if y == 0.0 {
        let h = 1e-3 * x.abs().max(1.0);
        // Underflyt gir hele områder med nuller.
        return f(x - h) != 0.0 || f(x + h) != 0.0;
    }
    if y.is_nan() || y.abs() >= 1e-7 || x.abs() > 1e15 {
        return false;
    }
    let h = 1e-7 * x.abs().max(1.0);
    let (a, b) = (f(x - h), f(x + h));
    if a * b < 0.0 {
        return true;
    }
    // Dobbeltrot: verdien må vokse klart når vi går bort fra punktet.
    let h = 1e-3 * x.abs().max(1.0);
    y.abs() < 1e-10 && f(x - h).abs() > 100.0 * y.abs() && f(x + h).abs() > 100.0 * y.abs()
}

/// Halvering helt ned til maskinpresisjon.
fn halve(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let negative = f(a) < 0.0;
    for _ in 0..2000 {
        let m = 0.5 * (a + b);
        if m <= a || m >= b {
            break;
        }
        let v = f(m);
        if v == 0.0 {
            return m;
        }
        if (v < 0.0) == negative { a = m } else { b = m }
    }
    0.5 * (a + b)
}

fn horner(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |acc, k| acc * x + k)
}

/// Alle reelle røtter i et polynom (koeffisienter fra grad 0), isolert via de deriverte.
pub(crate) fn polynomial_roots(c: &[f64]) -> Vec<f64> {
    if crate::budget::charge((c.len() * c.len()) as u64 * 8) {
        return Vec::new();
    }
    let mut c = c.to_vec();
    while c.last() == Some(&0.0) {
        c.pop();
    }
    match c.len() {
        0 | 1 => return Vec::new(),
        2 => return vec![-c[0] / c[1]],
        _ => {}
    }
    let derivative: Vec<f64> = c.iter().enumerate().skip(1).map(|(i, k)| k * i as f64).collect();
    let lead = c[c.len() - 1];
    let bound = 1.0 + c.iter().map(|k| (k / lead).abs()).fold(0.0, f64::max);
    let mut marks = vec![-bound];
    marks.extend(polynomial_roots(&derivative).into_iter().filter(|x| x.abs() < bound));
    marks.push(bound);
    let f = |x: f64| horner(&c, x);
    // Avrundingsfeilen i Horners metode vokser med summen av leddenes tallverdier.
    let magnitudes: Vec<f64> = c.iter().map(|k| k.abs()).collect();
    let noise = |x: f64| 8.0 * f64::EPSILON * horner(&magnitudes, x.abs()) * c.len() as f64;
    let mut out = Vec::new();
    for w in marks.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (fa, fb) = (f(a), f(b));
        if (fa < 0.0) != (fb < 0.0) && fa != 0.0 && fb != 0.0 {
            // Et polynom har ingen poler, så fortegnsskiftet er alltid en rot.
            out.push(halve(&f, a, b));
        }
    }
    for m in &marks {
        if f(*m).abs() <= noise(*m) {
            out.push(*m);
        }
    }
    dedupe(out)
}

/// Alle komplekse røtter (Durand–Kerner), som `(reell, imaginær)`.
pub(crate) fn complex_roots(c: &[f64]) -> Vec<(f64, f64)> {
    let degree = c.len().saturating_sub(1);
    if degree == 0 {
        return Vec::new();
    }
    let lead = c[degree];
    let c: Vec<f64> = c.iter().map(|k| k / lead).collect();
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let mut seed = (1.0, 0.0);
    let mut z: Vec<(f64, f64)> = (0..degree)
        .map(|_| {
            seed = mul(seed, (0.4, 0.9));
            seed
        })
        .collect();
    for _ in 0..1000 {
        let mut moved = 0.0f64;
        for i in 0..degree {
            let p = c.iter().rev().fold((0.0, 0.0), |acc, k| {
                let t = mul(acc, z[i]);
                (t.0 + k, t.1)
            });
            let mut q = (1.0, 0.0);
            for j in 0..degree {
                if i != j {
                    q = mul(q, (z[i].0 - z[j].0, z[i].1 - z[j].1));
                }
            }
            let n = q.0 * q.0 + q.1 * q.1;
            if n == 0.0 {
                continue;
            }
            let t = mul(p, (q.0 / n, -q.1 / n));
            z[i] = (z[i].0 - t.0, z[i].1 - t.1);
            moved = moved.max(t.0.abs() + t.1.abs());
        }
        if moved < 1e-14 {
            break;
        }
    }
    z.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    z
}

/// Gauss–Kronrod 7/15 på ett delintervall: (verdi, feilanslag).
fn kronrod(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
    const X: [f64; 8] = [
        0.991_455_371_120_812_6,
        0.949_107_912_342_758_5,
        0.864_864_423_359_769_1,
        0.741_531_185_599_394_4,
        0.586_087_235_467_691_1,
        0.405_845_151_377_397_2,
        0.207_784_955_007_898_47,
        0.0,
    ];
    const WK: [f64; 8] = [
        0.022_935_322_010_529_224,
        0.063_092_092_629_978_55,
        0.104_790_010_322_250_18,
        0.140_653_259_715_525_92,
        0.169_004_726_639_267_9,
        0.190_350_578_064_785_4,
        0.204_432_940_075_298_9,
        0.209_482_141_084_727_83,
    ];
    const WG: [f64; 4] = [
        0.129_484_966_168_869_7,
        0.279_705_391_489_276_67,
        0.381_830_050_505_118_9,
        0.417_959_183_673_469_4,
    ];
    let center = 0.5 * (a + b);
    let half = 0.5 * (b - a);
    let middle = f(center);
    let mut k = middle * WK[7];
    let mut g = middle * WG[3];
    for i in 0..7 {
        let v = f(center - half * X[i]) + f(center + half * X[i]);
        k += WK[i] * v;
        if i % 2 == 1 {
            g += WG[i / 2] * v;
        }
    }
    (k * half, ((k - g) * half).abs())
}

/// Flest punkter integranden kan ha strukturen sin samlet rundt.
const MAX_FEATURES: usize = 40;

/// Delepunkter rundt origo i tierpotenser og jevnt utover, ellers forsvinner en smal topp i et
/// bredt intervall.
fn base_cuts(low: f64, high: f64, parts: u32) -> Vec<f64> {
    let mut cuts = vec![low, high, 0.0];
    for k in 0..40 {
        let p = 10f64.powi(k);
        cuts.extend([p, -p, 3.0 * p, -3.0 * p]);
    }
    cuts.extend((1..parts).map(|i| low + (high - low) * f64::from(i) / f64::from(parts)));
    cuts
}

/// Et anslag for integralet over en oppdeling.
struct Estimate {
    total: f64,
    /// Omtrent `∫|f|`, målestokken feilen vurderes mot.
    mass: f64,
}

fn adaptive(f: &dyn Fn(f64) -> f64, mut cuts: Vec<f64>, low: f64, high: f64) -> Result<Estimate> {
    cuts.retain(|c| (low..=high).contains(c));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut first = Vec::with_capacity(cuts.len());
    for w in cuts.windows(2) {
        first.push((w[0], w[1], 0u32, kronrod(f, w[0], w[1])));
    }
    let rough: f64 = first.iter().map(|p| p.3.0.abs()).filter(|v| v.is_finite()).sum();
    let floor = rough.min(1.0);
    let limit = 40_000 + first.len();
    let mut stack: Vec<_> = first.into_iter().rev().collect();
    let (mut total, mut mass, mut error, mut work) = (0.0, 0.0, 0.0, 0);
    while let Some((a, b, depth, (value, err))) = stack.pop() {
        work += 1;
        if value.is_nan() {
            return Err(CasError::Undefined);
        }
        if !value.is_finite() {
            return Err(CasError::DivergentIntegral);
        }
        if err <= 1e-11 * value.abs().max(floor) || err < 1e-300 || depth >= 40 || work > limit {
            total += value;
            mass += value.abs();
            error += err;
        } else {
            let m = 0.5 * (a + b);
            stack.push((m, b, depth + 1, kronrod(f, m, b)));
            stack.push((a, m, depth + 1, kronrod(f, a, m)));
        }
    }
    if error > 1e-8 * total.abs().max(mass.min(1.0)) || total.abs() > 1e15 {
        return Err(CasError::DivergentIntegral);
    }
    Ok(Estimate { total, mass })
}

/// Adaptiv numerisk integrasjon.
///
/// `features` er alle punkter der integranden kan ha en topp eller et knekkpunkt, når de er
/// kjent; da deles det tett rundt dem og endepunktene. Uten dem må to ulike oppdelinger være
/// enige. `piecewise` sier at integranden kan være null på hele delintervaller (`floor`, `max`);
/// ellers avvises en integrand som uten kjente punkter ser ut til å være null overalt.
pub(crate) fn quadrature(
    f: &dyn Fn(f64) -> f64,
    a: f64,
    b: f64,
    features: Option<&[f64]>,
    piecewise: bool,
) -> Result<f64> {
    let (low, high) = (a.min(b), a.max(b));
    let sign = if a <= b { 1.0 } else { -1.0 };
    let features = features.filter(|p| p.len() <= MAX_FEATURES);
    let mut cuts = base_cuts(low, high, 32);
    for c in features.unwrap_or_default().iter().chain([&low, &high]) {
        cuts.push(*c);
        for k in -12..=5 {
            for m in [1.0, 3.0] {
                let d = m * 10f64.powi(k);
                cuts.extend([c - d, c + d]);
            }
        }
    }
    let result = adaptive(f, cuts, low, high)?;
    if features.is_none() {
        let other = adaptive(f, base_cuts(low, high, 47), low, high)?;
        let scale = result.total.abs().max(result.mass.min(1.0));
        let unseen = !piecewise && result.mass < 1e-12;
        if unseen || (result.total - other.total).abs() > 1e-8 * scale {
            return unsupported(
                "Integralet kan ikke regnes ut sikkert: en smal topp i integranden kan bli \
                 oversett.",
            );
        }
    }
    // Ledd som nuller hverandre ut, etterlater avrundingsstøy.
    let noise = result.total.abs() <= 1e-12 * result.mass;
    Ok(if noise { 0.0 } else { sign * result.total })
}

/// Avrund til `digits` gjeldende siffer.
pub(crate) fn round_significant(v: f64, digits: u8) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let digits = usize::from(digits.clamp(1, 17));
    format!("{:.*e}", digits - 1, v).parse().unwrap_or(v)
}

/// Desimaltall som uttrykk. Heltallige verdier skrives uten desimaler.
pub(crate) fn decimal_expr(v: f64, digits: u8) -> Result<Expr> {
    let v = round_significant(v, digits) + 0.0;
    if v.is_nan() {
        return Err(CasError::Undefined);
    }
    if v.is_infinite() {
        let inf = Expr::Constant(skolecas_expr::Constant::Infinity);
        return Ok(if v > 0.0 { inf } else { Expr::negate(inf) });
    }
    let magnitude = v.abs();
    let number = if v.fract() == 0.0 && magnitude < 1e15 {
        Expr::int(magnitude as i64)
    } else {
        Expr::Number(Number::decimal(magnitude).ok_or(CasError::Undefined)?)
    };
    Ok(if v < 0.0 { Expr::negate(number) } else { number })
}

/// Hvor mange av de ønskede sifrene overlever utslokningen når uttrykket bare kan regnes i
/// flyttall?
fn trusted_digits(node: &Node, wanted: u8) -> Result<u8> {
    let loss = cancellation(node);
    if loss >= 1e-3 || precise::evaluate(node).is_some() {
        return Ok(wanted);
    }
    let left = (15.0 + loss.log10()).floor();
    if left < 3.0 {
        return unsupported(
            "Leddene nuller nesten ut hverandre, så desimalverdien blir upålitelig.",
        );
    }
    Ok(wanted.min(left as u8))
}

/// Erstatt alle konstante deluttrykk med desimaltilnærminger.
pub(crate) fn approximate(expr: &Expr, digits: u8) -> Result<Expr> {
    let constant = expr.free_symbols().is_empty();
    if constant
        && matches!(
            expr,
            Expr::Number(_)
                | Expr::Constant(_)
                | Expr::Unary { .. }
                | Expr::Binary { .. }
                | Expr::Call { .. }
        )
        && let Ok(v) = eval_f64(expr, &EmptyEnv)
    {
        let Ok(node) = convert::from_expr(expr) else { return decimal_expr(v, digits) };
        if node.is_zero() || node.any(&|x| *x == Node::Const(Cn::Inf)) {
            return decimal_expr(v, digits);
        }
        if lost_period(&node) {
            return unsupported(
                "Argumentet til en trigonometrisk funksjon er for stort til at desimalverdien \
                 kan regnes ut sikkert.",
            );
        }
        return match reliable(&node) {
            Value::Good(w) if w.is_finite() && w != 0.0 => {
                decimal_expr(w, trusted_digits(&node, digits)?)
            }
            Value::Good(w) if w.is_nan() => decimal_expr(w, digits),
            Value::Good(w) if w == 0.0 && precise::evaluate(&node).is_some() => {
                decimal_expr(w, digits)
            }
            Value::Cancelled(_) => unsupported(
                "Leddene nuller nesten ut hverandre, så desimalverdien blir upålitelig.",
            ),
            _ => unsupported(
                "Tallverdien er for stor eller for liten til å skrives som desimaltall.",
            ),
        };
    }
    let go = |e: &Expr| approximate(e, digits);
    let all = |v: &[Expr]| v.iter().map(go).collect::<Result<Vec<_>>>();
    Ok(match expr {
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)?),
        Expr::Binary { op, lhs, rhs } => {
            // Heltallseksponenter beholdes eksakte: x^2, ikke x^2.0.
            let right = match &**rhs {
                Expr::Number(Number::Integer(_)) if *op == skolecas_expr::BinaryOp::Pow => {
                    (**rhs).clone()
                }
                other => go(other)?,
            };
            Expr::binary(*op, go(lhs)?, right)
        }
        Expr::Call { name, args } => Expr::call(name.clone(), all(args)?),
        Expr::List(v) => Expr::List(all(v)?),
        Expr::Tuple(v) => Expr::Tuple(all(v)?),
        Expr::Equation { lhs, rhs } => {
            let left = if matches!(**lhs, Expr::Symbol(_)) { (**lhs).clone() } else { go(lhs)? };
            Expr::equation(left, go(rhs)?)
        }
        Expr::Relation { op, lhs, rhs } => Expr::relation(*op, go(lhs)?, go(rhs)?),
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: Box::new(go(value)?) }
        }
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| all(r)).collect::<Result<_>>()?),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: Box::new(go(start)?),
            end: Box::new(go(end)?),
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
        other => other.clone(),
    })
}
