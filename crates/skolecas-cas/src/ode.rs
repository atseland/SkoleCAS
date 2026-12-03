//! Differensiallikninger: `LøsODE(y' = 2y, y(0) = 3)`.
//!
//! Støttet: `y' = g(x)`, lineære likninger av første orden, separable likninger der `y`-siden
//! er en potens, et andregradspolynom (bl.a. den logistiske) eller en eksponential, og lineære
//! likninger av andre orden med konstante koeffisienter. Hvert svar settes inn i likningen og
//! kontrolleres i tallpunkter før det gis; består det ikke, avvises oppgaven.

use std::collections::{BTreeMap, BTreeSet};

use num_traits::{Signed, ToPrimitive};
use skolecas_expr::{BinaryOp, Env, Expr, RelOp, eval_f64};

use crate::calculus;
use crate::condition::WHEN;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::factor;
use crate::integrate;
use crate::node::{self, Cn, Node};
use crate::numeric;
use crate::simplify::{self, simplify};

/// Plassholdere for `y`, `y'` og `y''` i den omskrevne likningen.
const Y: &str = "\u{2}y";
const P: &str = "\u{2}p";
const Q: &str = "\u{2}q";

/// Navnene i en differensiallikning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OdeNames {
    /// Den ukjente funksjonen.
    pub dependent: String,
    /// Variabelen den avhenger av.
    pub independent: String,
    /// Høyeste deriverte i likningen.
    pub order: u32,
}

impl OdeNames {
    /// `y`, `y'` og `y''`: navnene som tilhører den ukjente.
    pub fn unknowns(&self) -> [String; 3] {
        let y = &self.dependent;
        [y.clone(), format!("{y}'"), format!("{y}''")]
    }
}

/// `y''` er `y` derivert to ganger.
fn primes(name: &str) -> (&str, u32) {
    let base = name.trim_end_matches('\'');
    (base, (name.len() - base.len()) as u32)
}

fn find_derivatives(e: &Expr, found: &mut BTreeMap<String, u32>, arguments: &mut BTreeSet<String>) {
    let (name, args) = match e {
        Expr::Symbol(s) => (Some(s.as_str()), None),
        Expr::Call { name, args } => (Some(name.as_str()), Some(args)),
        Expr::Assign { name, .. } => (Some(name.as_str()), None),
        _ => (None, None),
    };
    if let Some(name) = name {
        let (base, order) = primes(name);
        if order > 0 && !base.is_empty() {
            let top = found.entry(base.to_owned()).or_default();
            *top = (*top).max(order);
            if let Some([Expr::Symbol(v)]) = args.map(Vec::as_slice) {
                arguments.insert(v.clone());
            }
        }
    }
    for c in e.children() {
        find_derivatives(c, found, arguments);
    }
}

/// Likningen på formen `venstre = høyre`; `y' = 2y` skrevet øverst er en tilordning.
fn as_equation(e: &Expr) -> Result<(Expr, Expr)> {
    match e {
        Expr::Equation { lhs, rhs } => Ok(((**lhs).clone(), (**rhs).clone())),
        Expr::Assign { name, params, value } => {
            let head = match params {
                Some(p) => {
                    Expr::call(name.clone(), p.iter().map(|s| Expr::symbol(s.clone())).collect())
                }
                None => Expr::symbol(name.clone()),
            };
            Ok((head, (**value).clone()))
        }
        _ => invalid("Skriv en differensiallikning, for eksempel y' = 2y."),
    }
}

/// Finn den ukjente funksjonen, variabelen og ordenen. Argumentene er likningen og deretter
/// betingelser; et navn alene blant dem oppgir variabelen.
pub fn ode_names(args: &[Expr]) -> Result<OdeNames> {
    let Some(first) = args.first() else {
        return invalid("Skriv en differensiallikning, for eksempel y' = 2y.");
    };
    let (lhs, rhs) = as_equation(first)?;
    let mut found = BTreeMap::new();
    let mut arguments = BTreeSet::new();
    find_derivatives(&lhs, &mut found, &mut arguments);
    find_derivatives(&rhs, &mut found, &mut arguments);
    let mut found = found.into_iter();
    let Some((dependent, order)) = found.next() else {
        return invalid("Likningen må inneholde en derivert, for eksempel y' eller dy/dx.");
    };
    if found.next().is_some() {
        return unsupported("Systemer av differensiallikninger støttes ikke.");
    }
    if order > 2 {
        return unsupported("Bare differensiallikninger av første og andre orden støttes.");
    }
    let written = args[1..].iter().find_map(|a| match a {
        Expr::Symbol(s) => Some(s.clone()),
        _ => None,
    });
    let independent = match written {
        Some(v) => v,
        None if arguments.len() == 1 => arguments.into_iter().next().unwrap_or_default(),
        None => {
            let mut free = lhs.free_symbols();
            free.extend(rhs.free_symbols());
            let time = !free.contains("x") && free.contains("t") && dependent != "t";
            if time || dependent == "x" { "t".to_owned() } else { "x".to_owned() }
        }
    };
    if independent == dependent {
        return invalid("Den ukjente funksjonen kan ikke være sin egen variabel.");
    }
    Ok(OdeNames { dependent, independent, order })
}

/// Bytt `y`, `y'` og `y''` (også skrevet `y(x)`, `y'(x)`) med plassholderne.
fn lower(e: &Expr, names: &OdeNames) -> Result<Expr> {
    let go = |x: &Expr| lower(x, names);
    let placeholder = |name: &str| {
        let (base, order) = primes(name);
        (base == names.dependent).then(|| Expr::symbol([Y, P, Q][order.min(2) as usize]))
    };
    Ok(match e {
        Expr::Symbol(s) => placeholder(s).unwrap_or_else(|| e.clone()),
        Expr::Call { name, args } => match placeholder(name) {
            Some(p) => match args.as_slice() {
                [Expr::Symbol(v)] if *v == names.independent => p,
                _ => {
                    return invalid(format!(
                        "I likningen skrives den ukjente «{0}» eller «{0}({1})». Mener du et \
                         produkt, skriv «{0}*(…)».",
                        names.dependent, names.independent
                    ));
                }
            },
            None => Expr::call(name.clone(), args.iter().map(go).collect::<Result<_>>()?),
        },
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)?),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs)?, go(rhs)?),
        Expr::Number(_) | Expr::Constant(_) => e.clone(),
        _ => return invalid("Differensiallikningen kan bare inneholde vanlige uttrykk."),
    })
}

