//! Kommandoer med norske og engelske navn.

use skolecas_expr::{BinaryOp, EmptyEnv, Expr, eval_f64, is_builtin_function};

use crate::angle;
use crate::condition::Assumptions;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::interval;
use crate::matrix::{self, Operation};
use crate::school::{self, Helper};
use crate::solve::{Domain, Solution};

/// Hvordan svaret skal presenteres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Exact,
    /// Desimaltall med så mange gjeldende siffer.
    Numeric { digits: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Simplify,
    Expand,
    Factor,
    Solve,
    ComplexSolve,
    NumericSolve,
    Derivative,
    Integral,
    Substitute,
    Roots,
    Extremum,
    Inflection,
    Tangent,
    Limit,
    Numeric,
    PartialFractions,
    Sum,
    Product,
    Factorial,
    Matrix(Operation),
    Identity,
    Taylor,
    School(Helper),
    // --- ode ---
    Ode,
}

/// Navn (de registrerte skrivemåtene), kommando og bruksanvisning. Navnene sammenlignes uten
/// hensyn til store og små bokstaver.
const COMMANDS: &[(&[&str], Command, &str)] = &[
    // --- ode ---
    (&["LøsODE", "Losode", "SolveODE"], Command::Ode, "LøsODE(y' = …, y(0) = …)"),
    // --- /ode ---
    (&["Forenkle", "Simplify"], Command::Simplify, "Forenkle(uttrykk)"),
    (&["Utvid", "Expand"], Command::Expand, "Utvid(uttrykk)"),
    (&["Faktoriser", "Factor"], Command::Factor, "Faktoriser(uttrykk)"),
    (&["Løs", "Los", "Solve"], Command::Solve, "Løs(likning, variabel, antakelse)"),
    (&["KLøs", "KLos", "CSolve"], Command::ComplexSolve, "KLøs(likning, variabel)"),
    (&["NLøs", "NLos", "NSolve"], Command::NumericSolve, "NLøs(likning, variabel, a, b)"),
    (&["Deriver", "Derivert", "Derivative"], Command::Derivative, "Deriver(f, variabel, orden)"),
    (&["Integral", "Integrer", "Integrate"], Command::Integral, "Integral(f, variabel, a, b)"),
    (&["Substituer", "Substitute"], Command::Substitute, "Substituer(uttrykk, x = verdi)"),
    (&["Nullpunkt", "Root"], Command::Roots, "Nullpunkt(f)"),
    (&["Ekstremalpunkt", "Extremum"], Command::Extremum, "Ekstremalpunkt(f)"),
    (&["Vendepunkt", "InflectionPoint"], Command::Inflection, "Vendepunkt(f)"),
    (&["Tangent"], Command::Tangent, "Tangent(a, f)"),
    (&["Grense", "Grenseverdi", "Limit"], Command::Limit, "Grense(f, variabel, a)"),
    (&["Numerisk", "Numeric", "Tilnærm"], Command::Numeric, "Numerisk(uttrykk, siffer)"),
    (&["Delbrøk", "PartialFractions"], Command::PartialFractions, "Delbrøk(brøk, variabel)"),
    (&["Sum", "Summer", "Rekke", "Series"], Command::Sum, "Summer(ledd, k, a, b)"),
    (&["Produkt", "Product"], Command::Product, "Produkt(ledd, k, a, b)"),
    (&["Fakultet", "Factorial"], Command::Factorial, "Fakultet(n)"),
    (&["Determinant"], Command::Matrix(Operation::Determinant), "Determinant(matrise)"),
    (&["Invers", "Inverse"], Command::Matrix(Operation::Inverse), "Invers(matrise)"),
    (&["Transponer", "Transpose"], Command::Matrix(Operation::Transpose), "Transponer(matrise)"),
    (&["Rang", "Rank"], Command::Matrix(Operation::Rank), "Rang(matrise)"),
    (
        &["Trappeform", "ReducedRowEchelon", "ReducedRowEchelonForm", "RREF"],
        Command::Matrix(Operation::Echelon),
        "Trappeform(matrise)",
    ),
    (&["Identitet", "Identity"], Command::Identity, "Identitet(n)"),
    (&["Taylor", "Taylorpolynom", "TaylorPolynomial"], Command::Taylor, "Taylor(f, x, a, n)"),
    (&["Prosent", "Percent"], Command::School(Helper::Percent), "Prosent(p, helhet)"),
    (&["Vekstfaktor", "GrowthFactor"], Command::School(Helper::GrowthFactor), "Vekstfaktor(p)"),
    (
        &["ProsentFraVekstfaktor", "PercentFromFactor"],
        Command::School(Helper::PercentFromFactor),
        "ProsentFraVekstfaktor(vekstfaktor)",
    ),
    (
        &["Prosentendring", "PercentChange"],
        Command::School(Helper::PercentChange),
        "Prosentendring(gammel, ny)",
    ),
    (
        &["AritmetiskLedd", "ArithmeticTerm"],
        Command::School(Helper::ArithmeticTerm),
        "AritmetiskLedd(a1, d, n)",
    ),
    (
        &["AritmetiskSum", "ArithmeticSum"],
        Command::School(Helper::ArithmeticSum),
        "AritmetiskSum(a1, d, n)",
    ),
    (
        &["GeometriskLedd", "GeometricTerm"],
        Command::School(Helper::GeometricTerm),
        "GeometriskLedd(a1, k, n)",
    ),
    (
        &["GeometriskSum", "GeometricSum"],
        Command::School(Helper::GeometricSum),
        "GeometriskSum(a1, k, n)",
    ),
];

