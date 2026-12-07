//! Forenkling og utvidelse.

use num_traits::{Signed, ToPrimitive};

use crate::error::{CasError, Result};
use crate::factor;
use crate::mpoly::{self, Gens, MPoly};
use crate::node::{self, Cn, Node};

const MAX_EXPAND_TERMS: usize = 5000;
const MAX_EXPAND_POWER: i64 = 100;

/// Full forenkling.
pub(crate) fn simplify(node: &Node) -> Result<Node> {
    let prepared = inner(node)?;
    let result = outer(&prepared)?;
    let rewritten = identities(&result);
    let result = if rewritten == result { result } else { outer(&rewritten)? };
    if result == Node::Undefined { Err(CasError::Undefined) } else { Ok(result) }
}

/// Forenkle argumentene til funksjoner og eksponenter.
fn inner(node: &Node) -> Result<Node> {
    Ok(match node {
        Node::Func(name, args) => {
            node::func(name, args.iter().map(simplify).collect::<Result<_>>()?)
        }
        Node::Pow(b, x) => {
            let x = if x.as_num().is_some() { (**x).clone() } else { simplify(x)? };
            node::pow(inner(b)?, x)
        }
        Node::Add(t) => node::add(t.iter().map(inner).collect::<Result<_>>()?),
        Node::Mul(f) => node::mul(f.iter().map(inner).collect::<Result<_>>()?),
        other => other.clone(),
    })
}

/// Har uttrykket en nevner som bør samles og forkortes?
fn has_denominator(node: &Node) -> bool {
    match node {
        Node::Pow(b, x) => {
            let negative = x.as_num().is_some_and(Signed::is_negative);
            (negative && !matches!(**b, Node::Num(_))) || has_denominator(b)
        }
        Node::Add(a) | Node::Mul(a) => a.iter().any(has_denominator),
        _ => false,
    }
}

fn outer(node: &Node) -> Result<Node> {
    if has_denominator(node) {
        return rational(node);
    }
    let constant = !node.has_symbols() && node.any(&|x| matches!(x, Node::Add(_)));
    if matches!(node, Node::Add(_)) || constant {
        return match rational(node) {
            // For store uttrykk beholdes slik de er.
            Err(CasError::TooLarge) => Ok(node.clone()),
            other => other,
        };
    }
    Ok(node.clone())
}

/// Samle til én forkortet brøk.
pub(crate) fn rational(node: &Node) -> Result<Node> {
    if !expansion_is_small(node) {
        return Err(CasError::TooLarge);
    }
    let mut gens = Gens::new(false);
    gens.seed(node);
    let rat = mpoly::to_rat(node, &mut gens)?.cancel()?.rationalize(&gens)?;
    present(&rat, &gens)
}

fn present(rat: &mpoly::Rat, gens: &Gens) -> Result<Node> {
    let numerator = rat.n.to_node(gens);
    if rat.d == MPoly::one() {
        return Ok(numerator);
    }
    // Ett ledd er ferdig faktorisert, uansett grad: `abs(x − 1)^(−199/100)` er generatoren
    // `abs(x − 1)^(1/100)` i 199. potens.
    if rat.d.0.len() == 1 {
        let denominator = rat.d.to_node(gens);
        return Ok(node::mul(vec![numerator, node::pow(denominator, node::n(-1))]));
    }
    let (unit, factors) = factor::factor_mpoly(&rat.d)?;
    let repeated = factors.iter().any(|(_, m)| *m > 1);
    let denominator = if repeated {
        let mut parts = vec![node::num(unit)];
        for (f, m) in &factors {
            parts.push(node::pow(f.to_node(gens), node::n(i64::from(*m))));
        }
        node::mul(parts)
    } else {
        rat.d.to_node(gens)
    };
    Ok(node::mul(vec![numerator, node::pow(denominator, node::n(-1))]))
}