/// En betingelse `y(at) = value` (`order` 0) eller `y'(at) = value` (`order` 1).
#[derive(Debug, Clone)]
struct Condition {
    order: u32,
    at: Node,
    value: Node,
}

const CONDITION_FORM: &str = "Skriv betingelsene som y(0) = 1 eller y'(0) = 2.";

fn condition(e: &Expr, names: &OdeNames) -> Result<Condition> {
    let build = |order: u32, at: &Expr, value: &Expr| -> Result<Condition> {
        let at = simplify(&convert::from_expr(at)?)?;
        let value = simplify(&convert::from_expr(value)?)?;
        if order >= names.order {
            return invalid("Betingelsen har like høy derivert som likningen.");
        }
        for n in [&at, &value] {
            if n.depends_on(&names.independent) || n.depends_on(&names.dependent) {
                return invalid(CONDITION_FORM);
            }
        }
        Ok(Condition { order, at, value })
    };
    match e {
        Expr::Tuple(p) if p.len() == 2 => build(0, &p[0], &p[1]),
        Expr::Equation { lhs, rhs } => match &**lhs {
            Expr::Call { name, args } if args.len() == 1 && primes(name).0 == names.dependent => {
                build(primes(name).1, &args[0], rhs)
            }
            // `y(0)` lest uten likningen foran er produktet `y·0`.
            Expr::Binary { op: BinaryOp::Mul, lhs: head, rhs: at } if matches!(&**head, Expr::Symbol(s) if *s == names.dependent) => {
                build(0, at, rhs)
            }
            _ => invalid(CONDITION_FORM),
        },
        _ => invalid(CONDITION_FORM),
    }
}

fn d(f: &Node, var: &str) -> Result<Node> {
    simplify(&calculus::differentiate(f, var)?)
}

fn at(f: &Node, var: &str, value: &Node) -> Result<Node> {
    let out = simplify(&f.subs(var, value))?;
    if out == Node::Undefined {
        return invalid("Betingelsen ligger utenfor definisjonsmengden til løsningen.");
    }
    Ok(out)
}

/// Forenkle hvert ledd for seg. Hele summen på felles brøkstrek ville blitt uleselig.
fn tidy(n: &Node) -> Result<Node> {
    Ok(match n {
        Node::Add(terms) => node::add(terms.iter().map(simplify).collect::<Result<_>>()?),
        other => simplify(other)?,
    })
}

/// Er konstanten null? `None` når den inneholder bokstaver og ikke er identisk null.
fn vanishes(n: &Node) -> Option<bool> {
    if simplify::is_zero(n) {
        return Some(true);
    }
    if n.has_symbols() { None } else { numeric::value(n).map(|v| v.abs() < 1e-12) }
}

fn exp(x: Node) -> Node {
    node::pow(node::e(), x)
}

fn square(x: Node) -> Node {
    node::pow(x, node::n(2))
}

/// Et uttrykk som må være ikke-negativt for at grenen skal gjelde.
#[derive(Debug, Clone)]
struct Branch {
    value: Node,
    nonnegative: Option<Node>,
}

impl Branch {
    fn plain(value: Node) -> Branch {
        Branch { value, nonnegative: None }
    }
}

/// Formen på den generelle løsningen av en likning av første orden. `g` er en antiderivert av
/// den delen som bare har den uavhengige variabelen.
enum Shape {
    /// `y = particular + C·homogeneous`.
    Linear { particular: Node, homogeneous: Node },
    /// `y' = g'·(y - r)^2`.
    Square { r: Node, g: Node },
    /// `y' = g'·(y - r)^3`.
    Cube { r: Node, g: Node },
    /// `y' = g'/(y - r)`.
    Reciprocal { r: Node, g: Node },
    /// `y' = g'·sqrt(y - r)`.
    Root { r: Node, g: Node },
    /// `y' = g'·(y - a)(y - b)`.
    TwoRoots { a: Node, b: Node, g: Node },
    /// `y' = g'·((y - m)^2 + s^2)`.
    Tangent { m: Node, s: Node, g: Node },
    /// `y' = g'·e^(k y)`.
    Exponential { k: Node, g: Node },
}

impl Shape {
    fn general(&self, c: &Node) -> Vec<Branch> {
        match self {
            Shape::Linear { particular, homogeneous } => {
                vec![Branch::plain(node::add(vec![
                    particular.clone(),
                    node::mul(vec![c.clone(), homogeneous.clone()]),
                ]))]
            }
            Shape::Square { r, g } => vec![Branch::plain(node::sub(
                r.clone(),
                node::pow(node::add(vec![g.clone(), c.clone()]), node::n(-1)),
            ))],
            Shape::Cube { r, g } => {
                let inside = node::sub(c.clone(), node::mul(vec![node::n(2), g.clone()]));
                let u = node::pow(inside, node::ratio(-1, 2));
                vec![
                    Branch::plain(node::add(vec![r.clone(), u.clone()])),
                    Branch::plain(node::sub(r.clone(), u)),
                ]
            }
            Shape::Reciprocal { r, g } => {
                let u =
                    node::sqrt(node::add(vec![node::mul(vec![node::n(2), g.clone()]), c.clone()]));
                vec![
                    Branch::plain(node::add(vec![r.clone(), u.clone()])),
                    Branch::plain(node::sub(r.clone(), u)),
                ]
            }
            Shape::Root { r, g } => {
                let inside = node::add(vec![g.clone(), c.clone()]);
                vec![Branch {
                    value: node::add(vec![
                        r.clone(),
                        node::mul(vec![node::ratio(1, 4), square(inside.clone())]),
                    ]),
                    nonnegative: Some(inside),
                }]
            }
            Shape::TwoRoots { a, b, g } => {
                vec![Branch::plain(two_roots(a, b, g, c))]
            }
            Shape::Tangent { m, s, g } => {
                let angle = node::mul(vec![s.clone(), node::add(vec![g.clone(), c.clone()])]);
                vec![Branch::plain(node::add(vec![
                    m.clone(),
                    node::mul(vec![s.clone(), node::func1("tan", angle)]),
                ]))]
            }
            Shape::Exponential { k, g } => {
                let inside = node::sub(c.clone(), node::mul(vec![k.clone(), g.clone()]));
                vec![Branch::plain(node::neg(node::div(node::ln(inside), k.clone())))]
            }
        }
    }

