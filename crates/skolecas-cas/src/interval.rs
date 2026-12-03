//! Likninger og ulikheter på et oppgitt intervall: `Løs(sin(x) = 1/2, x, 0, 2π)`.
//!
//! Alle nullpunktene hentes fra den symbolske løseren, som må gi dem eksakt (periodiske familier
//! telles opp over intervallet). Ulikheter får fortegnsskjema over nullpunktene og punktene der
//! uttrykket slutter å være definert. Kan et endepunkt eller et fortegn ikke avgjøres sikkert,
//! gis det en feilmelding.

use std::cmp::Ordering;

use skolecas_expr::{BinaryOp, BindVar, EmptyEnv, Expr, RelOp, eval_f64};

use crate::calculus;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Cn, Node};
use crate::numeric;
use crate::simplify::{self, simplify};
use crate::solve::{self, Constraint, Domain, Root, Solution};

/// Flest løsninger (eller delepunkter) i et intervall.
const MAX_POINTS: i64 = 1_000;

struct Range {
    low: Node,
    high: Node,
    low_closed: bool,
    high_closed: bool,
}

fn bound(e: &Expr, var: &str) -> Result<Node> {
    let n = simplify(&convert::from_expr(e)?)?;
    if n.depends_on(var)
        || n.has_symbols()
        || n == Node::Undefined
        || n.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf)))
        || numeric::value(&n).is_none()
    {
        return invalid("Grensene i intervallet må være endelige tall.");
    }
    Ok(n)
}

/// `v` sammenliknet med grensen `b`. Likhet godtas bare når den er bevist.
fn compare(v: &Node, b: &Node) -> Result<Ordering> {
    let d = simplify(&node::sub(v.clone(), b.clone()))?;
    if simplify::is_zero(&d) {
        return Ok(Ordering::Equal);
    }
    let size = numeric::value(b).map_or(1.0, |x| 1.0 + x.abs());
    match numeric::value(&d) {
        Some(x) if x.abs() > 1e-9 * size => {
            Ok(if x > 0.0 { Ordering::Greater } else { Ordering::Less })
        }
        _ => unsupported("Kan ikke avgjøre om en løsning ligger på kanten av intervallet."),
    }
}

impl Range {
    fn new(low: &Expr, high: &Expr, closed: (bool, bool), var: &str) -> Result<Range> {
        let (low, high) = (bound(low, var)?, bound(high, var)?);
        if compare(&low, &high)? != Ordering::Less {
            return invalid("Ugyldig intervall.");
        }
        Ok(Range { low, high, low_closed: closed.0, high_closed: closed.1 })
    }

    /// Ligger `v` i det lukkede intervallet? Og eventuelt på en av kantene.
    fn closure(&self, v: &Node) -> Result<Option<(bool, bool)>> {
        let (a, b) = (compare(v, &self.low)?, compare(v, &self.high)?);
        Ok((a != Ordering::Less && b != Ordering::Greater)
            .then_some((a == Ordering::Equal, b == Ordering::Equal)))
    }

    fn holds(&self, v: &Node) -> Result<bool> {
        Ok(self
            .closure(v)?
            .is_some_and(|(low, high)| (!low || self.low_closed) && (!high || self.high_closed)))
    }
}

#[derive(Clone)]
struct Found {
    node: Node,
    value: f64,
    exact: bool,
}

fn found(node: Node, exact: bool) -> Result<Found> {
    let value = numeric::value(&node).ok_or(CasError::CannotSolve)?;
    Ok(Found { node, value, exact })
}

