//! Summer i kanonisk form.

use super::*;

/// Sum i kanonisk form.
pub(crate) fn add(terms: Vec<Node>) -> Node {
    let mut flat = Vec::with_capacity(terms.len());
    let mut stack: Vec<Node> = terms.into_iter().rev().collect();
    while let Some(t) = stack.pop() {
        match t {
            Node::Add(inner) => stack.extend(inner.into_iter().rev()),
            Node::Undefined => return Node::Undefined,
            other => flat.push(other),
        }
    }
    let mut infinity: Option<bool> = None;
    let mut map: BTreeMap<Node, BigRational> = BTreeMap::new();
    for t in flat {
        let (c, rest) = split_coeff(&t);
        if rest == inf() {
            let positive = c.is_positive();
            if infinity.is_some_and(|p| p != positive) {
                return Node::Undefined;
            }
            infinity = Some(positive);
            continue;
        }
        *map.entry(rest).or_insert_with(BigRational::zero) += c;
    }
    // Ledd som inneholder ∞ uten å være `c·∞` (`x·∞`), har ukjent verdi og kan ikke nulle
    // hverandre ut eller slukes av `∞`.
    if map.iter().any(|(r, c)| c.is_zero() && has_infinity(r)) {
        return Node::Undefined;
    }
    if let Some(positive) = infinity {
        let big = if positive { inf() } else { Node::Mul(vec![n(-1), inf()]) };
        map.retain(|r, _| has_infinity(r));
        if map.is_empty() {
            return big;
        }
        map.insert(inf(), int(if positive { 1 } else { -1 }));
    }
    let mut out: Vec<Node> =
        map.into_iter().filter(|(_, c)| !c.is_zero()).map(|(r, c)| make_term(c, r)).collect();
    match out.len() {
        // Ingen ledd gir 0, ett ledd gir leddet selv.
        0 | 1 => out.pop().unwrap_or_else(|| n(0)),
        _ => {
            out.sort();
            Node::Add(out)
        }
    }
}
