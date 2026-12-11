//! Bestemt integral av et uttrykk med `abs(...)`: intervallet deles ved nullpunktene til det som
//! står inni, og hver del integreres eksakt med riktig fortegn.

use super::*;

/// Alle `abs(g)` der `g` avhenger av `x`. `None` når de er nøstet i hverandre.
fn collect(f: &Node, x: &str, out: &mut Vec<Node>) -> Option<()> {
    if let Node::Func(name, args) = f
        && name == "abs"
        && let [g] = args.as_slice()
        && g.depends_on(x)
    {
        if g.any(&|n| matches!(n, Node::Func(m, _) if m == "abs")) {
            return None;
        }
        if !out.contains(g) {
            out.push(g.clone());
        }
        return Some(());
    }
    f.children().into_iter().try_for_each(|c| collect(c, x, out))
}

fn without_abs(f: &Node, signs: &[(Node, bool)]) -> Node {
    if let Node::Func(name, args) = f
        && name == "abs"
        && let [g] = args.as_slice()
        && let Some((_, positive)) = signs.iter().find(|(h, _)| h == g)
    {
        return if *positive { g.clone() } else { node::neg(g.clone()) };
    }
    f.map(&mut |c| without_abs(c, signs))
}

/// Nullpunktene til `g` i `(low, high)` som eksakte verdier. `None` når de ikke alle er kjent.
fn exact_zeros(g: &Node, x: &str, low: f64, high: f64) -> Option<Vec<(f64, Node)>> {
    let fun = Fun::new(g, x).ok()?;
    let roots = solve::zeros(g, x, Domain::Real, 0).ok()?;
    if roots.all {
        return None;
    }
    let mut known: Vec<(f64, Node)> = Vec::new();
    for root in &roots.list {
        let members = match &root.param {
            None => vec![root.value.clone()],
            Some(p) => {
                let at = |k: i64| numeric::value(&root.value.subs(p, &node::n(k)));
                let step = at(1)? - at(0)?;
                if !step.is_finite() || step.abs() < 1e-9 || (high - low) / step.abs() > 150.0 {
                    return None;
                }
                let (k1, k2) = ((low - at(0)?) / step, (high - at(0)?) / step);
                let first = k1.min(k2).floor() as i64 - 1;
                let last = k1.max(k2).ceil() as i64 + 1;
                (first..=last).map(|k| root.value.subs(p, &node::n(k))).collect()
            }
        };
        for value in members {
            let Some(v) = numeric::value(&value) else { continue };
            // Falske løsninger fra omforminger og punkter utenfor definisjonsmengden er ikke nullpunkt.
            if fun.at(v).abs() < 1e-9 && !known.iter().any(|(k, _)| (k - v).abs() < 1e-9) {
                known.push((v, simplify(&value).ok()?));
            }
        }
    }
    // Hvert nullpunkt funnet numerisk må være kjent eksakt, ellers kan et fortegnsskifte gå tapt.
    let numeric_roots = numeric::roots_in(&|t| fun.at(t), low, high);
    let missing = numeric_roots.iter().any(|r| !known.iter().any(|(k, _)| (k - r).abs() < 1e-6));
    if missing {
        return None;
    }
    known.retain(|(v, _)| *v > low + 1e-9 && *v < high - 1e-9);
    Some(known)
}

/// Det eksakte svaret, eller `None` når intervallet ikke lar seg dele eksakt.
pub(super) fn split(
    f: &Node,
    conditions: &[Constraint],
    x: &str,
    a: &Node,
    b: &Node,
) -> Option<Node> {
    let mut args = Vec::new();
    collect(f, x, &mut args)?;
    if args.is_empty() {
        return None;
    }
    let (low, high) = (numeric::value(a)?, numeric::value(b)?);
    if !low.is_finite() || !high.is_finite() {
        return None;
    }
    if low > high {
        let flipped = split(f, conditions, x, b, a)?;
        return simplify(&node::neg(flipped)).ok();
    }
    let mut cuts: Vec<(f64, Node)> = vec![(low, a.clone())];
    let mut inner: Vec<(f64, Node)> = Vec::new();
    for g in &args {
        for z in exact_zeros(g, x, low, high)? {
            if !inner.iter().any(|(k, _)| (k - z.0).abs() < 1e-9) {
                inner.push(z);
            }
        }
    }
    inner.sort_by(|p, q| p.0.total_cmp(&q.0));
    cuts.extend(inner);
    cuts.push((high, b.clone()));
    let mut parts = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let middle = f64::midpoint(from.0, to.0);
        let mut signs = Vec::new();
        for g in &args {
            let value = Fun::new(g, x).ok()?.at(middle);
            if !value.is_finite() || value.abs() < 1e-12 {
                return None;
            }
            signs.push((g.clone(), value > 0.0));
        }
        let piece = simplify(&without_abs(f, &signs)).ok()?;
        // Et abs som forenklingen har satt inn igjen, stoler vi ikke på.
        let mut left = Vec::new();
        collect(&piece, x, &mut left)?;
        if !left.is_empty() {
            return None;
        }
        let (value, exact) = definite(&piece, conditions, x, &from.1, &to.1).ok()?;
        if !exact {
            return None;
        }
        parts.push(value);
    }
    simplify(&node::add(parts)).ok()
}

