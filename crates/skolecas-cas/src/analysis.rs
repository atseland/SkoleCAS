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

/// Skifter `g` fortegn i punktet `at`? `others` er de øvrige nullpunktene.
fn changes_sign(g: &Node, var: &str, at: f64, others: &[f64]) -> Result<bool> {
    let fun = Fun::new(g, var)?;
    let gap =
        others.iter().map(|o| (o - at).abs()).filter(|d| *d > 1e-6).fold(f64::INFINITY, f64::min);
    let h = (gap / 3.0).min(1e-3 * at.abs().max(1.0));
    // Flere avstander: der `g` er null på et helt intervall, gir avrunding tilfeldige fortegn.
    let sign = |side: f64| -> Option<bool> {
        let values = [1.0, 0.77, 0.53, 0.31].map(|k| fun.at(at + side * k * h));
        let positive = values[0] > 0.0;
        values
            .iter()
            .all(|v| v.is_finite() && *v != 0.0 && (*v > 0.0) == positive)
            .then_some(positive)
    };
    Ok(matches!((sign(-1.0), sign(1.0)), (Some(a), Some(b)) if a != b))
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
    let y = if root.exact { y } else { numeric::approximate(&y, 12)? };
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

/// Punkter der den deriverte av orden `order - 1` har ekstremalverdi, altså der den deriverte av
/// orden `order` skifter fortegn.
fn turning(
    f: &Node,
    var: &str,
    order: u32,
    range: Option<(f64, f64)>,
    domain: &[Constraint],
) -> Result<Vec<Expr>> {
    let f = simplify(f)?;
    let d = calculus::derivative(&f, var, order)?;
    if d.is_zero() {
        return Ok(Vec::new());
    }
    let corners = kinks(&f, &d, var, range)?;
    // Tett ved et knekkpunkt er `d` skrevet ut ren støy (`e^(2x) − 2e^x` ved `ln 2`), og der er
    // det uansett ingen andre punkter å finne.
    let sharp: Vec<f64> = corners.iter().filter_map(|k| numeric::value(&k.root.value)).collect();
    let mut roots = zeros_of(&d, var, range, &sharp)?;
    drop_noise(&mut roots, &corners, &d, var)?;
    roots.extend(corners.iter().map(|k| k.root.clone()));
    let value = |r: &Root| numeric::value(&r.value).unwrap_or(f64::INFINITY);
    roots.sort_by(|a, b| value(a).total_cmp(&value(b)));
    roots.dedup_by(|a, b| (value(a) - value(b)).abs() <= 1e-6 * value(b).abs().max(1.0));
    let values: Vec<f64> = roots.iter().filter_map(|r| numeric::value(&r.value)).collect();
    let mut out = Vec::new();
    for r in &roots {
        let Some(at) = numeric::value(&r.value) else { continue };
        // Punktet må ligge inne i definisjonsmengden slik uttrykket ble skrevet.
        if interior(domain, var, r, at)? && changes_sign(&d, var, at, &values)? {
            // I et tilnærmet knekkpunkt er verdien kjent selv om flyttallsroten ikke gir den.
            let kink = corners.iter().filter(|k| !r.exact && k.root.value == r.value);
            match kink.filter_map(|k| value_at_kink(&f, var, &k.argument, r)).next() {
                Some(y) => out.extend(point_with(r, &y)?),
                None => out.extend(point(&f, var, r)?),
            }
        }
    }
    Ok(out)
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
    // Forenklingen kan ha fjernet betingelser (`0·ln x`), så de hentes fra inndata.
    list.retain(|r| domain.iter().all(|c| c.holds(var, r)));
    Ok(list)
}

/// Ekstremalpunktene til `f` selv, som det står i det lukkede intervallet `range`: punktet må
/// ligge inne i definisjonsmengden med fortegnsskifte i `f'` på begge sider, men kan ligge i et
/// endepunkt av intervallet, på samme måte som et nullpunkt der. Intervallet velger altså ut
/// punkter og lager ingen nye: at `f` er størst eller minst i et endepunkt, teller ikke.
pub(crate) fn extrema(
    f: &Node,
    var: &str,
    range: Option<(f64, f64)>,
    domain: &[Constraint],
) -> Result<Vec<Expr>> {
    turning(f, var, 1, range, domain)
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
