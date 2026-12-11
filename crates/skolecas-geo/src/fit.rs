//! Regresjon fra lister: modellene i [`RegressionOp`] (`RegLin(l)`, `RegPoly(l; n)` …), elevens
//! egen modell `RegModell(l; a·x² + b)` og forklaringsgraden `Forklaringsgrad(…)`. Selve
//! tilpasningen ligger i [`skolecas_num`].
//!
//! Kommandoene regnes ut av den symbolske motoren: svaret på `f(x) = RegLin(l)` er funksjonen
//! tilpasset punktene slik de står nå, så grafen følger punktene.
//!
//! **Egen modell.** Alle navn i modellen utenom `x` er konstanter som tilpasses, også et navn som
//! er et objekt i dokumentet (konstanten skygger det). Modellen må være lineær i konstantene; de
//! løses direkte med minste kvadrater (Q11 i docs/regresjon.md).

use skolecas_expr::Message;
use skolecas_expr::commands::{self, Arity, Op, Owner, RegressionOp};
use skolecas_expr::msg;
use skolecas_expr::{BinaryOp, BindVar, EmptyEnv, Env, Expr, Number, UnaryOp, eval_f64};
use skolecas_num::{
    Fit, exponential_regression, inverse_proportional_regression, linear_model, linear_regression,
    logarithmic_regression, logistic_regression, natural_exponential_regression,
    polynomial_regression, power_regression, proportional_regression, sine_regression,
};

use crate::construction::literal;
use crate::lists::{self, Literal};
use crate::symbolic::{self, Lookup};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    Proportional,
    Linear,
    InverseProportional,
    Polynomial,
    Exponential,
    NaturalExponential,
    Power,
    Logarithmic,
    Logistic,
    Sine,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    Fit(Model),
    RSquared,
}

/// Operasjonen i kommandoregisteret ([`skolecas_expr::commands`]) som utføres her.
fn command(op: RegressionOp) -> Command {
    match op {
        RegressionOp::Proportional => Command::Fit(Model::Proportional),
        RegressionOp::Linear => Command::Fit(Model::Linear),
        RegressionOp::InverseProportional => Command::Fit(Model::InverseProportional),
        RegressionOp::Polynomial => Command::Fit(Model::Polynomial),
        RegressionOp::Exponential => Command::Fit(Model::Exponential),
        RegressionOp::NaturalExponential => Command::Fit(Model::NaturalExponential),
        RegressionOp::Power => Command::Fit(Model::Power),
        RegressionOp::Logarithmic => Command::Fit(Model::Logarithmic),
        RegressionOp::Logistic => Command::Fit(Model::Logistic),
        RegressionOp::Sine => Command::Fit(Model::Sine),
        RegressionOp::Custom => Command::Fit(Model::Custom),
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
    if model == Model::Custom {
        let (data, _) = custom_parts(args)?;
        return Ok((custom_points(data)?, 0));
    }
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

/// Datapunktene og modellen i `RegModell`: modellen står etter semikolonet, eller sist.
pub(crate) fn custom_parts(args: &[Expr]) -> Result<(&[Expr], &Expr), Message> {
    match Expr::call_groups("", args) {
        (data, Some([model])) if !data.is_empty() => Ok((data, model)),
        (main, None)
            if main.len() >= 2
                && let Some((model, data)) = main.split_last() =>
        {
            Ok((data, model))
        }
        _ => Err(msg!("fit.customForm")),
    }
}

/// Datapunktene foran modellen: punkter, en liste med punkter, eller x-liste og y-liste.
fn custom_points(data: &[Expr]) -> Result<Vec<(f64, f64)>, Message> {
    if data.iter().all(is_point) {
        data.iter()
            .map(|p| match p {
                Expr::Tuple(v) => Ok((coordinate(&v[0])?, coordinate(&v[1])?)),
                _ => Err(msg!("list.needsPoints")),
            })
            .collect()
    } else {
        self::data(data)
    }
}

/// Tilpass en av de faste modellene til argumentene, der alle navn er satt inn.
fn fit(model: Model, args: &[Expr]) -> Result<Fit, Message> {
    let (points, degree) = points(model, args)?;
    match model {
        Model::Proportional => proportional_regression(&points),
        Model::Linear => linear_regression(&points),
        Model::InverseProportional => inverse_proportional_regression(&points),
        Model::Polynomial => polynomial_regression(&points, degree),
        Model::Exponential => exponential_regression(&points),
        Model::NaturalExponential => natural_exponential_regression(&points),
        Model::Power => power_regression(&points),
        Model::Logarithmic => logarithmic_regression(&points),
        Model::Logistic => logistic_regression(&points),
        Model::Sine => sine_regression(&points),
        Model::Custom => unreachable!("egen modell tilpasses i custom_expression"),
    }
    .map_err(|e| e.message())
}

/// Verdiene til konstantene og variabelen når en egen modell regnes ut. Regnes i radianer, som
/// tilpasningen.
struct Values<'a> {
    names: &'a [String],
    values: &'a [f64],
    var: &'a str,
    x: f64,
}

impl Env for Values<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        if name == self.var {
            return Some(self.x);
        }
        self.names.iter().position(|n| n == name).map(|i| self.values[i])
    }
}