/// Ubestemt integral av et uttrykk med `abs(g)`, slik man gjør det for hånd: del etter fortegnet
/// til `g` og velg konstantene så bitene møtes i nullpunktet. Antideriverten er kontinuerlig, så
/// den kan settes inn med grenser over knekkpunktet.
///
/// - `None`: ikke et tilfelle vi tar (ingen `abs`, flere ulike `abs`, nøstet).
/// - `Some(Err)`: knekkpunktene lar seg ikke gi som én eksakt formel (egen melding).
/// - Uten fortegnsskifte byttes `abs(g)` ut med `±g`. Med ett skifte i `z` er svaret
///   `abs(g)/g * (U(x) - U(z))` der `U` er en antiderivert av integranden med `abs(g)` byttet
///   med `g`; det er kontinuerlig fordi `U(x) - U(z)` er null i `z`.
pub(super) fn indefinite(f: &Node, x: &str) -> Option<Result<Node>> {
    let mut args = Vec::new();
    collect(f, x, &mut args)?;
    let [g] = args.as_slice() else { return None };
    let refused = || Some(unsupported(msg!("cas.absNoClosedForm")));
    let Ok(fun) = Fun::new(g, x) else { return None };
    let Ok(roots) = solve::zeros(g, x, Domain::Real, 0) else { return refused() };
    if roots.all {
        return None;
    }
    let mut known: Vec<(f64, Node)> = Vec::new();
    for root in &roots.list {
        if root.param.is_some() || !root.exact {
            return refused();
        }
        let Some(v) = numeric::value(&root.value) else { return refused() };
        if fun.at(v).abs() < 1e-9 && !known.iter().any(|(k, _)| (k - v).abs() < 1e-9) {
            let Ok(value) = simplify(&root.value) else { return refused() };
            known.push((v, value));
        }
    }
    // Hvert nullpunkt funnet numerisk må være kjent eksakt, ellers kan et fortegnsskifte gå tapt.
    let found = numeric::roots_global(&|t| fun.at(t));
    if found.iter().any(|r| !known.iter().any(|(k, _)| (k - r).abs() < 1e-6)) {
        return refused();
    }
    known.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut samples = vec![known.first().map_or(0.0, |k| k.0 - 1.0)];
    samples.extend(known.windows(2).map(|w| f64::midpoint(w[0].0, w[1].0)));
    if let Some(last) = known.last() {
        samples.push(last.0 + 1.0);
    }
    let mut signs = Vec::new();
    for s in samples {
        let v = fun.at(s);
        if !v.is_finite() || v.abs() < 1e-12 {
            return None;
        }
        signs.push(v > 0.0);
    }
    let changes: Vec<usize> = (0..signs.len() - 1).filter(|&i| signs[i] != signs[i + 1]).collect();
    let positive = |p: bool| without_abs(f, &[(g.clone(), p)]);
    match changes.as_slice() {
        [] => {
            let piece = simplify(&positive(signs[0])).ok()?;
            Some(attempt(&piece, x, 0).ok_or(CasError::CannotIntegrate))
        }
        [i] => {
            let z = &known[*i].1;
            let u = simplify(&positive(true)).ok()?;
            let down = simplify(&positive(false)).ok()?;
            if simplify(&node::add(vec![u.clone(), down])).ok()? != node::n(0) {
                return None;
            }
            let big = attempt(&u, x, 0)?;
            let shifted = node::sub(big.clone(), big.subs(x, z));
            // Pen form når `U(x) - U(z)` går opp i `x - z`: `±abs(x - z) * kvotient`.
            let offset = node::sub(node::sym(x), z.clone());
            let quotient = node::mul(vec![shifted.clone(), node::pow(offset.clone(), node::n(-1))]);
            if let Ok(q) = simplify(&quotient)
                && !q.any(&|n| {
                    matches!(n, Node::Pow(b, e) if b.depends_on(x)
                        && matches!(&**e, Node::Num(k) if k.is_negative()))
                })
            {
                let sign = node::n(if signs[i + 1] { 1 } else { -1 });
                return Some(simplify(&node::mul(vec![sign, func1("abs", offset), q])));
            }
            let value = node::mul(vec![
                func1("abs", g.clone()),
                shifted,
                node::pow(g.clone(), node::n(-1)),
            ]);
            Some(simplify(&value))
        }
        _ => refused(),
    }
}