    /// Konstante løsninger som ingen verdi av konstanten gir.
    fn lost(&self) -> Vec<Node> {
        match self {
            Shape::Square { r, .. } | Shape::Cube { r, .. } | Shape::Root { r, .. } => {
                vec![r.clone()]
            }
            Shape::TwoRoots { b, .. } => vec![b.clone()],
            _ => Vec::new(),
        }
    }

    /// Løsningen gjennom `(x0, y0)`.
    fn through(&self, x: &str, x0: &Node, y0: &Node) -> Result<Branch> {
        let g0 = |g: &Node| at(g, x, x0);
        let offset = |r: &Node| simplify(&node::sub(y0.clone(), r.clone()));
        let sign = |u: &Node| {
            simplify::sign(u).ok_or(CasError::Unsupported(
                "Fortegnet til startverdien må være kjent for å velge løsning.".to_owned(),
            ))
        };
        Ok(match self {
            Shape::Linear { particular, homogeneous } => {
                let h = at(homogeneous, x, x0)?;
                if vanishes(&h) == Some(true) {
                    return invalid("Betingelsen bestemmer ingen entydig løsning.");
                }
                let c = node::div(node::sub(y0.clone(), at(particular, x, x0)?), h);
                self.general(&simplify(&c)?).remove(0)
            }
            Shape::Square { r, g } => {
                let u = offset(r)?;
                if vanishes(&u) == Some(true) {
                    return Ok(Branch::plain(r.clone()));
                }
                let c = node::sub(node::neg(node::pow(u, node::n(-1))), g0(g)?);
                self.general(&simplify(&c)?).remove(0)
            }
            Shape::Cube { r, g } => {
                let u = offset(r)?;
                if vanishes(&u) == Some(true) {
                    return Ok(Branch::plain(r.clone()));
                }
                let side = sign(&u)?;
                let c =
                    node::add(vec![node::pow(u, node::n(-2)), node::mul(vec![node::n(2), g0(g)?])]);
                let mut both = self.general(&simplify(&c)?);
                both.swap_remove(usize::from(side < 0))
            }
            Shape::Reciprocal { r, g } => {
                let u = offset(r)?;
                let side = sign(&u)?;
                if side == 0 {
                    return invalid(
                        "Likningen er ikke definert i startpunktet, så løsningen er ikke entydig.",
                    );
                }
                let c = node::sub(square(u), node::mul(vec![node::n(2), g0(g)?]));
                let mut both = self.general(&simplify(&c)?);
                both.swap_remove(usize::from(side < 0))
            }
            Shape::Root { r, g } => {
                let u = offset(r)?;
                match sign(&u)? {
                    0 => {
                        return invalid(
                            "Startverdien ligger på en likevekt der løsningen ikke er entydig.",
                        );
                    }
                    s if s < 0 => {
                        return invalid("Startverdien ligger utenfor definisjonsmengden.");
                    }
                    _ => {}
                }
                let c = node::sub(node::mul(vec![node::n(2), node::sqrt(u)]), g0(g)?);
                self.general(&simplify(&c)?).remove(0)
            }
            Shape::TwoRoots { a, b, g } => {
                if vanishes(&offset(a)?) == Some(true) {
                    return Ok(Branch::plain(a.clone()));
                }
                let u = offset(b)?;
                if vanishes(&u) == Some(true) {
                    return Ok(Branch::plain(b.clone()));
                }
                let delta = node::sub(a.clone(), b.clone());
                let c = node::mul(vec![
                    node::sub(node::div(delta.clone(), u), node::n(1)),
                    exp(node::neg(node::mul(vec![delta, g0(g)?]))),
                ]);
                self.general(&simplify(&c)?).remove(0)
            }
            Shape::Tangent { m, s, g } => {
                let slope = node::div(offset(m)?, s.clone());
                let c = node::sub(node::div(node::func1("atan", slope), s.clone()), g0(g)?);
                self.general(&simplify(&c)?).remove(0)
            }
            Shape::Exponential { k, g } => {
                let c = node::add(vec![
                    exp(node::neg(node::mul(vec![k.clone(), y0.clone()]))),
                    node::mul(vec![k.clone(), g0(g)?]),
                ]);
                self.general(&simplify(&c)?).remove(0)
            }
        })
    }
}

fn two_roots(a: &Node, b: &Node, g: &Node, c: &Node) -> Node {
    let delta = node::sub(a.clone(), b.clone());
    let power = exp(node::mul(vec![delta.clone(), g.clone()]));
    let below = node::add(vec![node::n(1), node::mul(vec![c.clone(), power])]);
    node::add(vec![b.clone(), node::div(delta, below)])
}

/// `ln|u|` i en antiderivert av `p` blir `ln u` når koeffisienten er hel: fortegnet går inn i
/// konstanten, og `e^(2 ln x)` forkortes til `x^2`.
fn drop_absolute(p: &Node) -> Node {
    let term = |t: &Node| {
        let (c, rest) = node::split_coeff(t);
        match &rest {
            Node::Func(name, args) if name == "ln" && c.is_integer() => match args.as_slice() {
                [Node::Func(inner, u)] if inner == "abs" && u.len() == 1 => {
                    node::mul(vec![Node::Num(c), node::ln(u[0].clone())])
                }
                _ => t.clone(),
            },
            _ => t.clone(),
        }
    };
    match p {
        Node::Add(terms) => node::add(terms.iter().map(term).collect()),
        other => term(other),
    }
}

fn integral(f: &Node, x: &str) -> Result<Node> {
    if simplify::is_zero(f) {
        return Ok(node::n(0));
    }
    match integrate::antiderivative(f, x) {
        Ok(v) => simplify(&v),
        Err(first) => {
            let spread = simplify(&simplify::expand(f)?)?;
            integrate::antiderivative(&spread, x).and_then(|v| simplify(&v)).map_err(|_| first)
        }
    }
}

