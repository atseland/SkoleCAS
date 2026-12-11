//! Statistikk og regresjon for tall i regnearket.

use crate::wire::{arguments, reply};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::Message;
use skolecas_expr::format::round_significant;
use skolecas_expr::msg;
use skolecas_expr::{BindVar, EmptyEnv, Expr, Number, eval_f64, to_latex, to_text};
use skolecas_geo::spreadsheet::CellRange;
use skolecas_num::{
    Fit, RegressionError, exponential_regression, histogram_equal_width, linear_regression,
    logarithmic_regression, logistic_regression, mean, polynomial_regression, power_regression,
    quartiles, stddev_population, stddev_sample, sum,
};

use crate::format::decimal_text;
use crate::sheet::{list_of_cells, numeric_rows, parse_range};
use crate::{ErrorDto, Host, Session, ValueDto};

/// Begynnelsen på navnet punktene fra en regresjon får; ordet er det samme på alle språkene.
const DATA_NAME: &str = "data";
/// Antall punkter modellkurven tegnes med.
const SAMPLES: usize = 200;
/// Færrest gjeldende siffer i koeffisientene i en regresjonsformel.
const FORMULA_DIGITS: usize = 5;
/// Flest siffer formelen får før den står uavrundet.
const MAX_FORMULA_DIGITS: usize = 15;
/// Så mye kan den avrundede modellen bomme på den uavrundede i et punkt, som andel av spredningen
/// i y-verdiene.
const FORMULA_TOLERANCE: f64 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Model {
    Linear,
    Polynomial2,
    Polynomial3,
    Polynomial4,
    Exponential,
    Power,
    Logarithmic,
    Logistic,
}

/// Et nøkkeltall; grensesnittet oversetter `key`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatRow {
    pub key: &'static str,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BinDto {
    pub start: f64,
    pub end: f64,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OneVariable {
    pub rows: Vec<StatRow>,
    /// Minimum, nedre kvartil, median, øvre kvartil og maksimum.
    pub five: [f64; 5],
    pub bins: Vec<BinDto>,
    /// Tallene under diagrammene: venstre og høyre ende av aksen, og medianen.
    pub labels: PlotLabels,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlotLabels {
    pub low: String,
    pub high: String,
    pub median: String,
}

/// Ytterpunktene til punktene, slik aksene i spredningsplottet merkes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AxisEnds {
    pub x0: String,
    pub x1: String,
    pub y0: String,
    pub y1: String,
}

/// Gjeldende siffer i merkene på diagrammene.
const LABEL_DIGITS: u8 = 4;

