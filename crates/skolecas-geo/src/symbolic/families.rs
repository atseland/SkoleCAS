//! Hva slags kommando et kall er, og hvilke navn den binder.

use super::*;

/// Hva en kommando gjør, så langt det har betydning for variabler og typer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Family {
    Solve,
    NumericSolve,
    Derivative,
    Integral,
    Substitute,
    /// Nullpunkter, ekstremalpunkter og vendepunkter.
    Analysis,
    Limit,
    Tangent,
    /// Forenkle, utvide, faktorisere og tilnærme.
    Rewrite,
    /// `LøsODE`: den ukjente funksjonen og variabelen settes ikke inn.
    Ode,
}

pub(super) fn family(name: &str) -> Option<Family> {
    Some(match cas::command_op(name)? {
        CasOp::Solve | CasOp::ComplexSolve => Family::Solve,
        CasOp::NumericSolve => Family::NumericSolve,
        CasOp::Derivative => Family::Derivative,
        // `Taylor(f; x, a, n)`: variabelen settes ikke inn.
        CasOp::Integral | CasOp::Taylor => Family::Integral,
        CasOp::Substitute => Family::Substitute,
        CasOp::Roots
        | CasOp::Extremum
        | CasOp::LocalMaximum
        | CasOp::LocalMinimum
        | CasOp::StationaryInflection
        | CasOp::Inflection => Family::Analysis,
        CasOp::Limit => Family::Limit,
        CasOp::Tangent => Family::Tangent,
        CasOp::Ode => Family::Ode,
        CasOp::Simplify
        | CasOp::Expand
        | CasOp::Factor
        | CasOp::Numeric
        | CasOp::PartialFractions
        | CasOp::Sum
        | CasOp::Product
        | CasOp::Factorial
        | CasOp::Determinant
        | CasOp::Inverse
        | CasOp::Transpose
        | CasOp::Rank
        | CasOp::Echelon
        | CasOp::Identity
        | CasOp::Percent
        | CasOp::GrowthFactor
        | CasOp::PercentFromFactor
        | CasOp::PercentChange
        | CasOp::ArithmeticTerm
        | CasOp::ArithmeticSum
        | CasOp::GeometricTerm
        | CasOp::GeometricSum => Family::Rewrite,
    })
}

/// Er uttrykket en løsning av en likning, `Løs(…)`, `NLøs(…)` eller `KLøs(…)`?
pub(crate) fn is_solution(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, .. }
        if matches!(family(name), Some(Family::Solve | Family::NumericSolve)))
}

pub(super) fn series(name: &str, args: &[Expr]) -> Option<Series> {
    let row = commands::find(Owner::Series, name)?;
    match row.op {
        Op::Series(Series::Sequence) if row.arity.accepts(args.len()) => Some(Series::Sequence),
        // Rekken har valgene etter semikolon: `Sum(k^2; k, 1, 10)`.
        Op::Series(series @ (Series::Sum | Series::Product))
            if commands::series_arguments(args).is_some() =>
        {
            Some(series)
        }
        _ => None,
    }
}

/// Argumentene til en rekke eller følge som flate ledd: leddet, variabelen og grensene.
pub(super) fn series_flat(kind: Series, args: &[Expr]) -> std::borrow::Cow<'_, [Expr]> {
    let flat = match kind {
        Series::Sequence => skolecas_expr::sequence::finite_arguments(args).ok(),
        _ => commands::series_arguments(args),
    };
    match flat {
        Some(flat) => std::borrow::Cow::Owned(flat),
        None => std::borrow::Cow::Borrowed(args),
    }
}

/// Løpevariabelen i en sum. `e` og `i` leses som konstanter av parseren, men er her vanlige navn.
pub(super) fn series_variable(e: &Expr) -> Option<(String, Option<Constant>)> {
    match e {
        Expr::Symbol(s) => Some((s.clone(), None)),
        Expr::Constant(c @ Constant::E) => Some(("e".to_owned(), Some(*c))),
        Expr::Constant(c @ Constant::I) => Some(("i".to_owned(), Some(*c))),
        _ => None,
    }
}

/// Løpevariabelen og leddet, der konstanten med samme navn er byttet ut med variabelen.
pub(super) fn series_body(args: &[Expr]) -> Option<(String, Expr)> {
    if args.len() < 4 {
        return None;
    }
    let (var, constant) = series_variable(&args[1])?;
    let body = match constant {
        Some(c) => rewrite(&args[0], &|e| {
            matches!(e, Expr::Constant(k) if *k == c).then(|| Expr::symbol(var.clone()))
        }),
        None => args[0].clone(),
    };
    Some((var, body))
}

/// `f''` er funksjonen `f` derivert to ganger.
pub(super) fn primed(name: &str) -> Option<(&str, u32)> {
    let base = name.trim_end_matches('\'');
    let order = name.len() - base.len();
    (order > 0 && !base.is_empty()).then_some((base, order as u32))
}

/// Definisjonen av den deriverte funksjonen `f'`, når `f` er en funksjon av én variabel og `f'`
/// ikke er definert selv.
pub(super) fn derived_function(
    name: &str,
    lookup: &dyn Lookup,
) -> Option<(Vec<String>, Expr, u32)> {
    let (base, order) = primed(name)?;
    if lookup.binding(name).is_some() {
        return None;
    }
    let binding = lookup.binding(base)?;
    match binding.single_function()? {
        (params, body) if params.len() == 1 => Some((params.to_vec(), body.clone(), order)),
        _ => None,
    }
}

/// Hva den symbolske motoren leser et kall som.
pub(super) enum Reading {
    /// En listekommando; `Sum(l)` av en liste er ikke CAS-summen.
    List(lists::Op),
    Regression(fit::Command),
    Series(Series),
    Command(Family),
}