// ---- Ubestemte koeffisienter ------------------------------------------------------------------

/// `coefficient · x^degree · e^(k x) · cos(w x)` (eller `sin`).
#[derive(Debug, Clone)]
struct Term {
    coefficient: Node,
    degree: usize,
    k: Node,
    w: Node,
    sine: bool,
}

/// Høyeste grad på polynomet foran en eksponential eller svingning.
const MAX_DEGREE: usize = 8;

/// `u = slope·x + rest` med konstant stigning.
fn linear_in(u: &Node, x: &str) -> Option<(Node, Node)> {
    let slope = d(u, x).ok()?;
    if slope.depends_on(x) {
        return None;
    }
    let rest = simplify(&u.subs(x, &node::n(0))).ok()?;
    let whole = node::add(vec![node::mul(vec![slope.clone(), node::sym(x)]), rest.clone()]);
    simplify::is_zero(&node::sub(u.clone(), whole)).then_some((slope, rest))
}

fn forcing_term(t: &Node, x: &str) -> Option<Vec<Term>> {
    let factors = match t {
        Node::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let mut coefficient = Vec::new();
    let mut degree = 0usize;
    let mut k = Vec::new();
    let mut wave: Option<(bool, Node, Node)> = None;
    for f in factors {
        if !f.depends_on(x) {
            coefficient.push(f);
            continue;
        }
        match &f {
            Node::Sym(s) if s == x => degree += 1,
            Node::Pow(b, e) if matches!(&**b, Node::Sym(s) if s == x) => {
                let n = e.as_num().filter(|r| r.is_integer() && !r.is_negative())?;
                degree += n.to_integer().to_usize()?;
            }
            Node::Pow(b, e) if !b.depends_on(x) && node::is_positive(b) => {
                let (slope, rest) = linear_in(e, x)?;
                let rate = if **b == Node::Const(Cn::E) {
                    slope
                } else {
                    node::mul(vec![slope, node::ln((**b).clone())])
                };
                k.push(rate);
                coefficient.push(node::pow((**b).clone(), rest));
            }
            Node::Func(name, args) if (name == "sin" || name == "cos") && args.len() == 1 => {
                if wave.is_some() {
                    return None;
                }
                let (slope, phase) = linear_in(&args[0], x)?;
                wave = Some((name == "sin", slope, phase));
            }
            _ => return None,
        }
    }
    if degree > MAX_DEGREE {
        return None;
    }
    let coefficient = simplify(&node::mul(coefficient)).ok()?;
    let k = simplify(&node::add(k)).ok()?;
    if k.has_symbols() {
        return None;
    }
    let Some((sine, w, phase)) = wave else {
        return Some(vec![Term { coefficient, degree, k, w: node::n(0), sine: false }]);
    };
    if w.has_symbols() {
        return None;
    }
    let negative = numeric::value(&w)? < 0.0;
    // sin(w x + φ) og cos(w x + φ) skrevet med summeformlene.
    let w = if negative { node::neg(w) } else { w };
    let phase = if negative { node::neg(phase) } else { phase };
    let flip = if negative && sine { node::n(-1) } else { node::n(1) };
    let coefficient = node::mul(vec![flip, coefficient]);
    let (sin, cos) = (node::func1("sin", phase.clone()), node::func1("cos", phase));
    let (with_sine, with_cosine) = if sine { (cos, sin) } else { (node::neg(sin), cos) };
    let mut out = Vec::new();
    for (factor, sine) in [(with_cosine, false), (with_sine, true)] {
        let coefficient = simplify(&node::mul(vec![coefficient.clone(), factor])).ok()?;
        if !coefficient.is_zero() {
            out.push(Term { coefficient, degree, k: k.clone(), w: w.clone(), sine });
        }
    }
    Some(out)
}

/// Høyresiden delt i ledd av formen polynom · eksponential · svingning.
fn forcing(f: &Node, x: &str) -> Option<Vec<Term>> {
    if simplify::is_zero(f) {
        return Some(Vec::new());
    }
    let spread = simplify(&simplify::expand(f).ok()?).ok()?;
    let terms = match &spread {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let mut out = Vec::new();
    for t in &terms {
        out.extend(forcing_term(t, x)?);
    }
    Some(out)
}

#[derive(Debug, Clone)]
struct Complex {
    re: Node,
    im: Node,
}

impl Complex {
    fn real(re: Node) -> Complex {
        Complex { re, im: node::n(0) }
    }

    fn scaled(&self, k: i64) -> Complex {
        Complex {
            re: node::mul(vec![node::n(k), self.re.clone()]),
            im: node::mul(vec![node::n(k), self.im.clone()]),
        }
    }

    fn times(&self, o: &Complex) -> Complex {
        Complex {
            re: node::sub(
                node::mul(vec![self.re.clone(), o.re.clone()]),
                node::mul(vec![self.im.clone(), o.im.clone()]),
            ),
            im: node::add(vec![
                node::mul(vec![self.re.clone(), o.im.clone()]),
                node::mul(vec![self.im.clone(), o.re.clone()]),
            ]),
        }
    }

    fn minus(&self, o: &Complex) -> Complex {
        Complex {
            re: node::sub(self.re.clone(), o.re.clone()),
            im: node::sub(self.im.clone(), o.im.clone()),
        }
    }

    fn over(&self, o: &Complex) -> Result<Complex> {
        let size = simplify(&node::add(vec![square(o.re.clone()), square(o.im.clone())]))?;
        let top = self.times(&Complex { re: o.re.clone(), im: node::neg(o.im.clone()) });
        Complex { re: node::div(top.re, size.clone()), im: node::div(top.im, size) }.simplified()
    }

    fn simplified(&self) -> Result<Complex> {
        let tidy = |n: &Node| simplify(&simplify::rational(n).unwrap_or_else(|_| n.clone()));
        Ok(Complex { re: tidy(&self.re)?, im: tidy(&self.im)? })
    }

    fn is_zero(&self) -> bool {
        simplify::is_zero(&self.re) && simplify::is_zero(&self.im)
    }
}

/// En partikulær løsning av `c2 y'' + c1 y' + c0 y = term`.
///
/// Med `λ = k + wi` er `y = Re(Z(x)·e^(λx))`, der polynomet `Z` oppfyller
/// `p(λ) Z + p'(λ) Z' + c2 Z'' = (høyresidens polynom)`. Er `λ` en rot i det karakteristiske
/// polynomet med multiplisitet `s`, har `Z` leddene `x^s, …, x^(s + grad)`.
fn particular_term(c: &[Node; 3], t: &Term, x: &str) -> Result<Node> {
    let (k, w) = (&t.k, &t.w);
    let p = Complex {
        re: node::add(vec![
            c[0].clone(),
            node::mul(vec![c[1].clone(), k.clone()]),
            node::mul(vec![c[2].clone(), node::sub(square(k.clone()), square(w.clone()))]),
        ]),
        im: node::add(vec![
            node::mul(vec![c[1].clone(), w.clone()]),
            node::mul(vec![node::n(2), c[2].clone(), k.clone(), w.clone()]),
        ]),
    }
    .simplified()?;
    let slope = Complex {
        re: node::add(vec![c[1].clone(), node::mul(vec![node::n(2), c[2].clone(), k.clone()])]),
        im: node::mul(vec![node::n(2), c[2].clone(), w.clone()]),
    }
    .simplified()?;
    let curve = Complex::real(c[2].clone());
    let shift = if !p.is_zero() {
        0
    } else if !slope.is_zero() {
        1
    } else {
        2
    };
    if shift == 2 && curve.is_zero() {
        return Err(CasError::CannotSolve);
    }
    // Høyresiden som Re(rhs·x^grad·e^(λx)): cos har koeffisienten selv, sin har −i ganger den.
    let top = if t.sine {
        Complex { re: node::n(0), im: node::neg(t.coefficient.clone()) }
    } else {
        Complex::real(t.coefficient.clone())
    };
    let size = t.degree + shift + 3;
    let mut z = vec![Complex::real(node::n(0)); size];
    for j in (0..=t.degree).rev() {
        let want = if j == t.degree { top.clone() } else { Complex::real(node::n(0)) };
        let next = (j + 1) as i64;
        let second = next * (j + 2) as i64;
        let value = match shift {
            0 => want
                .minus(&slope.times(&z[j + 1]).scaled(next))
                .minus(&curve.times(&z[j + 2]).scaled(second))
                .over(&p)?,
            1 => want.minus(&curve.times(&z[j + 2]).scaled(second)).over(&slope.scaled(next))?,
            _ => want.over(&curve.scaled(second))?,
        };
        z[j + shift] = value;
    }
    let wx = node::mul(vec![w.clone(), node::sym(x)]);
    let grow = exp(node::mul(vec![k.clone(), node::sym(x)]));
    let mut out = Vec::new();
    for (m, coefficient) in z.iter().enumerate() {
        let power = node::pow(node::sym(x), node::n(m as i64));
        if !simplify::is_zero(&coefficient.re) {
            out.push(node::mul(vec![
                coefficient.re.clone(),
                power.clone(),
                grow.clone(),
                node::func1("cos", wx.clone()),
            ]));
        }
        if !simplify::is_zero(&coefficient.im) {
            out.push(node::mul(vec![
                node::n(-1),
                coefficient.im.clone(),
                power,
                grow.clone(),
                node::func1("sin", wx.clone()),
            ]));
        }
    }
    simplify(&node::add(out))
}

fn particular(c: &[Node; 3], terms: &[Term], x: &str) -> Result<Node> {
    let parts: Vec<Node> = terms.iter().map(|t| particular_term(c, t, x)).collect::<Result<_>>()?;
    simplify(&node::add(parts))
}

// ---- Første orden -----------------------------------------------------------------------------

fn linear(p: &Node, q: &Node, x: &str) -> Result<Shape> {
    if !p.depends_on(x) {
        let homogeneous = simplify(&exp(node::neg(node::mul(vec![p.clone(), node::sym(x)]))))?;
        if simplify::is_zero(q) {
            return Ok(Shape::Linear { particular: node::n(0), homogeneous });
        }
        if !p.has_symbols()
            && let Some(terms) = forcing(q, x)
        {
            let c = [p.clone(), node::n(1), node::n(0)];
            return Ok(Shape::Linear { particular: particular(&c, &terms, x)?, homogeneous });
        }
    }
    // Integrerende faktor e^P, der P er en antiderivert av p.
    let big = drop_absolute(&integral(p, x)?);
    let factor = simplify(&exp(big.clone()))?;
    let homogeneous = simplify(&exp(node::neg(big)))?;
    if simplify::is_zero(q) {
        return Ok(Shape::Linear { particular: node::n(0), homogeneous });
    }
    let inner = integral(&simplify(&node::mul(vec![q.clone(), factor]))?, x)?;
    let product = node::mul(vec![inner, homogeneous.clone()]);
    let spread = simplify(&simplify::expand(&product)?)?;
    Ok(Shape::Linear { particular: spread, homogeneous })
}

const NOT_SEPARABLE: &str =
    "Likningen er verken lineær eller separabel på en form som støttes. Prøv NLøsODE.";

/// Del `r` i `g(x)·h(y)`.
fn split(r: &Node, x: &str) -> Option<(Node, Node)> {
    let factors = match r {
        Node::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let (mut g, mut h) = (Vec::new(), Vec::new());
    for f in factors {
        if !f.depends_on(Y) {
            g.push(f);
        } else if !f.depends_on(x) {
            h.push(f);
        } else {
            // e^(a(x) + b(y)) = e^a(x)·e^b(y).
            let Node::Pow(base, exponent) = &f else { return None };
            if base.depends_on(x) || base.depends_on(Y) {
                return None;
            }
            let Node::Add(terms) = &**exponent else { return None };
            let (mut left, mut right) = (Vec::new(), Vec::new());
            for t in terms {
                match (t.depends_on(x), t.depends_on(Y)) {
                    (true, true) => return None,
                    (_, true) => right.push(t.clone()),
                    _ => left.push(t.clone()),
                }
            }
            g.push(node::pow((**base).clone(), node::add(left)));
            h.push(node::pow((**base).clone(), node::add(right)));
        }
    }
    Some((node::mul(g), node::mul(h)))
}

/// `h(y) = y^2 + b y + c` ganget med `g(x)`.
fn quadratic(g: &Node, b: &Node, c: &Node, x: &str) -> Result<Shape> {
    let big = integral(g, x)?;
    let half = |n: Node| simplify(&node::mul(vec![node::ratio(1, 2), n]));
    let disc = simplify(&simplify::expand(&node::sub(
        square(b.clone()),
        node::mul(vec![node::n(4), c.clone()]),
    ))?)?;
    if simplify::is_zero(&disc) {
        return Ok(Shape::Square { r: half(node::neg(b.clone()))?, g: big });
    }
    // Uten konstantledd er røttene 0 og −b, også med bokstaver (logistisk vekst).
    if simplify::is_zero(c) {
        let other = simplify(&node::neg(b.clone()))?;
        return Ok(Shape::TwoRoots { a: other, b: node::n(0), g: big });
    }
    match simplify::sign(&disc) {
        Some(1) => {
            let root = node::sqrt(disc);
            let a = half(node::add(vec![node::neg(b.clone()), root.clone()]))?;
            let b = half(node::sub(node::neg(b.clone()), root))?;
            Ok(Shape::TwoRoots { a, b, g: big })
        }
        Some(-1) => Ok(Shape::Tangent {
            m: half(node::neg(b.clone()))?,
            s: half(node::sqrt(node::neg(disc)))?,
            g: big,
        }),
        _ => unsupported("Fortegnet til diskriminanten avhenger av bokstavene i likningen."),
    }
}

fn separable(g: &Node, h: &Node, x: &str) -> Result<Shape> {
    let first = d(h, Y)?;
    if let Node::Pow(base, exponent) = h {
        // Eksponentialfunksjon e^(k y + m).
        if **base == Node::Const(Cn::E) {
            let Some((k, m)) = linear_in(exponent, Y) else { return unsupported(NOT_SEPARABLE) };
            let g = simplify(&node::mul(vec![g.clone(), exp(m)]))?;
            return Ok(Shape::Exponential { k, g: integral(&g, x)? });
        }
        // Potens (a y + m)^n.
        if let (Some((a, m)), Some(n)) = (linear_in(base, Y), exponent.as_num()) {
            if !a.is_one() && simplify::sign(&a) != Some(1) {
                return unsupported(NOT_SEPARABLE);
            }
            let r = simplify(&node::neg(node::div(m, a.clone())))?;
            let g = simplify(&node::mul(vec![g.clone(), node::pow(a, (**exponent).clone())]))?;
            let big = integral(&g, x)?;
            let half = |p: i64, q: i64| *n == crate::arith::frac(p, q);
            return Ok(if half(2, 1) {
                Shape::Square { r, g: big }
            } else if half(3, 1) {
                Shape::Cube { r, g: big }
            } else if half(-1, 1) {
                Shape::Reciprocal { r, g: big }
            } else if half(1, 2) {
                Shape::Root { r, g: big }
            } else {
                return unsupported(NOT_SEPARABLE);
            });
        }
    }
    // Andregradspolynom i y.
    let second = d(&first, Y)?;
    if !second.is_zero() && !second.depends_on(Y) {
        let zero = node::n(0);
        let a2 = simplify(&node::mul(vec![node::ratio(1, 2), second]))?;
        let a1 = simplify(&first.subs(Y, &zero))?;
        let a0 = simplify(&h.subs(Y, &zero))?;
        let over = |n: Node| simplify(&node::div(n, a2.clone()));
        let g = simplify(&node::mul(vec![g.clone(), a2.clone()]))?;
        return quadratic(&g, &over(a1)?, &over(a0)?, x);
    }
    unsupported(NOT_SEPARABLE)
}

fn first_order(r: &Node, x: &str) -> Result<Shape> {
    if !r.depends_on(Y) {
        return Ok(Shape::Linear { particular: integral(r, x)?, homogeneous: node::n(1) });
    }
    let slope = d(r, Y)?;
    let zero = node::n(0);
    if !slope.depends_on(Y) {
        let rest = node::sub(r.clone(), node::mul(vec![slope.clone(), node::sym(Y)]));
        let q = simplify(&simplify::expand(&rest)?)?;
        if !q.depends_on(Y) {
            return linear(&simplify(&node::neg(slope))?, &q, x);
        }
    }
    // Andregradsuttrykk i y med koeffisienter som har en felles faktor i x.
    let second = d(&slope, Y)?;
    if !second.is_zero() && !second.depends_on(Y) {
        let a2 = simplify(&node::mul(vec![node::ratio(1, 2), second]))?;
        let a1 = simplify(&slope.subs(Y, &zero))?;
        let a0 = simplify(&r.subs(Y, &zero))?;
        if a1 != Node::Undefined && a0 != Node::Undefined {
            let over = |n: &Node| {
                let q = node::div(n.clone(), a2.clone());
                simplify(&simplify::rational(&q).unwrap_or(q))
            };
            let (b, c) = (over(&a1)?, over(&a0)?);
            if !b.depends_on(x) && !c.depends_on(x) {
                return quadratic(&a2, &b, &c, x);
            }
        }
    }
    if let Some((g, h)) = split(r, x) {
        return separable(&g, &h, x);
    }
    let factored = convert::from_expr(&factor::factor(r)?)?;
    match split(&factored, x) {
        Some((g, h)) => separable(&g, &h, x),
        None => unsupported(NOT_SEPARABLE),
    }
}

// ---- Andre orden ------------------------------------------------------------------------------

/// `y'' + a y' + b y = f(x)`: en partikulær løsning og to uavhengige løsninger av den homogene.
struct Second {
    particular: Node,
    basis: [Node; 2],
}

fn second_order(a: &Node, b: &Node, f: &Node, x: &str) -> Result<Second> {
    let disc = simplify(&simplify::expand(&node::sub(
        square(a.clone()),
        node::mul(vec![node::n(4), b.clone()]),
    ))?)?;
    let var = node::sym(x);
    let half = |n: Node| simplify(&node::mul(vec![node::ratio(1, 2), n]));
    let grow = |r: &Node| simplify(&exp(node::mul(vec![r.clone(), var.clone()])));
    let middle = half(node::neg(a.clone()))?;
    let basis = if simplify::is_zero(&disc) {
        let first = grow(&middle)?;
        [first.clone(), node::mul(vec![var.clone(), first])]
    } else {
        match simplify::sign(&disc) {
            Some(1) => {
                let root = node::sqrt(disc);
                let r1 = half(node::add(vec![node::neg(a.clone()), root.clone()]))?;
                let r2 = half(node::sub(node::neg(a.clone()), root))?;
                [grow(&r1)?, grow(&r2)?]
            }
            Some(-1) => {
                let beta = half(node::sqrt(node::neg(disc)))?;
                let angle = node::mul(vec![beta, var.clone()]);
                let envelope = grow(&middle)?;
                [
                    node::mul(vec![envelope.clone(), node::func1("cos", angle.clone())]),
                    node::mul(vec![envelope, node::func1("sin", angle)]),
                ]
            }
            _ => {
                return unsupported(
                    "Fortegnet til diskriminanten avhenger av bokstavene i likningen.",
                );
            }
        }
    };
    let particular = if simplify::is_zero(f) {
        node::n(0)
    } else {
        match forcing(f, x) {
            Some(terms) => particular(&[b.clone(), a.clone(), node::n(1)], &terms, x)?,
            None if a.is_zero() && b.is_zero() => integral(&integral(f, x)?, x)?,
            None => {
                return unsupported(
                    "Høyresiden må være satt sammen av polynomer, eksponentialfunksjoner, sinus \
                     og cosinus. Prøv NLøsODE.",
                );
            }
        }
    };
    Ok(Second { particular, basis })
}

impl Second {
    fn general(&self, c1: &Node, c2: &Node) -> Node {
        node::add(vec![
            node::mul(vec![c1.clone(), self.basis[0].clone()]),
            node::mul(vec![c2.clone(), self.basis[1].clone()]),
            self.particular.clone(),
        ])
    }

    fn through(&self, x: &str, conditions: &[Condition]) -> Result<Node> {
        let [one, two] = conditions else {
            return invalid("En likning av andre orden trenger to betingelser, eller ingen.");
        };
        let row = |c: &Condition| -> Result<[Node; 3]> {
            let value = |f: &Node| -> Result<Node> {
                let f = if c.order == 0 { f.clone() } else { d(f, x)? };
                at(&f, x, &c.at)
            };
            let right = node::sub(c.value.clone(), value(&self.particular)?);
            Ok([value(&self.basis[0])?, value(&self.basis[1])?, simplify(&right)?])
        };
        let (p, q) = (row(one)?, row(two)?);
        let cross = |a: &Node, b: &Node, c: &Node, d: &Node| {
            simplify(&node::sub(
                node::mul(vec![a.clone(), b.clone()]),
                node::mul(vec![c.clone(), d.clone()]),
            ))
        };
        let det = cross(&p[0], &q[1], &p[1], &q[0])?;
        if vanishes(&det) == Some(true) {
            return invalid("Betingelsene bestemmer ingen entydig løsning.");
        }
        let c1 = simplify(&node::div(cross(&p[2], &q[1], &p[1], &q[2])?, det.clone()))?;
        let c2 = simplify(&node::div(cross(&p[0], &q[2], &p[2], &q[0])?, det))?;
        Ok(self.general(&c1, &c2))
    }
}

// ---- Kontroll ---------------------------------------------------------------------------------

struct Values<'a>(&'a BTreeMap<String, f64>);

impl Env for Values<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        self.0.get(name).copied()
    }
}

