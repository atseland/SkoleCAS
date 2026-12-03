//! Regresjon fra lister: `RegLin(l)`, `RegPoly(l, n)`, `RegEksp`, `RegPot`, `RegLog`,
//! `RegLogistisk` og forklaringsgraden `Forklaringsgrad(…)`. Selve tilpasningen ligger i
//! [`skolecas_num`].
//!
//! Kommandoene regnes ut av den symbolske motoren: svaret på `f(x) = RegLin(l)` er funksjonen
//! tilpasset punktene slik de står nå, så grafen følger punktene.

use skolecas_expr::{BindVar, EmptyEnv, Expr, Number, eval_f64};
use skolecas_num::{
    Fit, RegressionError, exponential_regression, linear_regression, logarithmic_regression,
    logistic_regression, polynomial_regression, power_regression,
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

const NAMES: &[(&str, Command)] = &[
    ("RegLin", Command::Fit(Model::Linear)),
    ("FitLine", Command::Fit(Model::Linear)),
    ("RegPoly", Command::Fit(Model::Polynomial)),
    ("FitPoly", Command::Fit(Model::Polynomial)),
    ("RegEksp", Command::Fit(Model::Exponential)),
    ("FitExp", Command::Fit(Model::Exponential)),
    ("RegPot", Command::Fit(Model::Power)),
    ("FitPow", Command::Fit(Model::Power)),
    ("RegLog", Command::Fit(Model::Logarithmic)),
    ("FitLog", Command::Fit(Model::Logarithmic)),
    ("RegLogistisk", Command::Fit(Model::Logistic)),
    ("FitLogistic", Command::Fit(Model::Logistic)),
    ("Forklaringsgrad", Command::RSquared),
    ("R2", Command::RSquared),
    ("RSquared", Command::RSquared),
];

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    NAMES.iter().map(|(n, _)| *n)
}

/// Er dette et kall av en regresjonskommando? Et objekt med samme navn går foran.
pub(crate) fn claims(name: &str, args: &[Expr], lookup: &dyn Lookup) -> Option<Command> {
    let command = NAMES.iter().find(|(n, _)| *n == name)?.1;
    let count = match command {
        Command::Fit(Model::Polynomial) => 2..=3,
        _ => 1..=2,
    };
    (count.contains(&args.len()) && !lookup.defines(name)).then_some(command)
}

/// Modellen en definisjon tilpasser, når hele uttrykket er en regresjonskommando.
pub(crate) fn model_of(expr: &Expr) -> Option<Model> {
    let expr = match expr {
        Expr::Assign { value, .. } => value,
        other => other,
    };
    let Expr::Call { name, args } = expr else { return None };
    match NAMES.iter().find(|(n, _)| n == name)?.1 {
        Command::Fit(model) if !args.is_empty() => Some(model),
        _ => None,
    }
}

fn coordinate(e: &Expr) -> Result<f64, String> {
    eval_f64(e, &EmptyEnv)
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "Regresjonen trenger tall.".to_owned())
}

/// Datapunktene: én liste med punkter, eller en liste med x-verdier og en med y-verdier.
fn data(args: &[Expr]) -> Result<Vec<(f64, f64)>, String> {
    match args {
        [points] => lists::items(&Literal, points)?
            .iter()
            .map(|p| match p {
                Expr::Tuple(v) if v.len() == 2 => Ok((coordinate(&v[0])?, coordinate(&v[1])?)),
                _ => Err("Regresjonen trenger en liste med punkter.".to_owned()),
            })
            .collect(),
        [xs, ys] => {
            let xs = lists::numbers(&Literal, &lists::items(&Literal, xs)?)?;
            let ys = lists::numbers(&Literal, &lists::items(&Literal, ys)?)?;
            if xs.len() != ys.len() {
                return Err("De to listene må være like lange.".to_owned());
            }
            Ok(xs.into_iter().zip(ys).collect())
        }
        _ => Err("Skriv punktene som én liste, eller x- og y-verdiene som to.".to_owned()),
    }
}

fn explain(e: RegressionError) -> String {
    let text = e.to_string();
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
        None => text,
    }
}

/// Tilpass modellen til argumentene, der alle navn er satt inn.
pub(crate) fn fit(model: Model, args: &[Expr]) -> Result<Fit, String> {
    let (args, degree) = match (model, args.split_last()) {
        (Model::Polynomial, Some((last, rest))) => {
            let n = coordinate(last)?;
            if n.fract() != 0.0 || n < 1.0 {
                return Err("Graden må være et helt tall fra 1.".to_owned());
            }
            (rest, n as usize)
        }
        _ => (args, 1),
    };
    let points = data(args)?;
    match model {
        Model::Linear => linear_regression(&points),
        Model::Polynomial => polynomial_regression(&points, degree),
        Model::Exponential => exponential_regression(&points),
        Model::Power => power_regression(&points),
        Model::Logarithmic => logarithmic_regression(&points),
        Model::Logistic => logistic_regression(&points),
    }
    .map_err(explain)
}

/// Fjern avrundingsstøyen fra minste kvadrater (`2.0000000000000004`).
fn tidy(expr: &Expr) -> Result<Expr, String> {
    Ok(match expr {
        Expr::Number(Number::Decimal { value, .. }) => symbolic::number(*value)?,
        other => symbolic::map_children(other, &mut |e| tidy(e))?,
    })
}

/// Funksjonsuttrykket til den tilpassede modellen.
pub(crate) fn expression(model: Model, args: &[Expr], var: &str) -> Result<Expr, String> {
    let fitted = fit(model, args)?;
    let expr = fitted.curve.to_expr(var).ok_or("Klarte ikke å tilpasse modellen.")?;
    tidy(&expr)
}

/// `R² = 1 − SSres/SStot` for funksjonen `body` av `var` mot datapunktene.
pub(crate) fn r_squared(points: &[Expr], body: &Expr, var: &str) -> Result<f64, String> {
    let points = data(points)?;
    if points.is_empty() {
        return Err("Listen er tom.".to_owned());
    }
    let ys: Vec<f64> = points.iter().map(|p| p.1).collect();
    let mean = skolecas_num::mean(&ys).unwrap_or(f64::NAN);
    let predicted = |x: f64| {
        eval_f64(body, &BindVar { name: var, value: x, parent: &EmptyEnv }).unwrap_or(f64::NAN)
    };
    let residual: f64 = points.iter().map(|p| (p.1 - predicted(p.0)).powi(2)).sum();
    let total: f64 = ys.iter().map(|y| (y - mean).powi(2)).sum();
    Ok(1.0 - residual / total)
}

impl crate::Construction {
    /// Forklaringsgraden til et objekt definert av en regresjon; `None` for andre objekter.
    pub fn regression_r_squared(&self, id: crate::ObjectId) -> Option<f64> {
        let object = self.get(id)?;
        model_of(object.definition.expr()?)?;
        let ask = Expr::call("Forklaringsgrad", vec![Expr::symbol(object.name.clone())]);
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
