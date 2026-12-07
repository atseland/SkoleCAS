//! Kommandoer med norske og engelske navn.

use skolecas_expr::commands::{self, CasOp, Op, Owner};
use skolecas_expr::msg;
use skolecas_expr::{BinaryOp, EmptyEnv, Expr, Piece, eval_f64, is_builtin_function};

mod run;

use run::run;

use crate::angle;
use crate::condition::Assumptions;
use crate::error::{CasError, Result, invalid, unsupported};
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
    LocalMaximum,
    LocalMinimum,
    StationaryInflection,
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
    Ode,
}

/// Operasjonen i kommandoregisteret ([`skolecas_expr::commands`]) som den motoren her utfører.
fn command(op: CasOp) -> Command {
    match op {
        CasOp::Ode => Command::Ode,
        CasOp::Simplify => Command::Simplify,
        CasOp::Expand => Command::Expand,
        CasOp::Factor => Command::Factor,
        CasOp::Solve => Command::Solve,
        CasOp::ComplexSolve => Command::ComplexSolve,
        CasOp::NumericSolve => Command::NumericSolve,
        CasOp::Derivative => Command::Derivative,
        CasOp::Integral => Command::Integral,
        CasOp::Substitute => Command::Substitute,
        CasOp::Roots => Command::Roots,
        CasOp::Extremum => Command::Extremum,
        CasOp::LocalMaximum => Command::LocalMaximum,
        CasOp::LocalMinimum => Command::LocalMinimum,
        CasOp::StationaryInflection => Command::StationaryInflection,
        CasOp::Inflection => Command::Inflection,
        CasOp::Tangent => Command::Tangent,
        CasOp::Limit => Command::Limit,
        CasOp::Numeric => Command::Numeric,
        CasOp::PartialFractions => Command::PartialFractions,
        CasOp::Sum => Command::Sum,
        CasOp::Product => Command::Product,
        CasOp::Factorial => Command::Factorial,
        CasOp::Determinant => Command::Matrix(Operation::Determinant),
        CasOp::Inverse => Command::Matrix(Operation::Inverse),
        CasOp::Transpose => Command::Matrix(Operation::Transpose),
        CasOp::Rank => Command::Matrix(Operation::Rank),
        CasOp::Echelon => Command::Matrix(Operation::Echelon),
        CasOp::Identity => Command::Identity,
        CasOp::Taylor => Command::Taylor,
        CasOp::Percent => Command::School(Helper::Percent),
        CasOp::GrowthFactor => Command::School(Helper::GrowthFactor),
        CasOp::PercentFromFactor => Command::School(Helper::PercentFromFactor),
        CasOp::PercentChange => Command::School(Helper::PercentChange),
        CasOp::ArithmeticTerm => Command::School(Helper::ArithmeticTerm),
        CasOp::ArithmeticSum => Command::School(Helper::ArithmeticSum),
        CasOp::GeometricTerm => Command::School(Helper::GeometricTerm),
        CasOp::GeometricSum => Command::School(Helper::GeometricSum),
    }
}

/// Raden i kommandoregisteret for navnet, uten hensyn til store og små bokstaver.
fn lookup(name: &str) -> Option<(CasOp, &'static commands::Command)> {
    // Innebygde funksjoner med små bokstaver (`root(8, 3)`, `sum(...)`) er ikke kommandoer.
    if !name.starts_with(char::is_uppercase) && is_builtin_function(name) {
        return None;
    }
    let row = commands::find_any_case(Owner::Cas, name)?;
    match row.op {
        Op::Cas(op) => Some((op, row)),
        _ => None,
    }
}

/// Er navnet en CAS-kommando?
pub fn is_command(name: &str) -> bool {
    lookup(name).is_some()
}

/// Operasjonen navnet står for, hvis det er en CAS-kommando.
pub fn command_op(name: &str) -> Option<CasOp> {
    lookup(name).map(|(op, _)| op)
}

