//! Funksjonsdrøfting: nullpunkter, ekstremalpunkter, vendepunkter og tangenter.

use num_traits::Signed;
use skolecas_expr::Expr;
use skolecas_expr::msg;

use crate::calculus;
use crate::constraint::{self, Constraint};
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Node};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};
use crate::solve::{self, Domain, Root};

pub(crate) mod periodic;

/// Nullpunktene til `f` som løsninger, i stigende rekkefølge. Et numerisk søk i et intervall ser
/// bort fra omegnen til punktene i `kinks`.
fn zeros_of(f: &Node, var: &str, range: Option<(f64, f64)>, kinks: &[f64]) -> Result<Vec<Root>> {
    let list = match range {
        Some((a, b)) => {
            let fun = Fun::new(f, var)?;
            let mut conditions = Vec::new();
            constraint::as_written(&convert::to_expr(f)?, var, &mut conditions);
            let at = |x| if beside(kinks, x) { f64::NAN } else { fun.at(x) };
            let mut found = numeric::all_roots_in(&at, a, b)?;
            solve::add_factor_roots(&mut found, f, &at, &conditions, var, (a, b))?;
            solve::add_edge_roots(&mut found, &at, &conditions, var, (a, b));
            found.retain(|x| !beside(kinks, *x));
            found.into_iter().filter_map(Root::approximate).collect()
        }
        None => {
            let roots = solve::equation(&convert::to_expr(f)?, var, Domain::Real)?;
            if roots.all {
                return invalid(msg!("cas.zeroEverywhere"));
            }
            roots.list
        }
    };
    if list.iter().any(|r| r.param.is_some()) {
        return unsupported(msg!("cas.infinitelyManyPoints"));
    }
    Ok(list)
}

/// Fortegnet til `g` like ved `at` på en side (`-1.0` eller `1.0`): `Some(true)` for positiv.
/// `None` når `g` er null, ikke-endelig eller bytter fortegn på stykket. `others` er de øvrige
/// nullpunktene, som avgjør hvor tett ved det prøves.
fn side_sign(g: &Fun, at: f64, side: f64, others: &[f64]) -> Option<bool> {
    let gap =
        others.iter().map(|o| (o - at).abs()).filter(|d| *d > 1e-6).fold(f64::INFINITY, f64::min);
    let h = (gap / 3.0).min(1e-3 * at.abs().max(1.0));
    // Flere avstander: der `g` er null på et helt intervall, gir avrunding tilfeldige fortegn.
    let values = [1.0, 0.77, 0.53, 0.31].map(|k| g.at(at + side * k * h));
    let positive = values[0] > 0.0;
    values.iter().all(|v| v.is_finite() && *v != 0.0 && (*v > 0.0) == positive).then_some(positive)
}

/// Fortegnet til `g` på hver side av `at`.
fn sides(g: &Node, var: &str, at: f64, others: &[f64]) -> Result<(Option<bool>, Option<bool>)> {
    let fun = Fun::new(g, var)?;
    Ok((side_sign(&fun, at, -1.0, others), side_sign(&fun, at, 1.0, others)))
}

/// Skifter `g` fortegn i punktet `at`? `others` er de øvrige nullpunktene.
fn changes_sign(g: &Node, var: &str, at: f64, others: &[f64]) -> Result<bool> {
    Ok(matches!(sides(g, var, at, others)?, (Some(a), Some(b)) if a != b))
}

fn point(f: &Node, var: &str, root: &Root) -> Result<Option<Expr>> {
    point_with(root, &f.subs(var, &root.value))
}