/// Medlemmene av en rot (eller en periodisk familie) i det lukkede intervallet.
fn members(root: &Root, range: &Range) -> Result<Vec<Found>> {
    let Some(parameter) = &root.param else {
        if root.value == Node::Undefined || solve::is_unreal(&root.value) {
            return Ok(Vec::new());
        }
        return Ok(match range.closure(&root.value)? {
            Some(_) => vec![found(root.value.clone(), root.exact)?],
            None => Vec::new(),
        });
    };
    let offset = simplify(&root.value.subs(parameter, &node::n(0)))?;
    let period = simplify(&calculus::differentiate(&root.value, parameter)?)?;
    let line =
        node::add(vec![offset.clone(), node::mul(vec![period.clone(), node::sym(parameter)])]);
    if period.has_symbols() || !simplify::is_zero(&node::sub(root.value.clone(), line)) {
        return unsupported("Løsningsfamilien kan ikke telles opp over intervallet.");
    }
    let (Some(o), Some(p), Some(a), Some(b)) = (
        numeric::value(&offset),
        numeric::value(&period),
        numeric::value(&range.low),
        numeric::value(&range.high),
    ) else {
        return Err(CasError::CannotSolve);
    };
    if p == 0.0 || !p.is_finite() {
        return Err(CasError::CannotSolve);
    }
    let (x, y) = ((a - o) / p, (b - o) / p);
    let (first, last) = (x.min(y).floor() - 1.0, x.max(y).ceil() + 1.0);
    let span = last - first;
    if !span.is_finite() || span > MAX_POINTS as f64 || first.abs().max(last.abs()) > 1e12 {
        return unsupported("Intervallet inneholder for mange løsninger.");
    }
    let mut out = Vec::new();
    for k in first as i64..=last as i64 {
        if crate::budget::charge(100) {
            return Err(CasError::TooLarge);
        }
        let v = simplify(&root.value.subs(parameter, &node::n(k)))?;
        if range.closure(&v)?.is_some() {
            out.push(found(v, root.exact)?);
        }
    }
    Ok(out)
}

/// Samme tall? Tall som ligger tett uten å være bevist like, gir opp.
fn same(a: &Found, b: &Found) -> Result<bool> {
    if (a.value - b.value).abs() > 1e-9 * (1.0 + a.value.abs()) {
        return Ok(false);
    }
    if a.node == b.node || simplify::is_zero(&node::sub(a.node.clone(), b.node.clone())) {
        return Ok(true);
    }
    unsupported("To løsninger ligger så tett at de ikke kan skilles sikkert.")
}

fn solution(var: &str, f: &Found) -> Result<Solution> {
    let e = convert::to_expr(&f.node)?;
    let e = if f.exact { e } else { numeric::approximate(&e, 12)? };
    Ok(Solution::Values {
        values: vec![(var.to_owned(), e)],
        exact: f.exact,
        conditions: Vec::new(),
    })
}

fn zeros_in(equation: &Expr, var: &str, range: &Range) -> Result<Option<(Vec<Found>, bool)>> {
    let roots = solve::equation(equation, var, Domain::Real)?;
    if roots.all {
        return Ok(None);
    }
    let approximate = roots.list.iter().any(|r| !r.exact);
    let mut list = Vec::new();
    for r in &roots.list {
        list.extend(members(r, range)?);
        if list.len() as i64 > MAX_POINTS {
            return unsupported("Intervallet inneholder for mange løsninger.");
        }
    }
    Ok(Some((list, approximate)))
}

fn equation_on(expr: &Expr, var: &str, range: &Range) -> Result<Vec<Solution>> {
    let Some((mut list, approximate)) = zeros_in(expr, var, range)? else {
        return unsupported("Likningen gjelder for alle x der uttrykkene er definert.");
    };
    list.sort_by(|a, b| a.value.total_cmp(&b.value));
    let mut kept: Vec<Found> = Vec::new();
    for f in list {
        if !range.holds(&f.node)? {
            continue;
        }
        if let Some(last) = kept.last()
            && same(last, &f)?
        {
            continue;
        }
        kept.push(f);
    }
    if kept.is_empty() && approximate {
        let (a, b) = (numeric::value(&range.low), numeric::value(&range.high));
        return Err(solve::nothing_found(a.unwrap_or(f64::NAN), b.unwrap_or(f64::NAN)));
    }
    kept.iter().map(|f| solution(var, f)).collect()
}

struct Relation {
    op: RelOp,
    lhs: Expr,
    rhs: Expr,
    /// Sidene er like overalt der de er definert.
    identical: bool,
    domain: Vec<Constraint>,
}

enum Tree {
    Leaf(usize),
    Both(BinaryOp, Box<Tree>, Box<Tree>),
}

fn tree(e: &Expr, out: &mut Vec<Relation>) -> Result<Tree> {
    match e {
        Expr::Relation { op, lhs, rhs } => {
            out.push(Relation {
                op: *op,
                lhs: (**lhs).clone(),
                rhs: (**rhs).clone(),
                identical: false,
                domain: Vec::new(),
            });
            Ok(Tree::Leaf(out.len() - 1))
        }
        Expr::Binary { op: op @ (BinaryOp::And | BinaryOp::Or), lhs, rhs } => {
            Ok(Tree::Both(*op, Box::new(tree(lhs, out)?), Box::new(tree(rhs, out)?)))
        }
        Expr::List(items) if !items.is_empty() => {
            let mut parts = items.iter().map(|i| tree(i, out)).collect::<Result<Vec<_>>>()?;
            let mut acc = parts.remove(0);
            for p in parts {
                acc = Tree::Both(BinaryOp::And, Box::new(acc), Box::new(p));
            }
            Ok(acc)
        }
        _ => unsupported("Bare ulikheter kan kombineres på et intervall."),
    }
}