/// Er navnet en kommando på matriser?
pub(crate) fn is_matrix_command(name: &str) -> bool {
    matches!(command_op(name).map(command), Some(Command::Matrix(_) | Command::Identity))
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
        Expr::Assign { name, params: Some(p), pieces } if p.len() == 1 => {
            match Piece::only(name, pieces) {
                Ok(piece) => Ok((piece.value.clone(), Some(p[0].clone()))),
                Err(message) => unsupported(message),
            }
        }
        Expr::Equation { lhs, .. } => {
            Ok((crate::body(e)?.clone(), crate::function_head(lhs).map(str::to_owned)))
        }
        other => Ok((crate::body(other)?.clone(), None)),
    }
}

/// Funksjonen `body` med definisjonsmengden `source` ga den, om den har en. Kommandoene som skal
/// holde seg innenfor mengden (nullpunkter, topp- og bunnpunkter, tangent), får denne formen.
fn keep_domain(source: &Expr, body: Expr) -> Expr {
    match source {
        Expr::Assign { name, params: Some(params), pieces } => match pieces.as_slice() {
            [Piece { condition: Some(domain), .. }] => Expr::Assign {
                name: name.clone(),
                params: Some(params.clone()),
                pieces: vec![Piece::new(body, Some(domain.clone()))],
            },
            _ => body,
        },
        _ => body,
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
        _ => invalid(msg!("cas.expectedNumber")),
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
        Some(_) => unsupported(msg!("cas.derivativeOrder", max = MAX_ORDER)),
        None => Err(wrong()),
    }
}

fn solutions(list: Vec<Solution>) -> Expr {
    Expr::List(list.iter().map(Solution::to_expr).collect())
}

/// En betingelse på de ukjente: en ulikhet, eller ulikheter slått sammen med `og`.
fn is_condition(e: &Expr) -> bool {
    match e {
        Expr::Relation { .. } => true,
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => is_condition(lhs) && is_condition(rhs),
        Expr::List(items) => !items.is_empty() && items.iter().all(is_condition),
        _ => false,
    }
}

/// `Løs(likninger, betingelser; ukjente)` som `Løs`, `KLøs` og `NLøs` regner med: likningene
/// (ett uttrykk, eller en liste når det er flere), de ukjente om de er valgt, og så betingelsene.
/// De gamle formene med variabelen eller et intervall som kommaledd er en feil.
fn solve_arguments(args: &[Expr], wrong: &dyn Fn() -> CasError) -> Result<Vec<Expr>> {
    let (main, options) = Expr::call_groups("", args);
    let Some((first, rest)) = main.split_first() else { return Err(wrong()) };
    let unknowns = match options {
        None => None,
        Some([]) => return Err(wrong()),
        Some(vars) => {
            if vars.iter().any(|v| symbol(v).is_none()) {
                return Err(wrong());
            }
            Some(match vars {
                [only] => only.clone(),
                many => Expr::List(many.to_vec()),
            })
        }
    };
    let mut equations = vec![first.clone()];
    let mut conditions = Vec::new();
    for e in rest {
        if is_condition(e) {
            conditions.push(e.clone());
        } else if variables(e).is_some() {
            return Err(CasError::Unsupported(msg!("cas.solveUnknowns")));
        } else if e.free_symbols().is_empty() || matches!(e, Expr::Interval { .. }) {
            return Err(CasError::Unsupported(msg!("cas.solveInterval")));
        } else {
            equations.push(e.clone());
        }
    }
    let mut out = vec![match equations.len() {
        1 => equations.remove(0),
        _ => Expr::List(equations),
    }];
    out.extend(unknowns);
    out.extend(conditions);
    Ok(out)
}

fn is_assumption(e: &Expr) -> bool {
    matches!(e, Expr::Relation { .. } | Expr::List(_) | Expr::Binary { op: BinaryOp::And, .. })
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
        Expr::Assign { name, params: None, pieces } => {
            Expr::equation(Expr::symbol(name.clone()), go(&pieces[0].value))
        }
        other => match constant(other, false) {
            Some((name, a)) => Expr::binary(BinaryOp::Mul, name, a),
            None => other.clone(),
        },
    }
}

