//! Regresjon fra lister: `RegLin(l)`, `RegPoly(l, n)`, `RegEksp`, `RegPot`, `RegLog`,
//! `RegLogistisk` og forklaringsgraden `Forklaringsgrad(…)`. Selve tilpasningen ligger i
//! [`skolecas_num`].
//!
//! Kommandoene regnes ut av den symbolske motoren: svaret på `f(x) = RegLin(l)` er funksjonen
//! tilpasset punktene slik de står nå, så grafen følger punktene.

use skolecas_expr::Message;
use skolecas_expr::commands::{self, Arity, Op, Owner, RegressionOp};
use skolecas_expr::msg;
use skolecas_expr::{BindVar, EmptyEnv, Expr, Number, eval_f64};
use skolecas_num::{
    Fit, exponential_regression, linear_regression, logarithmic_regression, logistic_regression,
    polynomial_regression, power_regression,
};

use crate::lists::{self, Literal};
use crate::symbolic::{self, Lookup};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    Linear,
    Polynomial,
    Exponential,
    Power,
    Logarithmic,
    Logistic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    Fit(Model),
    RSquared,
}

/// Operasjonen i kommandoregisteret ([`skolecas_expr::commands`]) som utføres her.
fn command(op: RegressionOp) -> Command {
    match op {
        RegressionOp::Linear => Command::Fit(Model::Linear),
        RegressionOp::Polynomial => Command::Fit(Model::Polynomial),
        RegressionOp::Exponential => Command::Fit(Model::Exponential),
        RegressionOp::Power => Command::Fit(Model::Power),
        RegressionOp::Logarithmic => Command::Fit(Model::Logarithmic),
        RegressionOp::Logistic => Command::Fit(Model::Logistic),
        RegressionOp::RSquared => Command::RSquared,
    }
}

/// Regresjonskommandoen med dette navnet, og hvor mange argumenter den tar.
fn lookup(name: &str) -> Option<(Command, Arity)> {
    let row = commands::find(Owner::Regression, name)?;
    match row.op {
        Op::Regression(op) => Some((command(op), row.arity)),
        _ => None,
    }
}

/// Er dette et kall av en regresjonskommando? Et objekt med samme navn går foran.
pub(crate) fn claims(name: &str, args: &[Expr], lookup: &dyn Lookup) -> Option<Command> {
    let (command, arity) = self::lookup(name)?;
    (arity.accepts(args.len()) && !lookup.defines(name)).then_some(command)
}

/// Modellen en definisjon tilpasser, når hele uttrykket er en regresjonskommando.
pub(crate) fn model_of(expr: &Expr) -> Option<Model> {
    let expr = match expr {
        Expr::Assign { .. } => expr.assigned_value()?,
        other => other,
    };
    let Expr::Call { name, args } = expr else { return None };
    match lookup(name)?.0 {
        Command::Fit(model) if !args.is_empty() => Some(model),
        _ => None,
    }
}

fn coordinate(e: &Expr) -> Result<f64, Message> {
    eval_f64(e, &EmptyEnv).ok().filter(|v| v.is_finite()).ok_or_else(|| msg!("fit.needsNumbers"))
}

/// Datapunktene fra en liste med punkter, eller fra en liste med x-verdier og en med y-verdier.
pub(crate) fn data(args: &[Expr]) -> Result<Vec<(f64, f64)>, Message> {
    match args {
        [points] => points_of_list(points),
        [xs, ys] => columns(xs, ys),
        _ => Err(msg!("list.pointsForm")),
    }
}

fn points_of_list(points: &Expr) -> Result<Vec<(f64, f64)>, Message> {
    lists::items(&Literal, points)?
        .iter()
        .map(|p| match p {
            Expr::Tuple(v) if v.len() == 2 => Ok((coordinate(&v[0])?, coordinate(&v[1])?)),
            _ => Err(msg!("list.needsPoints")),
        })
        .collect()
}

fn columns(xs: &Expr, ys: &Expr) -> Result<Vec<(f64, f64)>, Message> {
    let xs = lists::numbers(&Literal, &lists::items(&Literal, xs)?)?;
    let ys = lists::numbers(&Literal, &lists::items(&Literal, ys)?)?;
    if xs.len() != ys.len() {
        return Err(msg!("list.equalLength"));
    }
    Ok(xs.into_iter().zip(ys).collect())
}

fn is_point(e: &Expr) -> bool {
    matches!(e, Expr::Tuple(v) if v.len() == 2)
}

