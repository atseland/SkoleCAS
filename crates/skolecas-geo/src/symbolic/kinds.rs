//! Typen et symbolsk objekt får, og svaret det regnes ut til.

use super::*;

/// Typen et symbolsk uttrykk får. Den følger av oppbygningen, så den ikke skifter med verdiene.
fn kind_of(state: &State, expr: &Expr) -> ObjectKind {
    // `z = f'(y) + x` er en flate på samme måte som uten `'`.
    if let Some(kind) = crate::space::shaped_kind(state, expr) {
        return kind;
    }
    match expr {
        Expr::Assign { params: Some(_), .. } => ObjectKind::Function,
        Expr::List(_) => ObjectKind::List,
        Expr::Tuple(v) if v.len() == 2 => ObjectKind::Point,
        Expr::Equation { .. } if expression::is_linear_equation(expr) => ObjectKind::Line,
        Expr::Equation { .. } if crate::conic::is_conic_equation(expr) => ObjectKind::Conic,
        Expr::Equation { .. } => ObjectKind::Equation,
        Expr::Relation { .. } => ObjectKind::Inequality,
        e if fit::model_of(e).is_some() => ObjectKind::Function,
        Expr::Call { name, args } => match (series(name, args), family(name)) {
            (Some(Series::Sequence), _) => ObjectKind::List,
            // Den generelle løsningen vises som en liste med likninger.
            (None, Some(Family::Ode)) => ObjectKind::List,
            (None, Some(Family::Solve | Family::NumericSolve | Family::Analysis)) => {
                ObjectKind::List
            }
            (None, Some(Family::Tangent)) => ObjectKind::Line,
            _ => ObjectKind::Number,
        },
        Expr::Unary { op: UnaryOp::Degree, .. } => ObjectKind::Angle,
        _ => ObjectKind::Number,
    }
}

/// Typesjekken av en symbolsk definisjon.
pub(crate) fn check(state: &State, expr: &Expr) -> Result<expression::Checked, GeoError> {
    let found = scan(state, expr);
    if let Some(e) = found.unknown {
        return Err(e);
    }
    if let Some(name) = found.missing.into_iter().next() {
        return Err(GeoError::UnknownName(name));
    }
    let kind = lists::static_kind(state, expr).unwrap_or_else(|| kind_of(state, expr));
    if let Expr::Assign { params: Some(_), pieces, .. } = expr
        && pieces.iter().any(|p| crate::matrices::is_matrix_valued(&p.value, &StateLookup(state)))
    {
        return Err(GeoError::InvalidDefinition(msg!("geo.matrixFunction")));
    }
    let kind = if crate::matrices::is_matrix_valued(expr, &StateLookup(state)) {
        ObjectKind::Matrix
    } else {
        kind
    };
    Ok(expression::Checked { kind, parents: found.parents.into_iter().collect() })
}

/// Svaret på en symbolsk definisjon, regnet ut mot gjeldende verdier.
pub(crate) fn derive(state: &State, definition: &Definition) -> Option<Result<Expr, Message>> {
    let Definition::Expression(expr) = definition else { return None };
    let lookup = StateLookup(state);
    contains(expr, &lookup).then(|| {
        let result = if !state.degrees {
            evaluate(expr, &lookup)
        } else {
            evaluate(&angles::radian_form(expr), &lookup)
                .map(|r| angles::read_back(true, &with_functions(expr, &lookup), &r))
        };
        // Objektet er en liste med løsninger når det ikke er en funksjon.
        if is_ode(expr, &lookup) {
            return result.map(|r| match r {
                Expr::List(_) => r,
                other => Expr::List(vec![other]),
            });
        }
        result
    })
}

/// Variabelen en inntasting uten funksjonshode skal være en funksjon av, hvis svaret er en
/// funksjon: `Deriver(f)` blir `g(x) = Deriver(f)`. `sliders` er navnene som blir glidere.
pub(crate) fn result_parameter(
    state: &State,
    expr: &Expr,
    sliders: &BTreeSet<String>,
) -> Result<Option<String>, GeoError> {
    // En regresjon er en funksjon av x.
    if fit::model_of(expr).is_some() {
        return Ok(Some("x".to_owned()));
    }
    if lists::static_kind(state, expr).is_some_and(|k| k != ObjectKind::Number) {
        return Ok(None);
    }
    if crate::matrices::is_matrix_valued(expr, &StateLookup(state)) {
        return Ok(None);
    }
    // En løsning uten frie konstanter er en funksjon og kan tegnes.
    if let Expr::Call { name, args } = expr
        && is_ode(expr, &StateLookup(state))
    {
        debug_assert!(family(name) == Some(Family::Ode));
        let result = evaluate(expr, &StateLookup(state)).map_err(GeoError::Symbolic)?;
        let names = cas::ode_names(args).map_err(|e| GeoError::Symbolic(e.message()))?;
        let known =
            |s: &String| *s == names.independent || sliders.contains(s) || state.by_name(s).is_ok();
        let single = matches!(&result, Expr::Equation { rhs, .. }
            if rhs.free_symbols().iter().all(known));
        return Ok(single.then_some(names.independent));
    }
    if kind_of(state, expr) != ObjectKind::Number {
        return Ok(None);
    }
    let lookup = StateLookup(state);
    let result = evaluate(expr, &lookup).map_err(GeoError::Symbolic)?;
    let unbound = |s: &String| state.by_name(s).is_err() && !sliders.contains(s);
    if matches!(result, Expr::List(_) | Expr::Equation { .. } | Expr::Relation { .. }) {
        return Ok(None);
    }
    if let Expr::Call { name, args } = expr {
        let kind = family(name);
        let indefinite = kind == Some(Family::Integral) && args.len() <= 2;
        if kind == Some(Family::Derivative) || indefinite {
            let explicit = args.get(1).and_then(|a| match a {
                Expr::Symbol(s) => Some(s.clone()),
                _ => None,
            });
            let own = match args.first() {
                Some(Expr::Symbol(f)) => match lookup.binding(f) {
                    Some(Binding::Function { mut params, .. }) if params.len() == 1 => {
                        Some(params.remove(0))
                    }
                    _ => derived_function(f, &lookup).map(|(mut p, ..)| p.remove(0)),
                },
                _ => None,
            };
            let free = result.free_symbols();
            let left = free.iter().find(|s| unbound(s)).cloned();
            return Ok(Some(explicit.or(own).or(left).unwrap_or_else(|| "x".to_owned())));
        }
    }
    let free: Vec<String> = result.free_symbols().into_iter().filter(unbound).collect();
    Ok(if free.iter().any(|s| s == "x") { Some("x".to_owned()) } else { free.into_iter().next() })
}

/// Navnet `f'` for den deriverte av en navngitt funksjon.
pub(crate) fn derivative_name(expr: &Expr) -> Option<String> {
    let Expr::Call { name, args } = expr else { return None };
    match (family(name), args.first()) {
        (Some(Family::Derivative), Some(Expr::Symbol(f))) => Some(format!("{f}'")),
        _ => None,
    }
}

/// Skal en geometrikommando som ikke passer argumentene, overlates til den symbolske motoren?
/// `Tangent(a, f)` og `Nullpunkt(x^2 - 1)` er symbolske; `Tangent(A, B)` er en feil.
pub(crate) fn takes_over(state: &State, name: &str, args: &[Expr]) -> bool {
    debug_assert!(is_geo_command(name));
    family(name).is_some()
        && args.iter().any(|a| match a {
            Expr::Symbol(s) => state.by_name(s).is_ok_and(|o| o.kind == ObjectKind::Function),
            _ => true,
        })
}