/// Et merke på et diagram: kort, men aldri finere enn dokumentets avrunding.
fn mark(value: f64) -> String {
    decimal_text(round_significant(value, LABEL_DIGITS))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Regression {
    pub formula: ValueDto,
    /// Forklaringsgraden R² som tekst; `?` når den er udefinert.
    pub r2: String,
    pub points: Vec<[f64; 2]>,
    /// Modellen over x-intervallet til punktene.
    pub curve: Vec<[f64; 2]>,
    pub ends: AxisEnds,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum StatsReply<T> {
    Ok { result: T },
    Error { error: ErrorDto },
}

impl<T> From<Result<T, ErrorDto>> for StatsReply<T> {
    fn from(r: Result<T, ErrorDto>) -> Self {
        match r {
            Ok(result) => StatsReply::Ok { result },
            Err(error) => StatsReply::Error { error },
        }
    }
}

fn regression_error(e: RegressionError) -> ErrorDto {
    match e {
        RegressionError::TooFewPoints => msg!("statsTooFew"),
        RegressionError::NotPositive => msg!("statsNotPositive"),
        _ => msg!("statsNoFit"),
    }
    .into()
}

fn fit(points: &[(f64, f64)], model: Model) -> Result<Fit, ErrorDto> {
    match model {
        Model::Linear => linear_regression(points),
        Model::Polynomial2 => polynomial_regression(points, 2),
        Model::Polynomial3 => polynomial_regression(points, 3),
        Model::Polynomial4 => polynomial_regression(points, 4),
        Model::Exponential => exponential_regression(points),
        Model::Power => power_regression(points),
        Model::Logarithmic => logarithmic_regression(points),
        Model::Logistic => logistic_regression(points),
    }
    .map_err(regression_error)
}

/// Avrund tallene i en formel til `digits` gjeldende siffer.
fn rounded(expr: &mut Expr, digits: usize) {
    match expr {
        Expr::Number(n) => {
            let value = n.to_f64();
            let short: f64 = format!("{value:.*e}", digits - 1).parse().unwrap_or(value);
            let number = if short.fract() == 0.0 && short.abs() < 1e15 {
                Some(Number::from(short as i64))
            } else {
                Number::decimal(short)
            };
            if let Some(number) = number {
                *n = number;
            }
        }
        Expr::Unary { expr, .. } => rounded(expr, digits),
        Expr::Binary { lhs, rhs, .. } => {
            rounded(lhs, digits);
            rounded(rhs, digits);
        }
        Expr::Call { args, .. } => args.iter_mut().for_each(|a| rounded(a, digits)),
        _ => {}
    }
}

fn model_expr(fit: &Fit) -> Result<Expr, ErrorDto> {
    fit.curve.to_expr("x").ok_or_else(|| regression_error(RegressionError::NoFit))
}

/// Formelen slik den vises og legges i grafikken: avrundet til så få siffer som mulig uten at den
/// slutter å passe. Store x-verdier, som årstall, trenger flere.
fn formula(fit: &Fit, points: &[(f64, f64)]) -> Result<Expr, ErrorDto> {
    let full = model_expr(fit)?;
    let (low, high, size) =
        points.iter().fold((f64::INFINITY, f64::NEG_INFINITY, 0.0f64), |(low, high, size), p| {
            (low.min(p.1), high.max(p.1), size.max(p.1.abs()))
        });
    let spread = if high > low { high - low } else { size };
    let tolerance = FORMULA_TOLERANCE * spread;
    let fits = |expr: &Expr| {
        points.iter().all(|&(x, _)| {
            let env = BindVar { name: "x", value: x, parent: &EmptyEnv };
            let predicted = fit.curve.predict(x);
            !predicted.is_finite()
                || eval_f64(expr, &env).is_ok_and(|v| (v - predicted).abs() <= tolerance)
        })
    };
    let short = (FORMULA_DIGITS..=MAX_FORMULA_DIGITS)
        .map(|digits| {
            let mut expr = full.clone();
            rounded(&mut expr, digits);
            expr
        })
        .find(|expr| fits(expr));
    Ok(short.unwrap_or(full))
}

fn two_columns(range: &str) -> Result<CellRange, ErrorDto> {
    let range = parse_range(range)?;
    if range.width() == 2 { Ok(range) } else { Err(ErrorDto::from(msg!("sheetTwoColumns"))) }
}

impl Session {
    fn points_in(&self, range: CellRange) -> Vec<(f64, f64)> {
        numeric_rows(self.construction().sheet(), range).iter().map(|r| (r[0].1, r[1].1)).collect()
    }

    /// Nøkkeltall og histogram for alle tallene i et område.
    pub fn stats_one(&self, range: &str) -> Result<OneVariable, ErrorDto> {
        let _format = self.format_scope();
        let data = self.construction().sheet().column_values(parse_range(range)?);
        let none = || ErrorDto::from(msg!("sheetNoNumbers"));
        let q = quartiles(&data).ok_or_else(none)?;
        let text = |v: Option<f64>| v.map_or_else(|| "?".to_owned(), decimal_text);
        let rows = [
            ("n", Some(data.len() as f64)),
            ("mean", mean(&data)),
            ("sum", Some(sum(&data))),
            ("stdSample", stddev_sample(&data)),
            ("stdPopulation", stddev_population(&data)),
            ("min", Some(q.min)),
            ("q1", Some(q.q1)),
            ("median", Some(q.median)),
            ("q3", Some(q.q3)),
            ("max", Some(q.max)),
        ]
        .into_iter()
        .map(|(key, v)| StatRow { key, value: text(v) })
        .collect();
        // Sturges' regel.
        let classes = ((data.len() as f64).log2().ceil() as usize + 1).clamp(1, 20);
        let bins: Vec<BinDto> = histogram_equal_width(&data, classes)
            .unwrap_or_default()
            .into_iter()
            .map(|b| BinDto { start: b.start, end: b.end, count: b.count })
            .collect();
        let labels = PlotLabels {
            low: mark(bins.first().map_or(q.min, |b| b.start)),
            high: mark(bins.last().map_or(q.max, |b| b.end)),
            median: mark(q.median),
        };
        Ok(OneVariable { rows, five: [q.min, q.q1, q.median, q.q3, q.max], bins, labels })
    }

    /// Tilpass en modell til punktene i to kolonner.
    pub fn stats_regression(&self, range: &str, model: Model) -> Result<Regression, ErrorDto> {
        let _format = self.format_scope();
        let points = self.points_in(two_columns(range)?);
        let fit = fit(&points, model)?;
        let formula = Expr::equation(Expr::symbol("y"), formula(&fit, &points)?);
        let (lo, hi) = points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let (bottom, top) = points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.1), b.max(p.1)));
        let ends = AxisEnds { x0: mark(lo), x1: mark(hi), y0: mark(bottom), y1: mark(top) };
        let curve = skolecas_num::linspace(lo, hi, SAMPLES)
            .into_iter()
            .map(|x| [x, fit.curve.predict(x)])
            .filter(|p| p[1].is_finite())
            .collect();
        Ok(Regression {
            formula: ValueDto { text: to_text(&formula), latex: to_latex(&formula) },
            r2: decimal_text(fit.r_squared),
            points: points.into_iter().map(|(x, y)| [x, y]).collect(),
            curve,
            ends,
        })
    }

    /// Legg modellen og punktene inn i konstruksjonen som ett angresteg. Listen heter `data1`,
    /// `data2` og så videre. Gir id-ene til listen og funksjonen.
    #[expect(
        clippy::expect_used,
        reason = "søket går gjennom uendelig mange navn, og bare endelig mange er tatt"
    )]
    pub fn stats_to_graphics(&mut self, range: &str, model: Model) -> Result<Vec<u64>, ErrorDto> {
        let range = two_columns(range)?;
        let points = self.points_in(range);
        let curve = formula(&fit(&points, model)?, &points)?;
        let list = list_of_cells(self.construction().sheet(), range, true)?;
        let name = (1..)
            .map(|n| format!("{DATA_NAME}{n}"))
            .find(|n| self.construction().find(n).is_none())
            .expect("uendelig mange navn");
        let list = Expr::assign(name, None, list);
        self.construction_mut()
            .transaction(|c| {
                let mut ids = c.input(list)?;
                ids.extend(c.input(curve)?);
                Ok(ids.into_iter().map(|id| id.0).collect())
            })
            .map_err(|e| crate::errors::geo_error(&e, None).into())
    }
}

#[derive(Deserialize)]
struct Range {
    range: String,
}

#[derive(Deserialize)]
struct Fitting {
    range: String,
    model: Model,
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("stats_")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    let s = &mut host.session;
    match command {
        "stats_one" => reply(StatsReply::from(s.stats_one(&arguments::<Range>(args)?.range))),
        "stats_regression" => {
            let a: Fitting = arguments(args)?;
            reply(StatsReply::from(s.stats_regression(&a.range, a.model)))
        }
        "stats_to_graphics" => {
            let a: Fitting = arguments(args)?;
            reply(StatsReply::from(s.stats_to_graphics(&a.range, a.model)))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