/// Eierne spørres i rekkefølgen i [`commands::PRECEDENCE`]; den første som kjenner kallet igjen,
/// får det. Om et objekt brukeren har definert med samme navn går foran en følge eller en
/// CAS-kommando, avgjør den som spør.
pub(super) fn reading(name: &str, args: &[Expr], lookup: &dyn Lookup) -> Option<Reading> {
    commands::PRECEDENCE.into_iter().find_map(|owner| match owner {
        Owner::List => lists::claims(name, args, lookup).map(Reading::List),
        Owner::Regression => fit::claims(name, args, lookup).map(Reading::Regression),
        Owner::Series => series(name, args).map(Reading::Series),
        Owner::Cas => family(name).map(Reading::Command),
        _ => None,
    })
}

pub(super) fn is_command_call(name: &str, args: &[Expr], lookup: &dyn Lookup) -> bool {
    match reading(name, args, lookup) {
        Some(Reading::Regression(_) | Reading::Series(_)) => true,
        Some(Reading::Command(_)) => lookup.binding(name).is_none(),
        Some(Reading::List(_)) | None => false,
    }
}

/// Må uttrykket regnes ut av den symbolske motoren?
pub fn contains(expr: &Expr, lookup: &dyn Lookup) -> bool {
    // Numeriske kurver regnes ut av grafikken, ikke av motoren.
    if crate::ode::is_call(expr) {
        return false;
    }
    calls_engine(expr, lookup) || expr.children().into_iter().any(|c| contains(c, lookup))
}

/// Er dette uttrykket selv, uten hensyn til deluttrykkene, noe den symbolske motoren regner ut:
/// en kommando (`Løs(...)`), en avledet funksjon (`f'(1)`) eller en matrise?
pub(crate) fn calls_engine(expr: &Expr, lookup: &dyn Lookup) -> bool {
    match expr {
        Expr::Call { name, args } => {
            is_command_call(name, args, lookup) || derived_function(name, lookup).is_some()
        }
        Expr::Symbol(name) => {
            derived_function(name, lookup).is_some() || crate::matrices::involves(expr, lookup)
        }
        _ => crate::matrices::involves(expr, lookup),
    }
}

pub(super) fn symbols_in(e: &Expr) -> Vec<String> {
    match e {
        Expr::Symbol(s) => vec![s.clone()],
        Expr::Equation { lhs, .. } => symbols_in(lhs),
        Expr::Assign { name, .. } => vec![name.clone()],
        Expr::List(v) | Expr::Tuple(v) => v.iter().flat_map(symbols_in).collect(),
        _ => Vec::new(),
    }
}

/// Argumentene i den rekkefølgen `command_variables` leser dem: likning, ukjente, betingelser.
/// `Løs(likninger, betingelser; ukjente)` har de ukjente som valg etter semikolonet.
pub(super) fn command_view(kind: Family, args: &[Expr]) -> std::borrow::Cow<'_, [Expr]> {
    match Expr::call_groups("", args) {
        (main, Some(options)) if matches!(kind, Family::Solve | Family::NumericSolve) => {
            let unknowns = match options {
                [one] => one.clone(),
                many => Expr::List(many.to_vec()),
            };
            let first = main.iter().take(1).cloned();
            let rest = main.iter().skip(1).cloned();
            std::borrow::Cow::Owned(first.chain([unknowns]).chain(rest).collect())
        }
        _ => std::borrow::Cow::Borrowed(args),
    }
}

/// Variablene kommandoen regner med; de settes ikke inn selv om navnet er definert.
pub(super) fn command_variables(
    kind: Family,
    args: &[Expr],
    lookup: &dyn Lookup,
) -> BTreeSet<String> {
    if kind == Family::Ode {
        return cas::ode_names(args).map_or_else(
            |_| BTreeSet::new(),
            |n| n.unknowns().into_iter().chain([n.independent.clone()]).collect(),
        );
    }
    let at = |i: usize| args.get(i).map(symbols_in).unwrap_or_default();
    let explicit = match (kind, args.len()) {
        (Family::Solve | Family::Derivative | Family::Analysis, 2) => at(1),
        // `Løs(likning, x, antakelse)`.
        (Family::Solve, 3..) => at(1),
        (Family::Derivative, 3) => at(1),
        (Family::NumericSolve, 2..) => at(1),
        (Family::Integral, 2 | 4) => at(1),
        (Family::Substitute, 2 | 3) => at(1),
        (Family::Limit, 3 | 4) => at(1),
        _ => Vec::new(),
    };
    if !explicit.is_empty() {
        return explicit.into_iter().collect();
    }
    if matches!(kind, Family::Rewrite | Family::Substitute) {
        return BTreeSet::new();
    }
    // Uten oppgitt variabel: `x` hvis den står der, ellers det ene navnet som finnes.
    let Some(first) = args.first() else { return BTreeSet::new() };
    let free = first.free_symbols();
    if free.contains("x") {
        return BTreeSet::from(["x".to_owned()]);
    }
    let undefined: Vec<&String> = free
        .iter()
        .filter(|s| lookup.binding(s).is_none() && derived_function(s, lookup).is_none())
        .collect();
    match undefined.as_slice() {
        [] if free.len() == 1 && !matches!(first, Expr::Symbol(_)) => free
            .into_iter()
            .filter(|s| matches!(lookup.binding(s), Some(Binding::Value(_))))
            .collect(),
        [one] if !matches!(first, Expr::Symbol(_)) => BTreeSet::from([(*one).clone()]),
        _ => BTreeSet::new(),
    }
}