/// Punktet `(x, y)` for roten `root`; `y` er verdien der.
fn point_with(root: &Root, y: &Node) -> Result<Option<Expr>> {
    if *y == Node::Undefined {
        return Ok(None);
    }
    let y = simplify(y)?;
    if !y.has_symbols() && numeric::value(&y).is_none() {
        return Ok(None);
    }
    let x = root.to_expr()?;
    let y = convert::to_expr(&y)?;
    // Et punkt funnet numerisk er tilnærmet; bare svaret merkes, ikke arbeidet underveis.
    let y = if root.exact {
        y
    } else {
        crate::budget::mark_approximated();
        numeric::approximate(&y, 12)?
    };
    Ok(Some(Expr::Tuple(vec![x, y])))
}

/// Et knekkpunkt: roten til `argument` (`u` i `abs(u)` eller `u^(1/3)`).
struct Kink {
    root: Root,
    argument: Node,
}

/// Punkter der `f` er sammenhengende, men den deriverte `d` ikke finnes (knekk, spiss, loddrett
/// tangent). Der kan `d` skifte fortegn uten å ha et nullpunkt.
fn kinks(f: &Node, d: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Kink>> {
    let mut conditions = Vec::new();
    constraint::as_written(&convert::to_expr(d)?, var, &mut conditions);
    let mut suspects: Vec<Node> = conditions.iter().map(|c| c.argument().clone()).collect();
    absolute_arguments(f, &mut suspects);
    let fun = Fun::new(f, var)?;
    let mut out: Vec<Kink> = Vec::new();
    for g in suspects.into_iter().filter(|g| g.depends_on(var)) {
        let g = vanishing_argument(g);
        // Eksakte nullpunkter hvis de finnes; ellers numerisk i intervallet.
        let zeros = match zeros_of(&g, var, None, &[]) {
            Ok(list) => list,
            Err(e) => match range {
                Some(_) => zeros_of(&g, var, range, &[])?,
                None => return Err(e),
            },
        };
        for r in zeros {
            let Some(at) = numeric::value(&r.value) else { continue };
            if range.is_some_and(|(a, b)| at < a || at > b) {
                continue;
            }
            let y = value_at_kink(f, var, &g, &r).and_then(|y| numeric::value(&y));
            if continuous(&fun, at, y.unwrap_or_else(|| fun.at(at))) {
                out.push(Kink { root: r, argument: g.clone() });
            }
        }
    }
    Ok(out)
}

/// `abs(u)` og `u^(2/3)` er null akkurat der `u` er det.
fn vanishing_argument(g: Node) -> Node {
    match g {
        Node::Func(n, mut a) if n == "abs" && a.len() == 1 => vanishing_argument(a.remove(0)),
        Node::Pow(b, e) if e.as_num().is_some_and(Signed::is_positive) => vanishing_argument(*b),
        other => other,
    }
}

/// Verdien av `f` i knekkpunktet. Er roten bare tilnærmet, settes argumentet lik null i stedet:
/// flyttallsresten ville ellers blitt blåst opp (`abs(cos x)^(1/6)` er `0.002` i det nærmeste
/// flyttallet til `π/2`). `None` når `argument` ikke står i `f`, eller verdien ikke finnes.
fn value_at_kink(f: &Node, var: &str, argument: &Node, root: &Root) -> Option<Node> {
    let f = if root.exact {
        f.clone()
    } else {
        let replaced = f.replace(argument, &node::n(0));
        if replaced == *f {
            return None;
        }
        replaced
    };
    let y = simplify(&f.subs(var, &root.value)).ok()?;
    (y != Node::Undefined).then_some(y)
}

/// Går `f` mot verdien `y` i `at` fra begge sider? Ved en bratt spiss (`|x|^(1/20)`) er
/// avstanden ennå stor tett ved, men den krymper; ved et sprang står den stille.
fn continuous(f: &Fun, at: f64, y: f64) -> bool {
    let size = at.abs().max(1.0);
    y.is_finite()
        && [-1.0, 1.0].iter().all(|side| {
            let gap = |h: f64| (f.at(at + side * h * size) - y).abs();
            let near = gap(1e-9);
            // `|h|^p` krymper med `10^(-4p)` over disse avstandene; et sprang krymper ikke.
            near < 1e-2 || gap(1e-13) < 0.95 * near
        })
}

/// Så tett ved et knekkpunkt (relativt) er den deriverte avrundingsstøy.
const KINK_MARGIN: f64 = 1e-6;

/// Ligger `x` så tett ved et av punktene i `kinks`?
fn beside(kinks: &[f64], x: f64) -> bool {
    kinks.iter().any(|k| (x - k).abs() <= KINK_MARGIN * k.abs().max(1.0))
}

fn absolute_arguments(f: &Node, out: &mut Vec<Node>) {
    if let Node::Func(n, a) = f
        && n == "abs"
        && a.len() == 1
    {
        out.push(a[0].clone());
    }
    for c in f.children() {
        absolute_arguments(c, out);
    }
}

/// Avrunding gir en sverm av falske nullpunkter rundt en knekk; det eksakte punktet gjelder. Et
/// tilnærmet nullpunkt tett ved beholdes bare når `d` skifter fortegn tydelig rundt det, utenfor
/// omegnen søket ser bort fra.
fn drop_noise(roots: &mut Vec<Root>, corners: &[Kink], d: &Node, var: &str) -> Result<()> {
    let exact: Vec<f64> = corners
        .iter()
        .filter(|k| k.root.exact)
        .filter_map(|k| numeric::value(&k.root.value))
        .collect();
    let mut kept = Vec::with_capacity(roots.len());
    for r in roots.drain(..) {
        let near = |a: f64| exact.iter().find(|b| (a - **b).abs() <= 1e-4 * b.abs().max(1.0));
        let noise = match numeric::value(&r.value) {
            Some(a) if !r.exact => match near(a) {
                Some(b) => {
                    (a - b).abs() <= 2.0 * KINK_MARGIN * b.abs().max(1.0)
                        || !changes_sign(d, var, a, &[*b])?
                }
                None => false,
            },
            _ => false,
        };
        if !noise {
            kept.push(r);
        }
    }
    *roots = kept;
    Ok(())
}

/// Typen av et punkt der grafen flater ut eller snur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointKind {
    /// Toppunkt: `f'` skifter fra pluss til minus, eller et endepunkt der `f` er størst.
    Maximum,
    /// Bunnpunkt: `f'` skifter fra minus til pluss, eller et endepunkt der `f` er minst.
    Minimum,
    /// Terrassepunkt: `f'(x) = 0` uten fortegnsskifte.
    Terrace,
}

