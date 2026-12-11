//! Kontroll av løsningene og svaret som gis.

use super::*;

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
            let scale: f64 =
                1.0 + parts.iter().chain(&values).map(num_traits::Signed::abs).fold(0.0, f64::max);
            if residual.abs() > 1e-6 * scale {
                return Ok(false);
            }
            checked += 1;
        }
    }
    Ok(checked >= 3)
}

pub(super) fn constant_names(taken: &BTreeSet<String>) -> Vec<Node> {
    (1..).map(|i| format!("C_{i}")).filter(|n| !taken.contains(n)).take(2).map(Node::Sym).collect()
}

pub(super) fn answer(branches: Vec<Branch>, names: &OdeNames) -> Result<Expr> {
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

pub(super) fn verified(equation: &Node, branches: &[Branch], names: &OdeNames) -> Result<()> {
    for b in branches {
        if b.value == Node::Undefined || !satisfies(equation, b, &names.independent, names.order)? {
            return unsupported(msg!("cas.ode.unverified"));
        }
    }
    Ok(())
}

/// Kontroller betingelsene numerisk når de er rene tall.
pub(super) fn meets(y: &Node, x: &str, conditions: &[Condition]) -> Result<()> {
    for c in conditions {
        let f = if c.order == 0 { y.clone() } else { d(y, x)? };
        let found = at(&f, x, &c.at)?;
        let gap = node::sub(found, c.value.clone());
        if gap.has_symbols() {
            continue;
        }
        let scale = numeric::value(&c.value).map_or(1.0, |v| 1.0 + v.abs());
        if !numeric::value(&gap).is_some_and(|g| g.abs() <= 1e-7 * scale) {
            return unsupported(msg!("cas.ode.unverified"));
        }
    }
    Ok(())
}