/// Anslå antall ledd etter utmultiplisering.
fn estimate(node: &Node) -> usize {
    match node {
        Node::Add(t) => t.iter().map(estimate).fold(0, usize::saturating_add),
        Node::Mul(f) => f.iter().map(estimate).fold(1, usize::saturating_mul),
        Node::Pow(b, x) => {
            let terms = estimate(b);
            match x.as_num().filter(|r| r.is_integer()).and_then(|r| r.numer().abs().to_usize()) {
                Some(k) if terms > 1 => {
                    // Antall monomer i (t1 + … + tm)^k er binomialkoeffisienten (m+k-1 over k).
                    let mut c: usize = 1;
                    for i in 1..terms.min(50) {
                        c = c.saturating_mul(k.saturating_add(i)) / i;
                        if c > MAX_EXPAND_TERMS {
                            break;
                        }
                    }
                    c
                }
                _ => 1,
            }
        }
        _ => 1,
    }
}

fn expansion_is_small(node: &Node) -> bool {
    estimate(node) <= MAX_EXPAND_TERMS
}

/// Pytagoreiske identiteter og `sin/cos = tan`.
fn identities(node: &Node) -> Node {
    let node = node.map(&mut |c| identities(c));
    match &node {
        Node::Add(terms) => pythagoras(terms).unwrap_or(node),
        Node::Mul(factors) => tangent(factors).unwrap_or(node),
        _ => node,
    }
}

/// Finn `f(u)^k` med `k >= 2` blant faktorene i et ledd og del leddet i resten og `u`.
fn square_factor(term: &Node, name: &str) -> Vec<(Node, Node)> {
    let factors: Vec<&Node> = match term {
        Node::Mul(f) => f.iter().collect(),
        other => vec![other],
    };
    let mut out = Vec::new();
    for f in factors {
        if let Node::Pow(b, x) = f
            && let Node::Func(n, args) = &**b
            && n == name
            && args.len() == 1
            && x.as_num().is_some_and(|r| r.is_integer() && *r >= crate::arith::int(2))
        {
            let rest = node::mul(vec![term.clone(), node::pow((**b).clone(), node::n(-2))]);
            out.push((rest, args[0].clone()));
        }
    }
    out
}

fn pythagoras(terms: &[Node]) -> Option<Node> {
    let mut terms = terms.to_vec();
    let mut changed = false;
    'search: for _ in 0..20 {
        for (i, term) in terms.iter().enumerate() {
            for (rest, arg) in square_factor(term, "sin") {
                // M·sin² + M·cos² = M
                for (j, other) in terms.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let matches =
                        square_factor(other, "cos").into_iter().any(|(r, a)| r == rest && a == arg);
                    if matches {
                        replace_two(&mut terms, i, j, rest);
                        changed = true;
                        continue 'search;
                    }
                }
            }
        }
        // M − M·sin² = M·cos²
        for (name, partner) in [("sin", "cos"), ("cos", "sin")] {
            for (i, term) in terms.iter().enumerate() {
                for (rest, arg) in square_factor(term, name) {
                    let wanted = node::neg(rest.clone());
                    if let Some(j) = terms.iter().position(|t| *t == wanted) {
                        let square = node::pow(node::func1(partner, arg), node::n(2));
                        let combined = node::mul(vec![wanted, square]);
                        replace_two(&mut terms, i, j, combined);
                        changed = true;
                        continue 'search;
                    }
                }
            }
        }
        break;
    }
    changed.then(|| node::add(terms))
}

fn replace_two(terms: &mut Vec<Node>, i: usize, j: usize, new: Node) {
    terms.remove(i.max(j));
    terms.remove(i.min(j));
    terms.push(new);
}

fn tangent(factors: &[Node]) -> Option<Node> {
    for f in factors {
        let Node::Pow(b, x) = f else { continue };
        let Node::Func(name, args) = &**b else { continue };
        if name != "cos" || **x != node::n(-1) {
            continue;
        }
        let sine = Node::Func("sin".into(), args.clone());
        if factors.contains(&sine) {
            let mut rest: Vec<Node> =
                factors.iter().filter(|g| *g != f && **g != sine).cloned().collect();
            rest.push(Node::Func("tan".into(), args.clone()));
            return Some(node::mul(rest));
        }
    }
    None
}

/// Multipliser ut alle parenteser.
pub(crate) fn expand(node: &Node) -> Result<Node> {
    let terms = expanded_terms(node)?;
    let result = node::add(terms);
    if result == Node::Undefined { Err(CasError::Undefined) } else { Ok(result) }
}

fn terms_of(node: Node) -> Vec<Node> {
    match node {
        Node::Add(t) => t,
        other => vec![other],
    }
}