/// Konstantene i en egen modell: alle navn utenom variabelen.
pub(crate) fn constants(model: &Expr, var: &str) -> Vec<String> {
    model.free_symbols().into_iter().filter(|n| n != var).collect()
}

/// Elevens egen modell tilpasset dataene: konstantene løst med minste kvadrater og satt inn.
fn custom_expression(args: &[Expr], var: &str) -> Result<Expr, Message> {
    let (data, model) = custom_parts(args)?;
    let points = custom_points(data)?;
    let names = constants(model, var);
    if names.is_empty() {
        return Err(msg!("fit.noConstants", variable = var));
    }
    let at = |values: &[f64], x: f64| {
        eval_f64(model, &Values { names: &names, values, var, x }).unwrap_or(f64::NAN)
    };
    let zero = vec![0.0; names.len()];
    let offset: Vec<f64> = points.iter().map(|p| at(&zero, p.0)).collect();
    let columns: Vec<Vec<f64>> = (0..names.len())
        .map(|k| {
            let mut unit = zero.clone();
            unit[k] = 1.0;
            points.iter().zip(&offset).map(|(p, o)| at(&unit, p.0) - o).collect()
        })
        .collect();
    if let Some(i) = (0..points.len())
        .find(|&i| !offset[i].is_finite() || columns.iter().any(|c| !c[i].is_finite()))
    {
        return Err(msg!("fit.modelUndefined", x = points[i].0));
    }
    // Lineær i konstantene: verdien for et valg av konstanter er summen av leddene.
    let linear_at = |values: &[f64]| {
        points.iter().enumerate().all(|(i, p)| {
            let parts = (0..names.len()).map(|k| values[k] * columns[k][i]);
            let expected = offset[i] + parts.clone().sum::<f64>();
            let size = offset[i].abs() + parts.map(f64::abs).sum::<f64>();
            (at(values, p.0) - expected).abs() <= 1e-9 * size.max(1e-300)
        })
    };
    let not_linear = || msg!("fit.notLinear", names = names.join(", "));
    // Spredte valg med begge fortegn, små og store tall og desimaler avslører de fleste ledd som
    // `a^2` eller `abs(a + 3)`; nabokonstantene får motsatt fortegn.
    for trial in [0.7, -2.3, -7.9, 13.7, -0.37, 101.3, -997.1] {
        let values: Vec<f64> = (0..names.len())
            .map(|k| {
                let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
                sign * trial * (1.0 + 0.61 * k as f64)
            })
            .collect();
        if !linear_at(&values) {
            return Err(not_linear());
        }
    }
    let found = linear_model(&points, &offset, &columns).map_err(|e| e.message())?;
    // Og i løsningen selv: ellers er kurven som tegnes, ikke den som ble tilpasset
    // (`abs(a + 5000) x` ser lineær ut for alle valgene over).
    if !linear_at(&found) {
        return Err(not_linear());
    }
    let values = names
        .iter()
        .zip(found)
        .map(|(n, v)| Ok((n.clone(), literal(v).map_err(|e| e.message())?)))
        .collect::<Result<Vec<_>, Message>>()?;
    let filled = symbolic::rewrite(model, &|e| match e {
        Expr::Symbol(s) => values.iter().find(|(n, _)| n == s).map(|(_, v)| v.clone()),
        _ => None,
    });
    Ok(with_minus(&tidy(&filled)?))
}

/// `u + (−v)` skrevet `u − v`, også `u + (−v)·w`.
fn with_minus(expr: &Expr) -> Expr {
    let inner = expr.map_children(with_minus);
    let Expr::Binary { op: BinaryOp::Add, lhs, rhs } = &inner else { return inner };
    let positive = match rhs.as_ref() {
        Expr::Unary { op: UnaryOp::Neg, expr } => Some(expr.as_ref().clone()),
        Expr::Binary { op: BinaryOp::Mul, lhs: factor, rhs: rest } => match factor.as_ref() {
            Expr::Unary { op: UnaryOp::Neg, expr } => {
                Some(Expr::binary(BinaryOp::Mul, expr.as_ref().clone(), rest.as_ref().clone()))
            }
            _ => None,
        },
        _ => None,
    };
    match positive {
        Some(v) => Expr::binary(BinaryOp::Sub, lhs.as_ref().clone(), v),
        None => inner,
    }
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
    if model == Model::Custom {
        return custom_expression(args, var);
    }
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