/// Et punkt der den deriverte `d` er null eller ikke finnes.
struct Critical {
    root: Root,
    at: f64,
    /// Fortegnet til `d` på hver side av punktet.
    left: Option<bool>,
    right: Option<bool>,
    /// Er `d` null her? Ellers er det en knekk eller spiss.
    flat: bool,
    /// Argumentene i knekkpunktene roten er tilnærmet lik.
    corners: Vec<Node>,
}

impl Critical {
    fn changes(&self) -> bool {
        matches!((self.left, self.right), (Some(a), Some(b)) if a != b)
    }

    /// Punktet på grafen. I et tilnærmet knekkpunkt er verdien kjent selv om flyttallsroten ikke
    /// gir den.
    fn point(&self, f: &Node, var: &str) -> Result<Option<Expr>> {
        match self.corners.iter().find_map(|c| value_at_kink(f, var, c, &self.root)) {
            Some(y) => point_with(&self.root, &y),
            None => point(f, var, &self.root),
        }
    }
}

struct Scan {
    f: Node,
    d: Node,
    found: Vec<Critical>,
    /// Alle nullpunktene til `d` og endepunktene, så fortegnet kan avgjøres tett ved hvert.
    values: Vec<f64>,
}

/// De eksakte nullpunktene til `d` i `[a, b]`: løsningene på hele tallinja, og de heltallene en
/// familie (`π/2 + k·π`) gir innenfor intervallet. `None` når likningen ikke lar seg løse eller
/// en familie har for mange medlemmer. Det andre svaret er om noen kommer fra en familie.
fn exact_zeros(
    d: &Node,
    var: &str,
    (a, b): (f64, f64),
    sharp: &[f64],
) -> Option<(Vec<Root>, bool)> {
    if let Ok(list) = zeros_of(d, var, None, sharp) {
        return Some((list, false));
    }
    let roots = solve::equation(&convert::to_expr(d).ok()?, var, Domain::Real).ok()?;
    if roots.all {
        return None;
    }
    let mut out = Vec::new();
    for root in roots.list {
        let Some(param) = root.param.clone() else {
            out.push(root);
            continue;
        };
        let (origin, step) = periodic::linear_in(&root.value, &param)?;
        let (p, q) = ((a - origin) / step, (b - origin) / step);
        let (from, to) = (p.min(q) - 1e-6, p.max(q) + 1e-6);
        if (to - from).is_nan() || to - from >= 2000.0 {
            return None;
        }
        out.extend((from.ceil() as i64..=to.floor() as i64).map(|k| root.member(k)));
    }
    Some((out, true))
}

