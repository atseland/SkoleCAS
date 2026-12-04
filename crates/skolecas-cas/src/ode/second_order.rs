//! Lineære likninger av andre orden med konstante koeffisienter.

use super::*;
use crate::linear::linear_row;

// Ubestemte koeffisienter.

/// `coefficient · x^degree · e^(k x) · cos(w x)` (eller `sin`).
#[derive(Debug, Clone)]
pub(super) struct Term {
    coefficient: Node,
    degree: usize,
    k: Node,
    w: Node,
    sine: bool,
}

/// Høyeste grad på polynomet foran en eksponential eller svingning.
const MAX_DEGREE: usize = 8;

/// `u = slope·x + rest` med konstant stigning.
pub(super) fn linear_in(u: &Node, x: &str) -> Option<(Node, Node)> {
    let row = linear_row(u, &[x.to_owned()]).ok()??;
    let [slope, rest]: [Node; 2] = row.try_into().ok()?;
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
            Node::Pow(b, e) if !b.depends_on(x) && sign::is_positive(b) => {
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
pub(super) fn forcing(f: &Node, x: &str) -> Option<Vec<Term>> {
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

pub(super) fn particular(c: &[Node; 3], terms: &[Term], x: &str) -> Result<Node> {
    let parts: Vec<Node> = terms.iter().map(|t| particular_term(c, t, x)).collect::<Result<_>>()?;
    simplify(&node::add(parts))
}

// Første orden.
/// `y'' + a y' + b y = f(x)`: en partikulær løsning og to uavhengige løsninger av den homogene.
pub(super) struct Second {
    particular: Node,
    basis: [Node; 2],
}

pub(super) fn second_order(a: &Node, b: &Node, f: &Node, x: &str) -> Result<Second> {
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
                return unsupported(msg!("cas.ode.discriminantSign"));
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
                return unsupported(msg!("cas.ode.rightSide"));
            }
        }
    };
    Ok(Second { particular, basis })
}

impl Second {
    pub(super) fn general(&self, c1: &Node, c2: &Node) -> Node {
        node::add(vec![
            node::mul(vec![c1.clone(), self.basis[0].clone()]),
            node::mul(vec![c2.clone(), self.basis[1].clone()]),
            self.particular.clone(),
        ])
    }

    pub(super) fn through(&self, x: &str, conditions: &[Condition]) -> Result<Node> {
        let [one, two] = conditions else {
            return invalid(msg!("cas.ode.secondConditions"));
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
            return invalid(msg!("cas.ode.conditionsNotUnique"));
        }
        let c1 = simplify(&node::div(cross(&p[2], &q[1], &p[1], &q[2])?, det.clone()))?;
        let c2 = simplify(&node::div(cross(&p[0], &q[2], &p[2], &q[0])?, det))?;
        Ok(self.general(&c1, &c2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::parse;

    #[test]
    fn linear_in_needs_a_row_that_gives_the_expression_back() {
        let split = |text: &str| {
            let u = simplify(&convert::from_expr(&parse(text).unwrap()).unwrap()).unwrap();
            linear_in(&u, "x").map(|(a, b)| [a, b].map(|n| convert::to_expr(&n).unwrap()))
        };
        let expected = |a: &str, b: &str| Some([a, b].map(|t| parse(t).unwrap()));
        assert_eq!(split("2 x + 3"), expected("2", "3"));
        assert_eq!(split("k x"), expected("k", "0"));
        for text in ["x^2", "sin(x)", "floor(x)", "1/x"] {
            assert_eq!(split(text), None, "{text}");
        }
    }
}
