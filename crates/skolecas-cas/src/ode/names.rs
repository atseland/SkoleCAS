//! Argumentene: hvilken funksjon som er ukjent, ordenen og betingelsene.

use super::*;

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
pub(super) fn as_equation(e: &Expr) -> Result<(Expr, Expr)> {
    match e {
        Expr::Equation { lhs, rhs } => Ok(((**lhs).clone(), (**rhs).clone())),
        Expr::Assign { name, params, pieces } => {
            let head = match params {
                Some(p) => {
                    Expr::call(name.clone(), p.iter().map(|s| Expr::symbol(s.clone())).collect())
                }
                None => Expr::symbol(name.clone()),
            };
            Ok((
                head,
                skolecas_expr::Piece::only(name, pieces)
                    .map_err(CasError::Unsupported)?
                    .value
                    .clone(),
            ))
        }
        _ => invalid(msg!("cas.ode.form")),
    }
}

/// Finn den ukjente funksjonen, variabelen og ordenen. Argumentene er likningen og deretter
/// betingelser; et navn alene blant dem oppgir variabelen.
pub fn ode_names(args: &[Expr]) -> Result<OdeNames> {
    let Some(first) = args.first() else {
        return invalid(msg!("cas.ode.form"));
    };
    let (lhs, rhs) = as_equation(first)?;
    let mut found = BTreeMap::new();
    let mut arguments = BTreeSet::new();
    find_derivatives(&lhs, &mut found, &mut arguments);
    find_derivatives(&rhs, &mut found, &mut arguments);
    let mut found = found.into_iter();
    let Some((dependent, order)) = found.next() else {
        return invalid(msg!("cas.ode.noDerivative"));
    };
    if found.next().is_some() {
        return unsupported(msg!("cas.ode.systems"));
    }
    if order > 2 {
        return unsupported(msg!("cas.ode.order"));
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
        return invalid(msg!("cas.ode.ownVariable"));
    }
    Ok(OdeNames { dependent, independent, order })
}

/// Bytt `y`, `y'` og `y''` (også skrevet `y(x)`, `y'(x)`) med plassholderne.
pub(super) fn lower(e: &Expr, names: &OdeNames) -> Result<Expr> {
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
                    return invalid(msg!(
                        "cas.ode.unknownForm",
                        y = &names.dependent,
                        x = &names.independent
                    ));
                }
            },
            None => Expr::call(name.clone(), args.iter().map(go).collect::<Result<_>>()?),
        },
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)?),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs)?, go(rhs)?),
        Expr::Number(_) | Expr::Constant(_) => e.clone(),
        _ => return invalid(msg!("cas.ode.plain")),
    })
}

/// En betingelse `y(at) = value` (`order` 0) eller `y'(at) = value` (`order` 1).
#[derive(Debug, Clone)]
pub(super) struct Condition {
    pub(super) order: u32,
    pub(super) at: Node,
    pub(super) value: Node,
}

pub(super) fn condition(e: &Expr, names: &OdeNames) -> Result<Condition> {
    let build = |order: u32, at: &Expr, value: &Expr| -> Result<Condition> {
        let at = simplify(&convert::from_expr(at)?)?;
        let value = simplify(&convert::from_expr(value)?)?;
        if order >= names.order {
            return invalid(msg!("cas.ode.conditionOrder"));
        }
        for n in [&at, &value] {
            if n.depends_on(&names.independent) || n.depends_on(&names.dependent) {
                return invalid(msg!("cas.ode.conditionForm"));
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
            _ => invalid(msg!("cas.ode.conditionForm")),
        },
        _ => invalid(msg!("cas.ode.conditionForm")),
    }
}