/// De eksakte nullpunktene i `range` når de svarer til de numeriske `roots` ett for ett; ellers
/// beholdes de numeriske. Det numeriske søket i intervallet er fasiten for hvor mange det er. Et
/// eksakt punkt i en ende av intervallet kan det numeriske søket ha gått glipp av (`sin(2π)` er
/// ikke null i flyttall).
fn exact_in_range(
    roots: &mut Vec<Root>,
    d: &Node,
    var: &str,
    (a, b): (f64, f64),
    sharp: &[f64],
    periodic_only: bool,
) -> Result<()> {
    if roots.is_empty() || roots.iter().all(|r| r.exact) {
        return Ok(());
    }
    // Uendelig mange og ukjente løsninger er ikke en feil her: da gjelder det numeriske svaret.
    let Some((all, periodic)) = exact_zeros(d, var, (a, b), sharp) else { return Ok(()) };
    if periodic_only && !periodic {
        return Ok(());
    }
    let edge = |v: f64| {
        (v - a).abs() <= 1e-9 * a.abs().max(1.0) || (v - b).abs() <= 1e-9 * b.abs().max(1.0)
    };
    let mut exact: Vec<(f64, Root)> = all
        .into_iter()
        .filter(|r| r.exact)
        .filter_map(|r| Some((numeric::value(&r.value)?, r)))
        .filter(|(v, _)| (a..=b).contains(v) || edge(*v))
        .collect();
    exact.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut found: Vec<f64> = roots.iter().filter_map(|r| numeric::value(&r.value)).collect();
    found.sort_by(f64::total_cmp);
    let close = |v: f64, w: f64| (v - w).abs() <= 1e-6 * w.abs().max(1.0);
    let mut numeric_left = found.iter().peekable();
    let mut matched = 0;
    for (v, _) in &exact {
        match numeric_left.peek() {
            Some(w) if close(*v, **w) => {
                numeric_left.next();
                matched += 1;
            }
            _ if edge(*v) => {}
            _ => return Ok(()),
        }
    }
    if matched == found.len() && numeric_left.next().is_none() {
        *roots = exact.into_iter().map(|(_, r)| r).collect();
    }
    Ok(())
}