fn lookup(name: &str) -> Option<(Command, &'static str)> {
    // Innebygde funksjoner med små bokstaver (`root(8, 3)`, `sum(...)`) er ikke kommandoer.
    if !name.starts_with(char::is_uppercase) && is_builtin_function(name) {
        return None;
    }
    let lower = name.to_lowercase();
    COMMANDS
        .iter()
        .find(|(names, ..)| names.iter().any(|n| n.to_lowercase() == lower))
        .map(|(_, c, u)| (*c, *u))
}

/// Er navnet en CAS-kommando?
pub fn is_command(name: &str) -> bool {
    lookup(name).is_some()
}

/// Er navnet en kommando på matriser?
pub(crate) fn is_matrix_command(name: &str) -> bool {
    matches!(lookup(name), Some((Command::Matrix(_) | Command::Identity, _)))
}

/// Regn ut kommandoer som er nøstet inni et argument.
fn resolve(e: &Expr) -> Result<Expr> {
    let go = |e: &Expr| resolve(e);
    let all = |v: &[Expr]| v.iter().map(go).collect::<Result<Vec<_>>>();
    Ok(match e {
        Expr::Call { name, args } if is_command(name) => eval_command(name, args, Mode::Exact)?,
        Expr::Call { name, args } => Expr::call(name.clone(), all(args)?),
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)?),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs)?, go(rhs)?),
        Expr::Equation { lhs, rhs } => Expr::equation(go(lhs)?, go(rhs)?),
        Expr::Relation { op, lhs, rhs } => Expr::relation(*op, go(lhs)?, go(rhs)?),
        Expr::List(v) => Expr::List(all(v)?),
        Expr::Tuple(v) => Expr::Tuple(all(v)?),
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| all(r)).collect::<Result<_>>()?),
        other => other.clone(),
    })
}

fn symbol(e: &Expr) -> Option<&str> {
    match e {
        Expr::Symbol(s) => Some(s),
        _ => None,
    }
}

fn variables(e: &Expr) -> Option<Vec<String>> {
    match e {
        Expr::Symbol(s) => Some(vec![s.clone()]),
        Expr::List(v) | Expr::Tuple(v) => v.iter().map(|x| symbol(x).map(str::to_owned)).collect(),
        _ => None,
    }
}

/// Uttrykket som er funksjonen, og variabelen den har som parameter.
fn function(e: &Expr) -> Result<(Expr, Option<String>)> {
    match e {
        Expr::Assign { params: Some(p), value, .. } if p.len() == 1 => {
            Ok(((**value).clone(), Some(p[0].clone())))
        }
        Expr::Equation { lhs, .. } => {
            Ok((crate::body(e)?.clone(), crate::function_head(lhs).map(str::to_owned)))
        }
        other => Ok((crate::body(other)?.clone(), None)),
    }
}

fn variable_of(f: &Expr, hint: Option<String>) -> Result<String> {
    match hint {
        Some(v) => Ok(v),
        None => crate::solve::default_variable(&f.free_symbols()),
    }
}

fn real(e: &Expr) -> Result<f64> {
    match eval_f64(e, &EmptyEnv) {
        Ok(v) if !v.is_nan() => Ok(v),
        _ => invalid("Forventet et tall."),
    }
}

fn whole(e: &Expr, max: f64) -> Option<u32> {
    let v = eval_f64(e, &EmptyEnv).ok()?;
    (v.fract() == 0.0 && v >= 0.0 && v <= max).then_some(v as u32)
}

/// Største orden `Deriver` tar imot.
const MAX_ORDER: u32 = 20;