fn product(a: &[Node], b: &[Node]) -> Result<Vec<Node>> {
    if a.len().saturating_mul(b.len()) > MAX_EXPAND_TERMS * 4 {
        return Err(CasError::TooLarge);
    }
    let mut out = Vec::with_capacity(a.len() * b.len());
    for x in a {
        for y in b {
            out.push(node::mul(vec![x.clone(), y.clone()]));
        }
    }
    let out = terms_of(node::add(out));
    if out.len() > MAX_EXPAND_TERMS { Err(CasError::TooLarge) } else { Ok(out) }
}

fn expanded_terms(node: &Node) -> Result<Vec<Node>> {
    Ok(match node {
        Node::Add(t) => {
            let mut out = Vec::new();
            for term in t {
                out.extend(expanded_terms(term)?);
            }
            terms_of(node::add(out))
        }
        Node::Mul(f) => {
            let mut acc = vec![node::n(1)];
            for factor in f {
                let terms = expanded_terms(factor)?;
                acc = product(&acc, &terms)?;
            }
            // Produkter kan gi nye parenteser, f.eks. √(x+1)·√(x+1).
            acc
        }
        Node::Pow(b, x) => {
            let k = x.as_num().filter(|r| r.is_integer()).and_then(|r| r.numer().to_i64());
            match k {
                Some(k) if k.abs() <= MAX_EXPAND_POWER => {
                    let base = expanded_terms(b)?;
                    if base.len() == 1 {
                        return Ok(terms_of(node::pow(base[0].clone(), node::n(k))));
                    }
                    if !expansion_is_small(&node::pow(node::add(base.clone()), node::n(k.abs()))) {
                        return Err(CasError::TooLarge);
                    }
                    let mut acc = vec![node::n(1)];
                    for _ in 0..k.unsigned_abs() {
                        acc = product(&acc, &base)?;
                    }
                    if k < 0 { vec![node::pow(node::add(acc), node::n(-1))] } else { acc }
                }
                _ => {
                    let base = node::add(expanded_terms(b)?);
                    let exp = node::add(expanded_terms(x)?);
                    // (a + b)^(5/2) = (a + b)^2 · √(a + b) lar vi stå.
                    terms_of(node::pow(base, exp))
                }
            }
        }
        Node::Func(name, args) => {
            let args = args.iter().map(expand).collect::<Result<Vec<_>>>()?;
            terms_of(node::func(name, args))
        }
        other => vec![other.clone()],
    })
}

/// Er uttrykket identisk null?
pub(crate) fn is_zero(node: &Node) -> bool {
    if node.is_zero() {
        return true;
    }
    match simplify(node) {
        Ok(s) => s.is_zero() || expand(&s).and_then(|e| simplify(&e)).is_ok_and(|e| e.is_zero()),
        Err(_) => false,
    }
}

/// Tegnet til et konstant uttrykk, `None` når det ikke kan avgjøres.
pub(crate) fn sign(node: &Node) -> Option<i8> {
    if let Some(r) = node.as_num() {
        return Some(if r.is_positive() {
            1
        } else if r.is_negative() {
            -1
        } else {
            0
        });
    }
    if node.has_symbols() || node.any(&|x| matches!(x, Node::Const(Cn::I))) {
        return None;
    }
    let v = crate::numeric::value(node)?;
    if v.abs() < 1e-11 {
        return is_zero(node).then_some(0);
    }
    Some(if v > 0.0 { 1 } else { -1 })
}

/// Tegnet til et konstant uttrykk, bare når det kan stoles på: eksakte tall, bevist null, eller en
/// tallverdi der leddene ikke nuller ut hverandre. Ellers `None`. Brukes når svaret er sant eller
/// usant, der et avrundingsgjetn ikke duger.
pub(crate) fn sign_proven(node: &Node) -> Option<i8> {
    if node.as_num().is_some() {
        return sign(node);
    }
    if node.has_symbols() || node.any(&|x| matches!(x, Node::Const(Cn::I))) {
        return None;
    }
    match crate::numeric::reliable(node) {
        crate::numeric::Value::Good(v) if v != 0.0 => Some(if v > 0.0 { 1 } else { -1 }),
        _ if is_zero(node) => Some(0),
        _ => None,
    }
}
