//! Funksjonsdrøfting: nullpunkter, ekstremalpunkter, vendepunkter og tangenter.

use num_traits::Signed;
use skolecas_expr::Expr;

use crate::calculus;
use crate::constraint::{self, Constraint};
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Node};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};
use crate::solve::{self, Domain, Root};

/// Nullpunktene til `f` som løsninger, i stigende rekkefølge.
fn zeros_of(f: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Root>> {
    let list = match range {
        Some((a, b)) => {
            let fun = Fun::new(f, var)?;
            let mut conditions = Vec::new();
            constraint::as_written(&convert::to_expr(f)?, var, &mut conditions);
            let mut found = numeric::all_roots_in(&|x| fun.at(x), a, b)?;
            let at = |x| fun.at(x);
            solve::add_factor_roots(&mut found, f, &at, &conditions, var, (a, b))?;
            solve::add_edge_roots(&mut found, &|x| fun.at(x), &conditions, var, (a, b));
            found.into_iter().filter_map(Root::approximate).collect()
        }
        None => {
            let roots = solve::equation(&convert::to_expr(f)?, var, Domain::Real)?;
            if roots.all {
                return invalid("Uttrykket er null for alle verdier.");
            }
            roots.list
        }
    };
    if list.iter().any(|r| r.param.is_some()) {
        return unsupported("Det finnes uendelig mange punkter. Oppgi et intervall.");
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
    let y = f.subs(var, &root.value);
    if y == Node::Undefined {
        return Ok(None);
    }
    let y = simplify(&y)?;
    if !y.has_symbols() && numeric::value(&y).is_none() {
        return Ok(None);
    }
    let x = root.to_expr()?;
    let y = convert::to_expr(&y)?;
    let y = if root.exact { y } else { numeric::approximate(&y, 12)? };
    Ok(Some(Expr::Tuple(vec![x, y])))
}

/// Punkter der `f` er sammenhengende, men den deriverte `d` ikke finnes (knekk, loddrett
/// tangent). Der kan `d` skifte fortegn uten å ha et nullpunkt.
fn kinks(f: &Node, d: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Root>> {
    let mut conditions = Vec::new();
    constraint::as_written(&convert::to_expr(d)?, var, &mut conditions);
    let mut suspects: Vec<Node> = conditions.iter().map(|c| c.argument().clone()).collect();
    absolute_arguments(f, &mut suspects);
    let fun = Fun::new(f, var)?;
    let mut out: Vec<Root> = Vec::new();
    for g in suspects.into_iter().filter(|g| g.depends_on(var)) {
        // abs(u) og u^(2/3) er null akkurat der u er det.
        let g = match &g {
            Node::Func(n, a) if n == "abs" && a.len() == 1 => a[0].clone(),
            Node::Pow(b, e) if e.as_num().is_some_and(Signed::is_positive) => (**b).clone(),
            _ => g,
        };
        // Eksakte nullpunkter hvis de finnes; ellers numerisk i intervallet.
        let zeros = match zeros_of(&g, var, None) {
            Ok(list) => list,
            Err(e) => match range {
                Some(_) => zeros_of(&g, var, range)?,
                None => return Err(e),
            },
        };
        for r in zeros {
            let Some(at) = numeric::value(&r.value) else { continue };
            if range.is_some_and(|(a, b)| at < a || at > b) {
                continue;
            }
            if continuous(&fun, at) {
                out.push(r);
            }
        }
    }
    Ok(out)
}

/// Går `f` mot `f(at)` fra begge sider? Ved en bratt spiss (`|x|^(1/6)`) er avstanden ennå stor
/// tett ved, men den krymper; ved et sprang står den stille.
fn continuous(f: &Fun, at: f64) -> bool {
    let size = at.abs().max(1.0);
    let y = f.at(at);
    y.is_finite()
        && [-1.0, 1.0].iter().all(|side| {
            let gap = |h: f64| (f.at(at + side * h * size) - y).abs();
            let near = gap(1e-9);
            near < 1e-2 || gap(1e-13) < 0.5 * near
        })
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
    let mut roots = zeros_of(&d, var, range)?;
    let corners = kinks(&f, &d, var, range)?;
    // Avrunding gir en sverm av falske nullpunkter rundt en knekk; det eksakte punktet gjelder.
    roots.retain(|r| {
        r.exact
            || !corners.iter().any(|k| match (numeric::value(&r.value), numeric::value(&k.value)) {
                (Some(a), Some(b)) => k.exact && (a - b).abs() <= 1e-4 * b.abs().max(1.0),
                _ => false,
            })
    });
    roots.extend(corners);
    let value = |r: &Root| numeric::value(&r.value).unwrap_or(f64::INFINITY);
    roots.sort_by(|a, b| value(a).total_cmp(&value(b)));
    roots.dedup_by(|a, b| (value(a) - value(b)).abs() <= 1e-6 * value(b).abs().max(1.0));
    let values: Vec<f64> = roots.iter().filter_map(|r| numeric::value(&r.value)).collect();
    let mut out = Vec::new();
    for r in &roots {
        let Some(at) = numeric::value(&r.value) else { continue };
        // Punktet må ligge inne i definisjonsmengden slik uttrykket ble skrevet.
        if interior(domain, var, r, at)? && changes_sign(&d, var, at, &values)? {
            out.extend(point(&f, var, r)?);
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
    let mut list = zeros_of(f, var, range)?;
    // Forenklingen kan ha fjernet betingelser (`0·ln x`), så de hentes fra inndata.
    list.retain(|r| domain.iter().all(|c| c.holds(var, r)));
    Ok(list)
}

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