fn derivative_order(e: &Expr, wrong: impl Fn() -> CasError) -> Result<u32> {
    match whole(e, f64::from(u32::MAX)) {
        Some(k) if k <= MAX_ORDER => Ok(k),
        Some(_) => unsupported(format!("Deriver støtter høyst orden {MAX_ORDER}.")),
        None => Err(wrong()),
    }
}

fn solutions(list: Vec<Solution>) -> Expr {
    Expr::List(list.iter().map(Solution::to_expr).collect())
}

fn is_assumption(e: &Expr) -> bool {
    matches!(e, Expr::Relation { .. } | Expr::List(_) | Expr::Binary { op: BinaryOp::And, .. })
}

type Range<'a> = (&'a Expr, &'a Expr, (bool, bool));

/// Et intervall etter variabelen: `0, 360` eller `[0, 2π⟩`.
fn range(extra: &[Expr]) -> Option<Range<'_>> {
    match extra {
        [Expr::Interval { start, end, start_closed, end_closed }] => {
            Some((start, end, (*start_closed, *end_closed)))
        }
        [a, b]
            if ![a, b].iter().any(|e| is_assumption(e) || matches!(e, Expr::Interval { .. })) =>
        {
            Some((a, b, (true, true)))
        }
        _ => None,
    }
}

/// En konstant med indeks foran en parentes, som i `K0 (1 + r/100)^n`, leses av tolken som et
/// kall. Når argumentet er en sum, differanse eller brøk uten den ukjente, er det ment som et
/// produkt. Med den ukjente i argumentet gjelder det bare startverdier (indeks 0) foran en potens
/// med bokstaver i eksponenten, altså vekstformelen løst for vekstfaktoren.
fn implicit_products(e: &Expr, var: &str) -> Expr {
    let constant = |e: &Expr, growth: bool| match e {
        Expr::Call { name, args } => {
            let mut chars = name.chars();
            let letter = chars.next().is_some_and(char::is_alphabetic);
            let index = chars.as_str();
            let index = index.strip_prefix('_').unwrap_or(index);
            let numbered = !index.is_empty() && index.chars().all(|c| c.is_ascii_digit());
            match args.as_slice() {
                [a @ Expr::Binary { op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Div, .. }]
                    if letter
                        && numbered
                        && !is_builtin_function(name)
                        && (!a.free_symbols().contains(var) || (growth && index == "0")) =>
                {
                    Some((Expr::symbol(name.clone()), a.clone()))
                }
                _ => None,
            }
        }
        _ => None,
    };
    let go = |e: &Expr| implicit_products(e, var);
    match e {
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => {
            let exponent = rhs.free_symbols();
            match constant(lhs, !exponent.is_empty() && !exponent.contains(var)) {
                Some((name, a)) => {
                    Expr::binary(BinaryOp::Mul, name, Expr::binary(BinaryOp::Pow, a, go(rhs)))
                }
                None => Expr::binary(BinaryOp::Pow, go(lhs), go(rhs)),
            }
        }
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs), go(rhs)),
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)),
        Expr::Equation { lhs, rhs } => Expr::equation(go(lhs), go(rhs)),
        Expr::Assign { name, params: None, value } => {
            Expr::equation(Expr::symbol(name.clone()), go(value))
        }
        other => match constant(other, false) {
            Some((name, a)) => Expr::binary(BinaryOp::Mul, name, a),
            None => other.clone(),
        },
    }
}

/// Utfør kommandoen `name` med argumentene `args`.
pub fn eval_command(name: &str, args: &[Expr], mode: Mode) -> Result<Expr> {
    let Some((command, usage)) = lookup(name) else {
        return Err(CasError::UnknownCommand(name.to_owned()));
    };
    let inputs: Vec<&Expr> = args.iter().collect();
    crate::budget::run(&inputs, || {
        let args = args.iter().map(resolve).collect::<Result<Vec<_>>>()?;
        let wrong = || CasError::Arguments { command: name.to_owned(), usage };
        let result = run(command, &args, mode, &wrong)?;
        match mode {
            Mode::Exact => Ok(result),
            Mode::Numeric { digits } => crate::numeric::approximate(&result, digits),
        }
    })
}

