//! Navnene i et symbolsk uttrykk: hvem det bygger på, og hva som mangler.

use super::*;

/// Navnene i et symbolsk uttrykk.
#[derive(Default)]
pub(crate) struct Scan {
    /// Objektene uttrykket avhenger av.
    pub parents: BTreeSet<ObjectId>,
    /// Udefinerte navn som kan bli glidere.
    pub missing: BTreeSet<String>,
    /// Et udefinert navn som må være et objekt fra før.
    pub unknown: Option<GeoError>,
}

pub(crate) fn scan(state: &State, expr: &Expr) -> Scan {
    let mut out = Scan::default();
    let bound = match expr {
        Expr::Equation { .. } | Expr::Relation { .. } => {
            Names::from(["x".to_owned(), "y".to_owned()])
        }
        _ => Names::new(),
    };
    scan_into(state, expr, &bound, true, &mut out);
    out
}

fn scan_into(state: &State, expr: &Expr, bound: &Names, sliders: bool, out: &mut Scan) {
    let lookup = StateLookup(state);
    let object = |name: &str| {
        state.by_name(name).ok().or_else(|| primed(name).and_then(|(b, _)| state.by_name(b).ok()))
    };
    match expr {
        Expr::Symbol(name) if !bound.contains(name) => match object(name) {
            Some(o) => {
                out.parents.insert(o.id);
            }
            None if expression::COORDINATES.contains(&name.as_str()) => {}
            None if crate::sheet::cell_name(name).is_some() => {}
            None if primed(name).is_some() => {
                out.unknown.get_or_insert(GeoError::UnknownName(name.clone()));
            }
            None if sliders => {
                out.missing.insert(name.clone());
            }
            None => {}
        },
        Expr::Call { args, .. } if expr.as_options().is_some() => {
            for a in args {
                scan_into(state, a, bound, sliders, out);
            }
        }
        Expr::Call { name, args } => {
            match reading(name, args, &lookup) {
                Some(Reading::Series(kind)) => {
                    let flat = series_flat(kind, args);
                    let args: &[Expr] = &flat;
                    if let Some((var, body)) = series_body(args) {
                        let mut inner = bound.clone();
                        inner.insert(var);
                        scan_into(state, &body, &inner, sliders, out);
                        for a in &args[2..] {
                            scan_into(state, a, bound, sliders, out);
                        }
                        return;
                    }
                }
                Some(Reading::Regression(fit::Command::Fit(fit::Model::Custom))) => {
                    // Navnene i en egen modell er variabelen og konstantene, ikke objekter.
                    if let Ok((data, model)) = fit::custom_parts(args) {
                        for a in data {
                            scan_known(state, a, bound, out);
                        }
                        let mut inner = bound.clone();
                        inner.extend(model.free_symbols());
                        scan_into(state, model, &inner, false, out);
                    }
                    return;
                }
                Some(Reading::Regression(_)) => {
                    for a in args {
                        scan_known(state, a, bound, out);
                    }
                    return;
                }
                Some(Reading::List(op)) => {
                    for (i, a) in args.iter().enumerate() {
                        match i {
                            1 if op == lists::Op::Filter => {
                                let mut inner = bound.clone();
                                inner.extend(lists::bound_in_filter(args, &lookup));
                                scan_into(state, a, &inner, false, out);
                            }
                            2 if op == lists::Op::Filter => {}
                            _ => scan_known(state, a, bound, out),
                        }
                    }
                    return;
                }
                Some(Reading::Command(_)) | None => {}
            }
            // Også en sum uten brukbar løpevariabel leses som CAS-kommandoen.
            if let Some(kind) = family(name) {
                let variables = command_variables(kind, &command_view(kind, args), &lookup);
                let mut inner = bound.clone();
                inner.extend(variables);
                // Ukjente i likninger er parametre i svaret, ikke glidere.
                let mut own = sliders && !matches!(kind, Family::Solve | Family::NumericSolve);
                // Med betingelser er løsningen en kurve, og parametrene glidere.
                if kind == Family::Ode {
                    own &= args.iter().skip(1).any(|a| !matches!(a, Expr::Symbol(_)));
                }
                if let Some(Expr::Symbol(s)) = args.first()
                    && kind != Family::Rewrite
                    && !inner.contains(s)
                    && object(s).is_none()
                {
                    out.unknown.get_or_insert(GeoError::UnknownName(s.clone()));
                    return;
                }
                for a in args {
                    scan_into(state, a, &inner, own, out);
                }
                return;
            }
            // `y(0)` og `y'(0)` hører til likningen.
            if bound.contains(name) {
                for a in args {
                    scan_into(state, a, bound, sliders, out);
                }
                return;
            }
            if !is_builtin_function(name) && !expression::is_hook(name) {
                match object(name) {
                    Some(o) => {
                        out.parents.insert(o.id);
                    }
                    None => {
                        out.unknown.get_or_insert(GeoError::UnknownFunction(name.clone()));
                    }
                }
            }
            for a in args {
                scan_into(state, a, bound, sliders, out);
            }
        }
        Expr::Assign { params, pieces, .. } => {
            let mut inner = bound.clone();
            inner.extend(params.iter().flatten().cloned());
            for piece in pieces {
                scan_into(state, &piece.value, &inner, sliders, out);
                if let Some(condition) = &piece.condition {
                    scan_into(state, condition, &inner, sliders, out);
                }
            }
        }
        other => {
            for child in other.children() {
                scan_into(state, child, bound, sliders, out);
            }
        }
    }
}

/// Et argument der alle navn må finnes fra før.
fn scan_known(state: &State, expr: &Expr, bound: &Names, out: &mut Scan) {
    match expr {
        Expr::Symbol(name) if !bound.contains(name) && state.by_name(name).is_err() => {
            if !expression::COORDINATES.contains(&name.as_str()) {
                out.unknown.get_or_insert(GeoError::UnknownName(name.clone()));
            }
        }
        other => scan_into(state, other, bound, false, out),
    }
}