/// Sett løsningen inn i likningen i tallpunkter med ulike verdier av konstanter og parametre.
fn satisfies(equation: &Node, branch: &Branch, x: &str, order: u32) -> Result<bool> {
    let y = &branch.value;
    let first = d(y, x)?;
    let second = if order == 2 { d(&first, x)? } else { node::n(0) };
    let exprs: Vec<Expr> =
        [y, &first, &second].into_iter().map(convert::to_expr).collect::<Result<_>>()?;
    let terms: Vec<Expr> = match equation {
        Node::Add(t) => t.iter().map(convert::to_expr).collect::<Result<_>>()?,
        other => vec![convert::to_expr(other)?],
    };
    let region = branch.nonnegative.as_ref().map(convert::to_expr).transpose()?;
    let mut names = y.symbols();
    names.extend(equation.symbols());
    for reserved in [x, Y, P, Q] {
        names.remove(reserved);
    }
    const SAMPLES: [f64; 6] = [0.73, 1.91, 0.31, 2.57, -0.67, 3.4];
    const POINTS: [f64; 12] =
        [0.07, 0.19, 0.43, 0.81, 1.27, 1.93, 2.71, -0.11, -0.53, -1.17, -2.3, 4.9];
    let mut checked = 0;
    for round in 0..4 {
        let mut env: BTreeMap<String, f64> = names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), SAMPLES[(i + round) % SAMPLES.len()] + 0.013 * round as f64))
            .collect();
        for point in POINTS {
            env.insert(x.to_owned(), point);
            if let Some(region) = &region
                && !eval_f64(region, &Values(&env)).is_ok_and(|v| v > 1e-9)
            {
                continue;
            }
            let values: Vec<f64> =
                exprs.iter().map(|e| eval_f64(e, &Values(&env)).unwrap_or(f64::NAN)).collect();
            if values.iter().any(|v| !v.is_finite() || v.abs() > 1e8) {
                continue;
            }
            for (name, v) in [Y, P, Q].into_iter().zip(&values) {
                env.insert(name.to_owned(), *v);
            }
            let parts: Vec<f64> =
                terms.iter().map(|e| eval_f64(e, &Values(&env)).unwrap_or(f64::NAN)).collect();
            if parts.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let residual: f64 = parts.iter().sum();
            let scale: f64 = 1.0 + parts.iter().chain(&values).map(|v| v.abs()).fold(0.0, f64::max);
            if residual.abs() > 1e-6 * scale {
                return Ok(false);
            }
            checked += 1;
        }
    }
    Ok(checked >= 3)
}