/// Punktene der den deriverte av orden `order` er null eller ikke finnes, med fortegnet på hver
/// side. Med `inside` holdes endepunktene av `range` utenfor. `None` når den deriverte er null.
fn scan(
    f: &Node,
    var: &str,
    order: u32,
    range: Option<(f64, f64)>,
    domain: &[Constraint],
    inside: bool,
) -> Result<Option<Scan>> {
    let f = simplify(f)?;
    let d = calculus::derivative(&f, var, order)?;
    if d.is_zero() {
        return Ok(None);
    }
    let corners = kinks(&f, &d, var, range)?;
    // Tett ved et knekkpunkt er `d` skrevet ut ren støy (`e^(2x) − 2e^x` ved `ln 2`), og der er
    // det uansett ingen andre punkter å finne.
    let sharp: Vec<f64> = corners.iter().filter_map(|k| numeric::value(&k.root.value)).collect();
    let mut roots = zeros_of(&d, var, range, &sharp)?;
    // Bare topp-, bunn- og terrassepunktene får eksakte svar i intervall; vendepunktene er uendret.
    if let (1, Some(range)) = (order, range) {
        exact_in_range(&mut roots, &d, var, range, &sharp, false)?;
    }
    drop_noise(&mut roots, &corners, &d, var)?;
    roots.extend(corners.iter().map(|k| k.root.clone()));
    let value = |r: &Root| numeric::value(&r.value).unwrap_or(f64::INFINITY);
    roots.sort_by(|a, b| value(a).total_cmp(&value(b)));
    roots.dedup_by(|a, b| (value(a) - value(b)).abs() <= 1e-6 * value(b).abs().max(1.0));
    let mut values: Vec<f64> = roots.iter().filter_map(|r| numeric::value(&r.value)).collect();
    let ends = range.filter(|_| inside).map(|(a, b)| [a, b]);
    values.extend(ends.into_iter().flatten());
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    let mut found = Vec::new();
    for r in &roots {
        let Some(at) = numeric::value(&r.value) else { continue };
        if ends.is_some_and(|e| e.iter().any(|x| near(at, *x))) {
            continue;
        }
        // Punktet må ligge inne i definisjonsmengden slik uttrykket ble skrevet.
        if !interior(domain, var, r, at)? {
            continue;
        }
        let (left, right) = sides(&d, var, at, &values)?;
        let here = |k: &&Kink| numeric::value(&k.root.value).is_some_and(|v| near(at, v));
        found.push(Critical {
            root: r.clone(),
            at,
            left,
            right,
            flat: !corners.iter().any(|k| here(&k)),
            corners: corners
                .iter()
                .filter(|k| !r.exact && k.root.value == r.value)
                .map(|k| k.argument.clone())
                .collect(),
        });
    }
    Ok(Some(Scan { f, d, found, values }))
}

/// Punkter der den deriverte av orden `order - 1` har ekstremalverdi, altså der den deriverte av
/// orden `order` skifter fortegn.
fn turning(
    f: &Node,
    var: &str,
    order: u32,
    range: Option<(f64, f64)>,
    domain: &[Constraint],
) -> Result<Vec<Expr>> {
    let Some(scan) = scan(f, var, order, range, domain, false)? else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for c in scan.found.iter().filter(|c| c.changes()) {
        out.extend(c.point(&scan.f, var)?);
    }
    Ok(out)
}

/// Et punkt med typen sin.
pub(crate) struct Classified {
    pub kind: PointKind,
    pub at: f64,
    pub point: Expr,
}