/// Utfør kommandoen `name` med argumentene `args`.
pub fn eval_command(name: &str, args: &[Expr], mode: Mode) -> Result<Expr> {
    let Some((op, row)) = lookup(name) else {
        return Err(CasError::UnknownCommand(name.to_owned()));
    };
    // `Sum(k^2; k, 1, 10)`: motoren regner med leddet, variabelen og grensene som flate argumenter.
    let flat;
    let args = match skolecas_expr::commands::series_arguments(args) {
        Some(found) if matches!(command(op), Command::Sum | Command::Product) => {
            flat = found;
            flat.as_slice()
        }
        _ => args,
    };
    let normalized;
    let args =
        if matches!(command(op), Command::Solve | Command::ComplexSolve | Command::NumericSolve) {
            let wrong = || CasError::Arguments {
                command: name.to_owned(),
                name: row.name(),
                parameters: row.parameters(),
                main: row.main_parameters(),
            };
            normalized = solve_arguments(args, &wrong)?;
            normalized.as_slice()
        } else {
            args
        };
    let inputs: Vec<&Expr> = args.iter().collect();
    crate::constraint::computed_scope(|| {
        crate::budget::run(&inputs, || {
            if command(op) == Command::Derivative
                && let Some(result) = run::fundamental_theorem(args)
            {
                return match mode {
                    Mode::Exact => result,
                    Mode::Numeric { digits } => crate::numeric::approximate(&result?, digits),
                };
            }
            let args = args.iter().map(resolve).collect::<Result<Vec<_>>>()?;
            let solving = matches!(
                command(op),
                Command::Solve | Command::ComplexSolve | Command::NumericSolve
            );
            let args = crate::vector::prepare(solving, &args)?;
            let wrong = || CasError::Arguments {
                command: name.to_owned(),
                name: row.name(),
                parameters: row.parameters(),
                main: row.main_parameters(),
            };
            let result = run(command(op), &args, mode, &wrong)?;
            match mode {
                Mode::Exact => Ok(result),
                Mode::Numeric { digits } => crate::numeric::approximate(&result, digits),
            }
        })
    })
}

/// Hvor `eval_graph` leter: hele tallinja, et valgt intervall, eller et utsnitt (der funksjonen
/// mangler definisjonsmengde og svaret ikke kan gis analytisk).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Where {
    Whole,
    Range(f64, f64),
    View(f64, f64),
}

/// `Nullpunkt(f)` eller `Ekstremalpunkt(f)` (også med variabel) som tall til grafen: det samme
/// svaret som kommandoen gir, men sammen med om det er tilnærmet og om søket så alt
/// ([`crate::graph_points`]). Intervallet og utsnittet er ikke argumenter til kommandoen.
pub fn eval_graph(name: &str, args: &[Expr], at: Where) -> Result<crate::GraphPoints> {
    let Some((op, row)) = lookup(name) else {
        return Err(CasError::UnknownCommand(name.to_owned()));
    };
    let wanted = match command(op) {
        Command::Roots => crate::Wanted::Roots,
        Command::Extremum => crate::Wanted::Extrema,
        _ => return Err(CasError::UnknownCommand(name.to_owned())),
    };
    let wrong = || CasError::Arguments {
        command: name.to_owned(),
        name: row.name(),
        parameters: row.parameters(),
        main: row.main_parameters(),
    };
    let args = args.iter().map(resolve).collect::<Result<Vec<_>>>()?;
    let Some((first, rest)) = args.split_first() else { return Err(wrong()) };
    let (f, hint) = function(first)?;
    let f = keep_domain(first, f);
    let var = match rest {
        [] => variable_of(&f, hint)?,
        [v] => symbol(v).ok_or_else(wrong)?.to_owned(),
        [_, _] => return invalid(msg!("cas.intervalRemoved")),
        _ => return Err(wrong()),
    };
    Ok(match at {
        Where::Whole => crate::graph_points(wanted, &f, &var, None),
        Where::Range(a, b) if a < b && a.is_finite() && b.is_finite() => {
            crate::graph_points(wanted, &f, &var, Some((a, b)))
        }
        Where::View(a, b) if a < b && a.is_finite() && b.is_finite() => {
            crate::graph_points_in(wanted, &f, &var, (a, b))
        }
        Where::Range(..) | Where::View(..) => return invalid(msg!("cas.invalidInterval")),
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

/// De registrerte skrivemåtene av kommandonavnene. Alle godtas uansett store og små bokstaver.
pub fn command_names() -> impl Iterator<Item = &'static str> {
    commands::names(Owner::Cas)
}