// ---- Svaret -----------------------------------------------------------------------------------

fn constant_names(taken: &BTreeSet<String>) -> Vec<Node> {
    (1..).map(|i| format!("C_{i}")).filter(|n| !taken.contains(n)).take(2).map(Node::Sym).collect()
}

fn answer(branches: Vec<Branch>, names: &OdeNames) -> Result<Expr> {
    let mut out = Vec::with_capacity(branches.len());
    for b in branches {
        let value = convert::to_expr(&b.value)?;
        let equation = Expr::equation(Expr::symbol(names.dependent.clone()), value);
        out.push(match b.nonnegative {
            Some(n) if n.has_symbols() => {
                let condition = Expr::relation(RelOp::Ge, convert::to_expr(&n)?, Expr::int(0));
                Expr::call(WHEN, vec![equation, condition])
            }
            _ => equation,
        });
    }
    Ok(if out.len() == 1 { out.remove(0) } else { Expr::List(out) })
}

const UNVERIFIED: &str = "Fant ingen løsning som lot seg kontrollere. Prøv NLøsODE.";

fn verified(equation: &Node, branches: &[Branch], names: &OdeNames) -> Result<()> {
    for b in branches {
        if b.value == Node::Undefined || !satisfies(equation, b, &names.independent, names.order)? {
            return unsupported(UNVERIFIED);
        }
    }
    Ok(())
}