impl Tree {
    fn value(&self, leaves: &[bool]) -> bool {
        match self {
            Tree::Leaf(i) => leaves[*i],
            Tree::Both(BinaryOp::And, a, b) => a.value(leaves) && b.value(leaves),
            Tree::Both(_, a, b) => a.value(leaves) || b.value(leaves),
        }
    }
}

fn has_jumps(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, .. }
        if matches!(name.as_str(), "floor" | "ceil" | "round" | "sign" | "mod" | "If"))
        || e.children().into_iter().any(has_jumps)
}

fn compare_values(op: RelOp, difference: f64) -> bool {
    match op {
        RelOp::Lt => difference < 0.0,
        RelOp::Le => difference <= 0.0,
        RelOp::Gt => difference > 0.0,
        RelOp::Ge => difference >= 0.0,
        RelOp::Ne => difference != 0.0,
    }
}

/// Sidene i `x`: verdiene, eller `None` når uttrykket ikke er definert der.
fn sides(r: &Relation, var: &str, x: f64) -> Option<(f64, f64)> {
    let env = BindVar { name: var, value: x, parent: &EmptyEnv };
    match (eval_f64(&r.lhs, &env), eval_f64(&r.rhs, &env)) {
        (Ok(a), Ok(b)) if a.is_finite() && b.is_finite() => Some((a, b)),
        _ => None,
    }
}

/// Sannhetsverdien mellom to delepunkter, etterprøvd i flere punkter.
fn between(t: &Tree, relations: &[Relation], var: &str, a: f64, b: f64) -> Result<bool> {
    let mut verdict = None;
    let mut defined: Vec<Option<bool>> = vec![None; relations.len()];
    // Prøvene helt inntil delepunktene (de fire første) kan være for nære til å avgjøre. De
    // andre må avgjøre: ellers kunne sidene være like på en del av intervallet.
    let samples = [1e-4, 0.9999, 0.02, 0.98, 0.4871, 0.117, 0.23, 0.65, 0.77, 0.883];
    'samples: for (index, s) in samples.into_iter().enumerate() {
        let x = a + (b - a) * s;
        let mut leaves = Vec::with_capacity(relations.len());
        for (i, r) in relations.iter().enumerate() {
            let at = sides(r, var, x);
            if *defined[i].get_or_insert(at.is_some()) != at.is_some() {
                return unsupported("Kan ikke bestemme hvor uttrykkene er definert i intervallet.");
            }
            leaves.push(match at {
                None => false,
                Some(_) if r.identical => compare_values(r.op, 0.0),
                Some((p, q)) => {
                    // Så nær at avrunding kan avgjøre: dette punktet sier ingenting.
                    if (p - q).abs() <= 1e-12 * (1.0 + p.abs().max(q.abs())) {
                        if index < 4 {
                            continue 'samples;
                        }
                        return unsure();
                    }
                    compare_values(r.op, p - q)
                }
            });
        }
        let value = t.value(&leaves);
        if *verdict.get_or_insert(value) != value {
            return unsure();
        }
    }
    match verdict {
        Some(v) => Ok(v),
        None => unsure(),
    }
}

fn unsure<T>() -> Result<T> {
    unsupported("Kan ikke stille opp et sikkert fortegnsskjema for ulikheten.")
}

struct Point {
    at: Found,
    /// Relasjonene der sidene er like her.
    equal: Vec<usize>,
}

fn add_point(points: &mut Vec<Point>, f: Found, equal: Option<usize>) -> Result<()> {
    for p in points.iter_mut() {
        if same(&p.at, &f)? {
            p.equal.extend(equal);
            return Ok(());
        }
    }
    points.push(Point { at: f, equal: equal.into_iter().collect() });
    if points.len() as i64 > MAX_POINTS {
        return unsupported("Ulikheten har for mange løsningsintervaller.");
    }
    Ok(())
}

