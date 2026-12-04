//! Likninger av første orden: formen på den generelle løsningen.

use super::*;

/// Et uttrykk som må være ikke-negativt for at grenen skal gjelde.
#[derive(Debug, Clone)]
pub(super) struct Branch {
    pub(super) value: Node,
    pub(super) nonnegative: Option<Node>,
}

impl Branch {
    pub(super) fn plain(value: Node) -> Branch {
        Branch { value, nonnegative: None }
    }
}

/// Formen på den generelle løsningen av en likning av første orden. `g` er en antiderivert av
/// den delen som bare har den uavhengige variabelen.
pub(super) enum Shape {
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
    pub(super) fn general(&self, c: &Node) -> Vec<Branch> {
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
    pub(super) fn lost(&self) -> Vec<Node> {
        match self {
            Shape::Square { r, .. } | Shape::Cube { r, .. } | Shape::Root { r, .. } => {
                vec![r.clone()]
            }
            Shape::TwoRoots { b, .. } => vec![b.clone()],
            _ => Vec::new(),
        }
    }

    /// Løsningen gjennom `(x0, y0)`.
    pub(super) fn through(&self, x: &str, x0: &Node, y0: &Node) -> Result<Branch> {
        let g0 = |g: &Node| at(g, x, x0);
        let offset = |r: &Node| simplify(&node::sub(y0.clone(), r.clone()));
        let sign =
            |u: &Node| simplify::sign(u).ok_or(CasError::Unsupported(msg!("cas.ode.initialSign")));
        Ok(match self {
            Shape::Linear { particular, homogeneous } => {
                let h = at(homogeneous, x, x0)?;
                if vanishes(&h) == Some(true) {
                    return invalid(msg!("cas.ode.conditionNotUnique"));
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
                    return invalid(msg!("cas.ode.undefinedStart"));
                }
                let c = node::sub(square(u), node::mul(vec![node::n(2), g0(g)?]));
                let mut both = self.general(&simplify(&c)?);
                both.swap_remove(usize::from(side < 0))
            }
            Shape::Root { r, g } => {
                let u = offset(r)?;
                match sign(&u)? {
                    0 => {
                        return invalid(msg!("cas.ode.equilibrium"));
                    }
                    s if s < 0 => {
                        return invalid(msg!("cas.ode.initialOutside"));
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
        _ => unsupported(msg!("cas.ode.discriminantSign")),
    }
}

fn separable(g: &Node, h: &Node, x: &str) -> Result<Shape> {
    let first = d(h, Y)?;
    if let Node::Pow(base, exponent) = h {
        // Eksponentialfunksjon e^(k y + m).
        if **base == Node::Const(Cn::E) {
            let Some((k, m)) = linear_in(exponent, Y) else {
                return unsupported(msg!("cas.ode.notSeparable"));
            };
            let g = simplify(&node::mul(vec![g.clone(), exp(m)]))?;
            return Ok(Shape::Exponential { k, g: integral(&g, x)? });
        }
        // Potens (a y + m)^n.
        if let (Some((a, m)), Some(n)) = (linear_in(base, Y), exponent.as_num()) {
            if !a.is_one() && simplify::sign(&a) != Some(1) {
                return unsupported(msg!("cas.ode.notSeparable"));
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
                return unsupported(msg!("cas.ode.notSeparable"));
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
    unsupported(msg!("cas.ode.notSeparable"))
}

pub(super) fn first_order(r: &Node, x: &str) -> Result<Shape> {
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
        None => unsupported(msg!("cas.ode.notSeparable")),
    }
}