pub(crate) fn solve(args: &[Expr]) -> Result<Expr> {
    // Betingelser kan stå i en liste.
    let mut flat = Vec::new();
    for (i, a) in args.iter().enumerate() {
        match a {
            Expr::List(items) if i > 0 => flat.extend(items.iter().cloned()),
            other => flat.push(other.clone()),
        }
    }
    let names = ode_names(&flat)?;
    let x = names.independent.as_str();
    let (lhs, rhs) = as_equation(&flat[0])?;
    let equation = simplify(&node::sub(
        convert::from_expr(&lower(&lhs, &names)?)?,
        convert::from_expr(&lower(&rhs, &names)?)?,
    ))?;
    let conditions: Vec<Condition> = flat[1..]
        .iter()
        .filter(|a| !matches!(a, Expr::Symbol(_)))
        .map(|a| condition(a, &names))
        .collect::<Result<_>>()?;
    let mut taken = equation.symbols();
    for c in &conditions {
        taken.extend(c.at.symbols());
        taken.extend(c.value.symbols());
    }
    let constants = constant_names(&taken);
    let top = if names.order == 1 { P } else { Q };
    let leading = d(&equation, top)?;
    if leading.depends_on(top) || leading.is_zero() {
        return unsupported("Likningen må være av første grad i den høyeste deriverte.");
    }
    let rest = simplify(&equation.subs(top, &node::n(0)))?;
    if rest == Node::Undefined {
        return unsupported(UNVERIFIED);
    }
    if names.order == 1 {
        let quotient = node::neg(node::div(rest.clone(), leading.clone()));
        let r = simplify(&quotient)?;
        if r == Node::Undefined {
            return Err(CasError::Undefined);
        }
        let shape = first_order(&r, x)?;
        // `y y' = y`: divisjonen med koeffisienten til `y'` kan ha tatt bort `y = 0`.
        let zero = node::n(0);
        let divided_away = leading.depends_on(Y)
            && !simplify::is_zero(&r.subs(Y, &zero))
            && [&leading, &rest].iter().all(|f| simplify::is_zero(&f.subs(Y, &zero)));
        return match conditions.as_slice() {
            [] => {
                let mut branches = shape.general(&constants[0]);
                branches.extend(shape.lost().into_iter().map(Branch::plain));
                if divided_away {
                    branches.push(Branch::plain(node::n(0)));
                }
                verified(&equation, &branches, &names)?;
                answer(branches, &names)
            }
            [c] => {
                if divided_away && vanishes(&c.value) == Some(true) {
                    return invalid("Startverdien y = 0 gir ingen entydig løsning.");
                }
                let branch = shape.through(x, &c.at, &c.value)?;
                let branch = Branch { value: tidy(&branch.value)?, ..branch };
                verified(&equation, std::slice::from_ref(&branch), &names)?;
                meets(&branch.value, x, &conditions)?;
                answer(vec![branch], &names)
            }
            _ => invalid("En likning av første orden trenger bare én betingelse."),
        };
    }
    let slope = d(&equation, P)?;
    let level = d(&equation, Y)?;
    for k in [&leading, &slope, &level] {
        if [x, Y, P, Q].iter().any(|v| k.depends_on(v)) {
            return unsupported(
                "Likninger av andre orden støttes bare når de er lineære med konstante \
                 koeffisienter. Prøv NLøsODE.",
            );
        }
    }
    let over = |n: Node| simplify(&node::div(n, leading.clone()));
    let free = simplify(&equation.subs(Q, &node::n(0)).subs(P, &node::n(0)).subs(Y, &node::n(0)))?;
    // Likningen må virkelig være lineær: ingen ledd må være igjen utover de fire.
    let rebuilt = node::add(vec![
        node::mul(vec![leading.clone(), node::sym(Q)]),
        node::mul(vec![slope.clone(), node::sym(P)]),
        node::mul(vec![level.clone(), node::sym(Y)]),
        free.clone(),
    ]);
    if free == Node::Undefined || !simplify::is_zero(&node::sub(equation.clone(), rebuilt)) {
        return unsupported("Likningen må være lineær.");
    }
    let solution = second_order(&over(slope)?, &over(level)?, &over(node::neg(free))?, x)?;
    let value = if conditions.is_empty() {
        solution.general(&constants[0], &constants[1])
    } else {
        solution.through(x, &conditions)?
    };
    let branch = Branch::plain(tidy(&value)?);
    verified(&equation, std::slice::from_ref(&branch), &names)?;
    meets(&branch.value, x, &conditions)?;
    answer(vec![branch], &names)
}

/// Kontroller betingelsene numerisk når de er rene tall.
fn meets(y: &Node, x: &str, conditions: &[Condition]) -> Result<()> {
    for c in conditions {
        let f = if c.order == 0 { y.clone() } else { d(y, x)? };
        let found = at(&f, x, &c.at)?;
        let gap = node::sub(found, c.value.clone());
        if gap.has_symbols() {
            continue;
        }
        let scale = numeric::value(&c.value).map_or(1.0, |v| 1.0 + v.abs());
        if !numeric::value(&gap).is_some_and(|g| g.abs() <= 1e-7 * scale) {
            return unsupported(UNVERIFIED);
        }
    }
    Ok(())
}
