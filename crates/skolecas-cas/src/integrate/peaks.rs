//! Hvor integranden kan ha smale topper, så kvadraturen kan få hint.

use super::*;

/// Har integranden knekkpunkter eller sprang, så den kan være null på hele delintervaller?
pub(super) fn piecewise(f: &Node) -> bool {
    numeric::has_steps(f)
        || f.any(&|n| matches!(n, Node::Func(m, _) if matches!(m.as_str(), "abs" | "min" | "max")))
}

/// Punktene der integranden kan ha en topp: nullpunktene til den deriverte. `None` når de ikke
/// kan finnes alle sammen.
pub(super) fn features(f: &Node, x: &str) -> Option<Vec<f64>> {
    if piecewise(f) {
        return None;
    }
    let slope = simplify(&differentiate(f, x).ok()?).ok()?;
    if slope.size() > 300 {
        return None;
    }
    let roots = solve::zeros(&solve::prepare(&slope, x), x, Domain::Real, 0).ok()?;
    if roots.list.iter().any(|r| r.param.is_some()) {
        return None;
    }
    // Røtter uten reell verdi er ikke steder på tallinja.
    Some(roots.list.iter().filter_map(|r| numeric::value(&r.value)).collect())
}

/// Flest hint kvadraturen får, og flest deluttrykk som søkes numerisk for å finne dem.
const MAX_HINTS: usize = 60;
const MAX_SEARCHED: usize = 8;

/// Deluttrykkene en smal topp kan komme av. En topp er smal fordi noe forstørrer et indre uttrykk
/// som selv varierer rolig, så toppen finnes der det indre uttrykket er null eller snur.
#[derive(Default)]
pub(super) struct Inner {
    polynomials: Vec<UPoly>,
    /// Eksponenter (`e^g` er størst der `g` er det).
    exponents: Vec<Node>,
    /// Summer som er argumenter eller grunntall.
    sums: Vec<Node>,
    /// Andre sammensatte argumenter og grunntall (`ln(x/c)` i `ln(x/c)^2`).
    others: Vec<Node>,
}

impl Inner {
    fn walk(&mut self, n: &Node, x: &str, argument: bool) {
        if !n.depends_on(x) || crate::budget::exhausted() {
            return;
        }
        let mut found = (n.size() <= 60).then(|| polynomial(n, x)).flatten();
        if found.is_none()
            && let Node::Add(terms) = n
        {
            if argument && !self.sums.contains(n) {
                self.sums.push(n.clone());
            }
            // Polynomleddene samlet: eksponenten kan stå ganget ut ved siden av andre ledd.
            let part: Vec<Node> =
                terms.iter().filter(|t| polynomial(t, x).is_some()).cloned().collect();
            found = polynomial(&node::add(part), x);
        }
        if let Some(p) = found
            && !self.polynomials.contains(&p)
        {
            self.polynomials.push(p);
        }
        match n {
            Node::Pow(b, e) => {
                candidate(&mut self.exponents, e, x);
                candidate(&mut self.others, b, x);
            }
            Node::Func(_, args) => args.iter().for_each(|a| candidate(&mut self.others, a, x)),
            _ => {}
        }
        let inside = matches!(n, Node::Func(..) | Node::Pow(..));
        for c in n.children() {
            self.walk(c, x, inside);
        }
    }

    /// Deluttrykkene som søkes numerisk, de mest sannsynlige først.
    fn searched(&self) -> Vec<&Node> {
        let mut out: Vec<&Node> = Vec::new();
        for g in self.exponents.iter().chain(&self.sums).chain(&self.others) {
            if !out.contains(&g) {
                out.push(g);
            }
        }
        out.truncate(MAX_SEARCHED);
        out
    }
}

pub(super) fn polynomial(n: &Node, x: &str) -> Option<UPoly> {
    UPoly::of(n, &node::sym(x)).filter(|p| (1..=12).contains(&p.degree()))
}

/// Ta med `g` når det er sammensatt og ikke et polynom; polynomene løses for seg.
fn candidate(list: &mut Vec<Node>, g: &Node, x: &str) {
    if g.depends_on(x)
        && !matches!(g, Node::Sym(_))
        && g.size() <= 60
        && polynomial(g, x).is_none()
        && !list.contains(g)
    {
        list.push(g.clone());
    }
}

/// Nullpunktene til `g` i `range`.
pub(super) fn zeros_between(g: &Node, x: &str, (low, high): (f64, f64)) -> Vec<f64> {
    Fun::new(g, x).map_or_else(|_| Vec::new(), |fun| numeric::roots_in(&|t| fun.at(t), low, high))
}

/// Steder en smal topp kan gjemme seg når integranden som helhet ikke har kjente topper: der en
/// polynomdel er null eller snur (`e^(−10^6 (x − c)^2) + 1/x`), og der et annet indre uttrykk
/// er null eller snur (`e^(−10^8 (e^x − 2)^2)`, `e^(−10^8 ln(x/c)^2)`).
pub(super) fn peak_hints(f: &Node, x: &str, range: (f64, f64)) -> Vec<f64> {
    let mut inner = Inner::default();
    inner.walk(f, x, false);
    let inside = |h: &f64| (range.0..=range.1).contains(h);
    let mut polynomial_hints = Vec::new();
    for p in inner.polynomials.iter().take(MAX_HINTS) {
        for q in [p.clone(), p.derivative()] {
            if let Some(c) = q.0.iter().map(ToPrimitive::to_f64).collect::<Option<Vec<_>>>() {
                polynomial_hints.extend(numeric::polynomial_roots(&c));
            }
        }
    }
    let mut found: Vec<Vec<f64>> = Vec::new();
    for g in inner.searched() {
        found.push(zeros_between(g, x, range));
        if let Ok(slope) = differentiate(g, x).and_then(|d| simplify(&d))
            && slope.depends_on(x)
        {
            found.push(zeros_between(&slope, x, range));
        }
    }
    // Et svingende uttrykk har hundrevis av nullpunkter, og de skal ikke fortrenge de få fra et
    // rolig.
    found.sort_by_key(Vec::len);
    let mut out: Vec<f64> = Vec::new();
    for h in polynomial_hints.into_iter().chain(found.into_iter().flatten()).filter(inside) {
        if out.len() < MAX_HINTS && !out.contains(&h) {
            out.push(h);
        }
    }
    out.sort_by(f64::total_cmp);
    out
}