fn inequality_on(expr: &Expr, var: &str, range: &Range) -> Result<Vec<Solution>> {
    if has_jumps(expr) {
        return unsupported("Ulikheter med sprangfunksjoner støttes ikke på intervall.");
    }
    if solve::has_unreal_constant(expr) {
        return Err(CasError::Undefined);
    }
    let mut relations = Vec::new();
    let logic = tree(expr, &mut relations)?;
    let mut points: Vec<Point> = Vec::new();
    add_point(&mut points, found(range.low.clone(), true)?, None)?;
    add_point(&mut points, found(range.high.clone(), true)?, None)?;
    for (i, r) in relations.iter_mut().enumerate() {
        let equation = Expr::equation(r.lhs.clone(), r.rhs.clone());
        match zeros_in(&equation, var, range)? {
            None => r.identical = true,
            Some((list, approximate)) => {
                if approximate {
                    return unsupported(
                        "Ulikheten krever eksakte nullpunkter, og de ble ikke funnet.",
                    );
                }
                for f in list {
                    add_point(&mut points, f, Some(i))?;
                }
            }
        }
        solve::constraints(&equation, var, &mut r.domain);
        for c in &r.domain {
            let g = c.argument();
            if !g.depends_on(var) {
                continue;
            }
            let roots = solve::zeros(&solve::prepare(g, var), var, Domain::Real, 0)?;
            if roots.all {
                return unsupported("Definisjonsmengden til ulikheten kan ikke bestemmes.");
            }
            for root in &roots.list {
                if !root.exact {
                    return unsupported("Definisjonsmengden til ulikheten kan ikke bestemmes.");
                }
                for f in members(root, range)? {
                    add_point(&mut points, f, None)?;
                }
            }
        }
    }
    points.sort_by(|a, b| a.at.value.total_cmp(&b.at.value));
    let last = points.len() - 1;
    // Annethvert element er et punkt og et åpent intervall.
    let mut truth = Vec::with_capacity(2 * last + 1);
    for (j, p) in points.iter().enumerate() {
        let excluded = (j == 0 && !range.low_closed) || (j == last && !range.high_closed);
        let mut leaves = Vec::with_capacity(relations.len());
        for (i, r) in relations.iter().enumerate() {
            let root = Root::exact(p.at.node.clone());
            let inside = r.domain.iter().all(|c| c.holds(var, &root));
            leaves.push(if !inside {
                false
            } else if r.identical || p.equal.contains(&i) {
                compare_values(r.op, 0.0)
            } else {
                match sides(r, var, p.at.value) {
                    None => false,
                    Some((a, b)) if (a - b).abs() > 1e-9 * (1.0 + a.abs().max(b.abs())) => {
                        compare_values(r.op, a - b)
                    }
                    Some(_) => {
                        return unsupported("Kan ikke avgjøre ulikheten i et delepunkt.");
                    }
                }
            });
        }
        truth.push(!excluded && logic.value(&leaves));
        if j < last {
            let next = points[j + 1].at.value;
            truth.push(between(&logic, &relations, var, p.at.value, next)?);
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < truth.len() {
        if !truth[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i + 1 < truth.len() && truth[i + 1] {
            i += 1;
        }
        let end = i;
        i += 1;
        if start == end && start % 2 == 0 {
            out.push(solution(var, &points[start / 2].at)?);
            continue;
        }
        let low = &points[start / 2].at;
        let high = &points[end.div_ceil(2)].at;
        let interval = Expr::Interval {
            start: Box::new(convert::to_expr(&low.node)?),
            end: Box::new(convert::to_expr(&high.node)?),
            start_closed: start % 2 == 0,
            end_closed: end % 2 == 0,
        };
        out.push(Solution::Interval { var: var.to_owned(), interval });
    }
    Ok(out)
}

/// Løs `expr` for `var` på intervallet fra `low` til `high`.
pub(crate) fn solve(
    expr: &Expr,
    var: &str,
    low: &Expr,
    high: &Expr,
    closed: (bool, bool),
) -> Result<Vec<Solution>> {
    crate::budget::run(&[expr, low, high], || {
        let range = Range::new(low, high, closed, var)?;
        let mut expr = crate::as_equations(expr);
        if let Expr::List(items) = &expr
            && items.len() == 1
        {
            expr = items[0].clone();
        }
        if expr.free_symbols().iter().any(|s| s != var) {
            return unsupported("Sett inn tall for parameterne før du løser på et intervall.");
        }
        if crate::is_inequality(&expr) {
            return inequality_on(&expr, var, &range);
        }
        if matches!(expr, Expr::List(_) | Expr::Binary { op: BinaryOp::And | BinaryOp::Or, .. }) {
            return unsupported("Bare én likning eller ulikheter kan løses på et intervall.");
        }
        equation_on(&expr, var, &range)
    })
}
