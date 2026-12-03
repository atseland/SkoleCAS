//! Statistikk og regresjon for tall i regnearket.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::format::round_significant;
use skolecas_expr::{Expr, Number, to_latex, to_text};
use skolecas_geo::spreadsheet::CellRange;
use skolecas_num::{
    Fit, RegressionError, exponential_regression, histogram_equal_width, linear_regression,
    logarithmic_regression, logistic_regression, mean, polynomial_regression, power_regression,
    quartiles, stddev_population, stddev_sample, sum,
};

use crate::format::decimal_text;
use crate::sheet::{arguments, encode, list_of_cells, numeric_rows, parse_range, sheet_error};
use crate::{ErrorDto, Host, Session, ValueDto};

/// Antall punkter modellkurven tegnes med.
const SAMPLES: usize = 200;
/// Gjeldende siffer i formelen som vises.
const FORMULA_DIGITS: usize = 5;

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
    let code = match e {
        RegressionError::TooFewPoints => "statsTooFew",
        RegressionError::NotPositive => "statsNotPositive",
        _ => "statsNoFit",
    };
    sheet_error(code, &format!("Regresjonen mislyktes: {e}."))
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

/// Avrund tallene i en formel til visning.
fn rounded(expr: &mut Expr) {
    match expr {
        Expr::Number(n) => {
            let value = n.to_f64();
            let short: f64 = format!("{value:.*e}", FORMULA_DIGITS - 1).parse().unwrap_or(value);
            let number = if short.fract() == 0.0 && short.abs() < 1e15 {
                Some(Number::from(short as i64))
            } else {
                Number::decimal(short)
            };
            if let Some(number) = number {
                *n = number;
            }
        }
        Expr::Unary { expr, .. } => rounded(expr),
        Expr::Binary { lhs, rhs, .. } => {
            rounded(lhs);
            rounded(rhs);
        }
        Expr::Call { args, .. } => args.iter_mut().for_each(rounded),
        _ => {}
    }
}

fn model_expr(fit: &Fit) -> Result<Expr, ErrorDto> {
    fit.curve.to_expr("x").ok_or_else(|| regression_error(RegressionError::NoFit))
}

fn two_columns(range: &str) -> Result<CellRange, ErrorDto> {
    let range = parse_range(range)?;
    if range.width() == 2 {
        Ok(range)
    } else {
        Err(sheet_error("sheetTwoColumns", "Merk to kolonner: x-verdier og y-verdier."))
    }
}

impl Session {
    fn points_in(&self, range: CellRange) -> Vec<(f64, f64)> {
        numeric_rows(self.construction().sheet(), range).iter().map(|r| (r[0].1, r[1].1)).collect()
    }

    /// Nøkkeltall og histogram for alle tallene i et område.
    pub fn stats_one(&self, range: &str) -> Result<OneVariable, ErrorDto> {
        let _format = self.format_scope();
        let data = self.construction().sheet().column_values(parse_range(range)?);
        let none = || sheet_error("sheetNoNumbers", "Merkingen har ingen tall.");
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
        let mut shown = model_expr(&fit)?;
        rounded(&mut shown);
        let formula = Expr::equation(Expr::symbol("y"), shown);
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

    /// Legg modellen og punktene inn i konstruksjonen som ett angresteg. Gir id-ene til listen og
    /// funksjonen.
    pub fn stats_to_graphics(&mut self, range: &str, model: Model) -> Result<Vec<u64>, ErrorDto> {
        let range = two_columns(range)?;
        let fit = fit(&self.points_in(range), model)?;
        let curve = model_expr(&fit)?;
        let list = list_of_cells(self.construction().sheet(), range, true)?;
        self.construction_mut()
            .transaction(|c| {
                let mut ids = c.input(list)?;
                ids.extend(c.input(curve)?);
                Ok(ids.into_iter().map(|id| id.0).collect())
            })
            .map_err(|e| crate::errors::geo_error(&e, None))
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

pub(crate) fn call(host: &mut Host, command: &str, args: Value) -> Result<Value, String> {
    let s = &mut host.session;
    match command {
        "stats_one" => encode(StatsReply::from(s.stats_one(&arguments::<Range>(args)?.range))),
        "stats_regression" => {
            let a: Fitting = arguments(args)?;
            encode(StatsReply::from(s.stats_regression(&a.range, a.model)))
        }
        "stats_to_graphics" => {
            let a: Fitting = arguments(args)?;
            encode(StatsReply::from(s.stats_to_graphics(&a.range, a.model)))
        }
        other => Err(format!("ukjent kommando «{other}»")),
    }
}