fn run(command: Command, args: &[Expr], mode: Mode, wrong: &dyn Fn() -> CasError) -> Result<Expr> {
    let first = args.first().ok_or_else(wrong)?;
    let rest = &args[1..];
    Ok(match command {
        Command::Simplify | Command::Expand | Command::Factor => {
            if !rest.is_empty() {
                return Err(wrong());
            }
            match command {
                Command::Simplify => crate::simplify(first)?,
                Command::Expand => crate::expand(first)?,
                _ => crate::factor(first)?,
            }
        }
        Command::Solve | Command::ComplexSolve => {
            // Løs(likning), Løs(likning, variabel) og eventuelle antakelser eller et intervall
            // etter det.
            let (vars, extra) = match rest.split_first() {
                Some((v, extra)) => match variables(v) {
                    Some(vars) => (vars, extra),
                    None => (Vec::new(), rest),
                },
                None => (Vec::new(), rest),
            };
            if matrix::involves(first) {
                if command != Command::Solve || !extra.is_empty() {
                    return Err(wrong());
                }
                return Ok(solutions(matrix::solve(first, &vars)?));
            }
            if let Some((low, high, closed)) = range(extra) {
                if command != Command::Solve {
                    return Err(wrong());
                }
                let var = match vars.as_slice() {
                    [v] => v.clone(),
                    [] => crate::solve::default_variable(&first.free_symbols())?,
                    _ => return Err(wrong()),
                };
                let equation = implicit_products(first, &var);
                return Ok(solutions(interval::solve(&equation, &var, low, high, closed)?));
            }
            let mut assumptions = Assumptions::new();
            for e in extra {
                if !is_assumption(e) {
                    return Err(wrong());
                }
                assumptions.add_expr(e)?;
            }
            let domain = if command == Command::Solve { Domain::Real } else { Domain::Complex };
            let equation = match vars.as_slice() {
                [v] => implicit_products(first, v),
                _ => first.clone(),
            };
            let mut list = crate::solve_assuming(&equation, &vars, domain, &assumptions)?;
            angle::mark_periodic(&mut list, &equation, &vars);
            solutions(list)
        }
        Command::NumericSolve => {
            let list = match rest {
                [] => crate::nsolve(first, &[])?,
                [Expr::Equation { lhs, rhs }] => {
                    crate::nsolve_near(first, symbol(lhs).ok_or_else(wrong)?, real(rhs)?)?
                }
                [Expr::Assign { name, params: None, value }] => {
                    crate::nsolve_near(first, name, real(value)?)?
                }
                [v] => crate::nsolve(first, &variables(v).ok_or_else(wrong)?)?,
                [a, b] => {
                    let (f, hint) = function(first).unwrap_or_else(|_| (first.clone(), None));
                    let var = variable_of(&f, hint)?;
                    crate::nsolve_interval(first, &var, real(a)?, real(b)?)?
                }
                [v, a, b] => {
                    crate::nsolve_interval(first, symbol(v).ok_or_else(wrong)?, real(a)?, real(b)?)?
                }
                _ => return Err(wrong()),
            };
            solutions(list)
        }
        Command::Derivative => {
            let (f, hint) = function(first)?;
            let (var, order) = match rest {
                [] => (variable_of(&f, hint)?, 1),
                [a] => match symbol(a) {
                    Some(v) => (v.to_owned(), 1),
                    None => (variable_of(&f, hint)?, derivative_order(a, wrong)?),
                },
                [v, k] => (symbol(v).ok_or_else(wrong)?.to_owned(), derivative_order(k, wrong)?),
                _ => return Err(wrong()),
            };
            crate::derivative(&f, &var, order)?
        }
        Command::Integral => {
            let (f, hint) = function(first)?;
            match rest {
                [] => crate::integrate(&f, &variable_of(&f, hint)?)?,
                [v] => crate::integrate(&f, symbol(v).ok_or_else(wrong)?)?,
                [a, b] => crate::integrate_definite(&f, &variable_of(&f, hint)?, a, b)?,
                [v, a, b] => crate::integrate_definite(&f, symbol(v).ok_or_else(wrong)?, a, b)?,
                _ => return Err(wrong()),
            }
        }
        Command::Substitute => {
            let pairs: Vec<(String, Expr)> = match rest {
                [v, value] => vec![(symbol(v).ok_or_else(wrong)?.to_owned(), value.clone())],
                [assignments] => {
                    let items = match assignments {
                        Expr::List(v) => v.clone(),
                        other => vec![other.clone()],
                    };
                    items
                        .iter()
                        .map(|e| match e {
                            Expr::Equation { lhs, rhs } => {
                                Some((symbol(lhs)?.to_owned(), (**rhs).clone()))
                            }
                            Expr::Assign { name, params: None, value } => {
                                Some((name.clone(), (**value).clone()))
                            }
                            _ => None,
                        })
                        .collect::<Option<_>>()
                        .ok_or_else(wrong)?
                }
                _ => return Err(wrong()),
            };
            crate::substitute_all(first, &pairs)?
        }
        Command::Roots | Command::Extremum | Command::Inflection => {
            let (f, hint) = function(first)?;
            let (var, range) = match rest {
                [] => (variable_of(&f, hint)?, None),
                [v] => (symbol(v).ok_or_else(wrong)?.to_owned(), None),
                [a, b] => (variable_of(&f, hint)?, Some((real(a)?, real(b)?))),
                _ => return Err(wrong()),
            };
            if range.is_some_and(|(a, b)| !(a < b && a.is_finite() && b.is_finite())) {
                return invalid("Ugyldig intervall.");
            }
            Expr::List(match command {
                Command::Roots => crate::roots(&f, &var, range)?,
                Command::Extremum => crate::extrema(&f, &var, range)?,
                _ => crate::inflection_points(&f, &var, range)?,
            })
        }
        Command::Tangent => {
            let [second] = rest else { return Err(wrong()) };
            // Både Tangent(a, f), Tangent(punkt, f) og Tangent(f, a) godtas.
            let is_position = |e: &Expr| matches!(e, Expr::Tuple(_)) || e.free_symbols().is_empty();
            let (at, f) = if is_position(first) && !is_position(second) {
                (first, second)
            } else {
                (second, first)
            };
            let at = match at {
                Expr::Tuple(p) => p.first().ok_or_else(wrong)?,
                Expr::Equation { rhs, .. } => rhs,
                other => other,
            };
            let (f, hint) = function(f)?;
            crate::tangent(&f, &variable_of(&f, hint)?, at)?
        }
        Command::Limit => {
            let (f, hint) = function(first)?;
            match rest {
                [a] => crate::limit(&f, &variable_of(&f, hint)?, a)?,
                [v, a] => crate::limit(&f, symbol(v).ok_or_else(wrong)?, a)?,
                _ => return Err(wrong()),
            }
        }
        Command::Numeric => {
            let digits = match (rest, mode) {
                ([], Mode::Numeric { digits }) => digits,
                ([], Mode::Exact) => 10,
                ([d], _) => whole(d, 15.0).filter(|d| *d > 0).ok_or_else(wrong)? as u8,
                _ => return Err(wrong()),
            };
            crate::numeric(first, digits)?
        }
        Command::PartialFractions => {
            let (f, hint) = function(first)?;
            let var = match rest {
                [] => hint,
                [v] => Some(symbol(v).ok_or_else(wrong)?.to_owned()),
                _ => return Err(wrong()),
            };
            crate::partial_fractions(&f, var.as_deref())?
        }
        Command::Sum | Command::Product => {
            let [index, from, to] = rest else { return Err(wrong()) };
            if command == Command::Sum {
                crate::sum(first, index, from, to)?
            } else {
                crate::product(first, index, from, to)?
            }
        }
        Command::Factorial => {
            if !rest.is_empty() {
                return Err(wrong());
            }
            crate::simplify(&Expr::unary(skolecas_expr::UnaryOp::Factorial, first.clone()))?
        }
        Command::Matrix(operation) => {
            if !rest.is_empty() {
                return Err(wrong());
            }
            matrix::operation(operation, first)?
        }
        Command::Identity => {
            if !rest.is_empty() {
                return Err(wrong());
            }
            matrix::identity_expr(first)?
        }
        Command::Taylor => {
            let (f, hint) = function(first)?;
            let (var, a, order) = match rest {
                [a, order] => (variable_of(&f, hint)?, a, order),
                [v, a, order] => (symbol(v).ok_or_else(wrong)?.to_owned(), a, order),
                _ => return Err(wrong()),
            };
            let order = whole(order, 1e6).ok_or_else(wrong)?;
            crate::taylor::polynomial(&f, &var, a, order)?
        }
        // --- ode ---
        Command::Ode => crate::solve_ode(args)?,
        // --- /ode ---
        Command::School(helper) => {
            if args.len() != helper.arity() {
                return Err(wrong());
            }
            school::run(helper, args)?
        }
    })
}

/// Alle bladene i en kjede av `og`/`eller`.
pub(crate) fn leaves<'a>(e: &'a Expr, op: BinaryOp, out: &mut Vec<&'a Expr>) {
    match e {
        Expr::Binary { op: o, lhs, rhs } if *o == op => {
            leaves(lhs, op, out);
            leaves(rhs, op, out);
        }
        other => out.push(other),
    }
}

// --- help ---
/// De registrerte skrivemåtene av kommandonavnene. Alle godtas uansett store og små bokstaver.
pub fn command_names() -> impl Iterator<Item = &'static str> {
    COMMANDS.iter().flat_map(|(names, ..)| names.iter().copied())
}
// --- /help ---