/// Topp-, bunn- og terrassepunktene til `f`, i stigende rekkefølge etter `x`. Typen følger av
/// fortegnet til `f'` på hver side av punktet, ikke av `f''`, som er null i `x⁴` og `x³`.
///
/// Med `ends` er det endepunkter av definisjonsmengden (nedre og øvre; en ende som mangler, er
/// uendelig). De teller med som topp- eller bunnpunkt etter hvilken vei `f` går inn i mengden, og
/// et punkt som ligger i et endepunkt, rapporteres bare der. Et endepunkt der `f` ikke er definert
/// (mengden er åpen der), er aldri et punkt.
pub(crate) fn stationary(
    f: &Node,
    var: &str,
    range: Option<(f64, f64)>,
    ends: [Option<Root>; 2],
    domain: &[Constraint],
    wanted: &[PointKind],
) -> Result<Vec<Classified>> {
    let Some(scan) = scan(f, var, 1, range, domain, true)? else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for c in &scan.found {
        let kind = match (c.left, c.right) {
            (Some(true), Some(false)) => PointKind::Maximum,
            (Some(false), Some(true)) => PointKind::Minimum,
            (Some(a), Some(b)) if a == b && c.flat => PointKind::Terrace,
            _ => continue,
        };
        if let Some(point) = c.point(&scan.f, var)? {
            out.push(Classified { kind, at: c.at, point });
        }
    }
    let slope = Fun::new(&scan.d, var)?;
    let [lower, upper] = ends;
    for (root, inward) in
        [(lower, 1.0), (upper, -1.0)].into_iter().filter_map(|(root, inward)| Some((root?, inward)))
    {
        let Some(at) = numeric::value(&root.value) else { continue };
        if !domain.iter().all(|c| c.holds(var, &root)) || !just_inside(domain, var, at, inward)? {
            continue;
        }
        let y = scan.f.subs(var, &root.value);
        let (Some(rising), Some(point)) =
            (side_sign(&slope, at, inward, &scan.values), point_with(&root, &y)?)
        else {
            continue;
        };
        // Stiger `f` inn i intervallet, er endepunktet lavest ved venstre ende og høyest ved høyre.
        let kind = if rising == (inward > 0.0) { PointKind::Minimum } else { PointKind::Maximum };
        out.push(Classified { kind, at, point });
    }
    out.retain(|c| wanted.contains(&c.kind));
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(out)
}

/// Er funksjonen definert like innenfor endepunktet `at`, i retning `inward`?
fn just_inside(domain: &[Constraint], var: &str, at: f64, inward: f64) -> Result<bool> {
    let x = at + inward * 1e-6 * at.abs().max(1.0);
    for c in domain {
        if !c.admits(Fun::new(c.argument(), var)?.at(x)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Er funksjonen definert i `at` og på begge sider av punktet?
fn interior(domain: &[Constraint], var: &str, root: &Root, at: f64) -> Result<bool> {
    if !domain.iter().all(|c| c.holds(var, root)) {
        return Ok(false);
    }
    let h = 1e-6 * at.abs().max(1.0);
    for c in domain {
        let fun = Fun::new(c.argument(), var)?;
        let ok = [at - h, at + h].into_iter().all(|x| c.admits(fun.at(x)));
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn roots(
    f: &Node,
    var: &str,
    range: Option<(f64, f64)>,
    domain: &[Constraint],
) -> Result<Vec<Root>> {
    let mut list = zeros_of(f, var, range, &[])?;
    if let Some(range) = range {
        exact_in_range(&mut list, f, var, range, &[], true)?;
    }
    // Forenklingen kan ha fjernet betingelser (`0·ln x`), så de hentes fra inndata.
    list.retain(|r| domain.iter().all(|c| c.holds(var, r)));
    Ok(list)
}

pub(crate) fn inflections(
    f: &Node,
    var: &str,
    range: Option<(f64, f64)>,
    domain: &[Constraint],
) -> Result<Vec<Expr>> {
    turning(f, var, 2, range, domain)
}

/// Tangenten til grafen i `x = a`, som likningen `y = …`.
pub(crate) fn tangent(f: &Node, var: &str, a: &Node) -> Result<Expr> {
    let f = simplify(f)?;
    let value = f.subs(var, a);
    let slope = calculus::derivative(&f, var, 1)?.subs(var, a);
    if value == Node::Undefined || slope == Node::Undefined {
        return Err(CasError::Undefined);
    }
    let unreal = |g: &Node| !g.has_symbols() && numeric::value(g).is_none();
    if unreal(&value) || unreal(&slope) {
        return Err(CasError::Undefined);
    }
    let line = node::add(vec![
        node::mul(vec![slope.clone(), node::sym(var)]),
        value,
        node::neg(node::mul(vec![slope, a.clone()])),
    ]);
    let line = simplify(&simplify::expand(&line)?)?;
    Ok(Expr::equation(Expr::symbol("y"), convert::to_expr(&line)?))
}