/// Datapunktene og graden etter reglene til U1: punktene som argumenter, eller én liste med
/// punkter, foran semikolonet; kolonnene `RegLin(0, 1, 2; 1, 3, 4)` er x-verdiene foran og
/// y-verdiene etter; graden til `RegPoly` står etter semikolonet.
pub(crate) fn points(model: Model, args: &[Expr]) -> Result<(Vec<(f64, f64)>, usize), Message> {
    let (main, options) = Expr::call_groups("", args);
    let degree = match (model, options) {
        (Model::Polynomial, Some([degree])) => {
            let n = coordinate(degree)?;
            if n.fract() != 0.0 || n < 1.0 {
                return Err(msg!("list.degree"));
            }
            n as usize
        }
        (Model::Polynomial, _) => return Err(msg!("list.degree")),
        _ => 1,
    };
    let columns_given = options.is_some() && model != Model::Polynomial;
    let points = match (main, options) {
        ([xs], Some([ys])) if columns_given && !is_point(xs) && !is_point(ys) => columns(xs, ys)?,
        (main, Some(ys)) if columns_given => {
            if main.len() != ys.len() {
                return Err(msg!("list.equalLength"));
            }
            main.iter()
                .zip(ys)
                .map(|(x, y)| Ok((coordinate(x)?, coordinate(y)?)))
                .collect::<Result<_, Message>>()?
        }
        (main, _) if !main.is_empty() && main.iter().all(is_point) => main
            .iter()
            .map(|p| match p {
                Expr::Tuple(v) => Ok((coordinate(&v[0])?, coordinate(&v[1])?)),
                _ => Err(msg!("list.needsPoints")),
            })
            .collect::<Result<_, Message>>()?,
        ([points], _) => points_of_list(points)?,
        ([xs, ys], _) if model == Model::Polynomial => columns(xs, ys)?,
        _ => return Err(msg!("list.pointsForm")),
    };
    Ok((points, degree))
}

/// Tilpass modellen til argumentene, der alle navn er satt inn.
pub(crate) fn fit(model: Model, args: &[Expr]) -> Result<Fit, Message> {
    let (points, degree) = points(model, args)?;
    match model {
        Model::Linear => linear_regression(&points),
        Model::Polynomial => polynomial_regression(&points, degree),
        Model::Exponential => exponential_regression(&points),
        Model::Power => power_regression(&points),
        Model::Logarithmic => logarithmic_regression(&points),
        Model::Logistic => logistic_regression(&points),
    }
    .map_err(|e| e.message())
}

/// Fjern avrundingsstøyen fra minste kvadrater (`2.0000000000000004`).
fn tidy(expr: &Expr) -> Result<Expr, Message> {
    Ok(match expr {
        Expr::Number(Number::Decimal { value, .. }) => symbolic::number(*value)?,
        other => other.try_map_children(tidy)?,
    })
}

/// Funksjonsuttrykket til den tilpassede modellen.
pub(crate) fn expression(model: Model, args: &[Expr], var: &str) -> Result<Expr, Message> {
    let fitted = fit(model, args)?;
    let expr = fitted.curve.to_expr(var).ok_or_else(|| msg!("fit.failed"))?;
    tidy(&expr)
}

/// `R² = 1 − SSres/SStot` for funksjonen `body` av `var` mot datapunktene.
pub(crate) fn r_squared(points: &[(f64, f64)], body: &Expr, var: &str) -> Result<f64, Message> {
    if points.is_empty() {
        return Err(msg!("list.empty"));
    }
    let predicted = |x: f64| {
        eval_f64(body, &BindVar { name: var, value: x, parent: &EmptyEnv }).unwrap_or(f64::NAN)
    };
    Ok(skolecas_num::r_squared(points, predicted))
}

impl crate::Construction {
    /// Forklaringsgraden til et objekt definert av en regresjon; `None` for andre objekter.
    pub fn regression_r_squared(&self, id: crate::ObjectId) -> Option<f64> {
        let object = self.get(id)?;
        model_of(object.definition.expr()?)?;
        let ask = Expr::call(
            commands::norwegian(Op::Regression(RegressionOp::RSquared)),
            vec![Expr::symbol(object.name.clone())],
        );
        let answer = symbolic::evaluate(&ask, &symbolic::lookup(self)).ok()?;
        eval_f64(&answer, &EmptyEnv).ok().filter(|v| v.is_finite())
    }
}

impl crate::GeoObject {
    /// Er objektet definert av en regresjon?
    pub fn is_regression(&self) -> bool {
        self.definition.expr().and_then(model_of).is_some()
    }
}
