//! Sannsynlighetspanelet: fordelinger med parametre, sannsynligheten for et intervall (begge
//! veier), graf og tabell, og panelets tilstand i dokumentet.
//!
//! Grensesnittet sender tekstene slik de står i feltene og får tilbake alt det skal vise.
//! Feltene kan inneholde uttrykk (`1/3`, `95 %`, navnet på en glider); desimaltegnet er punktum.

mod chart;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::{Expr, find_decimal_comma};
use skolecas_geo::Construction;
use skolecas_num::{
    Binomial, ChiSquared, Continuous, Discrete, DistributionFamily, Exponential, Hypergeometric,
    Normal, Poisson, StudentT, Uniform, distribution_command,
};

use skolecas_expr::format::significant_text;

use crate::format::decimal_text;
use crate::hypothesis::TestSettings;
use crate::{CasMode, Session};

/// Nøkkelen panelet har i konstruksjonen.
pub(crate) const PANEL: &str = "probability";
/// Største tillatte lagrede tilstand.
const MAX_STATE: usize = 300_000;

/// Hvilket intervall det spørres om.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// P(X ≤ b)
    #[default]
    Left,
    /// P(a ≤ X ≤ b)
    Between,
    /// P(X ≥ a)
    Right,
}

/// En av grensene i intervallet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BoundKey {
    A,
    B,
}

impl BoundKey {
    fn other(self) -> BoundKey {
        match self {
            BoundKey::A => BoundKey::B,
            BoundKey::B => BoundKey::A,
        }
    }
}

impl Mode {
    /// Grensene modusen bruker.
    fn bounds(self) -> &'static [BoundKey] {
        match self {
            Mode::Left => &[BoundKey::B],
            Mode::Between => &[BoundKey::A, BoundKey::B],
            Mode::Right => &[BoundKey::A],
        }
    }
}

/// Det brukeren har valgt og skrevet i panelet. Lagres i dokumentet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub distribution: String,
    /// Parametrene per fordeling, slik at de huskes når man bytter.
    pub params: BTreeMap<String, BTreeMap<String, String>>,
    pub mode: Mode,
    /// Nedre grense; tom tekst gir en passende standardverdi.
    pub a: String,
    /// Øvre grense.
    pub b: String,
    pub cumulative: bool,
    pub normal_approximation: bool,
    pub test: TestSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            distribution: "binomial".to_owned(),
            params: BTreeMap::new(),
            mode: Mode::default(),
            a: String::new(),
            b: String::new(),
            cumulative: false,
            normal_approximation: false,
            test: TestSettings::default(),
        }
    }
}

impl Settings {
    fn bound(&self, key: BoundKey) -> &str {
        match key {
            BoundKey::A => &self.a,
            BoundKey::B => &self.b,
        }
    }

    fn bound_mut(&mut self, key: BoundKey) -> &mut String {
        match key {
            BoundKey::A => &mut self.a,
            BoundKey::B => &mut self.b,
        }
    }
}

/// En feil i ett felt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
    /// Koden grensesnittet oversetter, når meldingen har en.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

pub(crate) fn field_error(field: &str, message: impl Into<String>) -> FieldError {
    FieldError { field: field.to_owned(), message: message.into(), code: None, name: None }
}

/// Feilen for et felt som ikke lar seg lese som et tall: forklaringen om desimaltegn når det er
/// et komma som er årsaken, ellers `otherwise`.
pub(crate) fn unread(
    c: &Construction,
    field: &str,
    text: &str,
    otherwise: impl Into<String>,
) -> FieldError {
    let comma = c.parse(text.trim()).err().filter(|e| e.decimal_comma().is_some());
    match comma {
        Some(e) => FieldError {
            code: Some("decimalComma"),
            name: e.decimal_comma().map(str::to_owned),
            ..field_error(field, e.message.clone())
        },
        None => field_error(field, otherwise),
    }
}

/// En parameter slik den vises, med grensene til glideren.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parameter {
    pub key: &'static str,
    pub symbol: &'static str,
    pub text: String,
    /// `None` når teksten ikke er et tall.
    pub value: Option<f64>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// En grense i intervallet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bound {
    /// `None` når grensen er uendelig.
    pub value: Option<f64>,
    pub text: String,
    /// Ett steg med piltastene.
    pub step: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moments {
    pub mean: String,
    pub variance: String,
    pub deviation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Approximation {
    pub probability: f64,
    pub text: String,
    pub mean: String,
    pub deviation: String,
    /// Er variansen stor nok (minst 5) til at tilnærmingen er rimelig?
    pub reasonable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub a: Bound,
    pub b: Bound,
    /// F.eks. `P(2 ≤ X ≤ 5)`.
    pub expression: String,
    pub probability: f64,
    pub probability_text: String,
    pub percent_text: String,
    /// Grensene ble regnet ut fra en oppgitt sannsynlighet.
    pub solved: bool,
    /// Sannsynligheten kunne ikke treffes eksakt (diskrete fordelinger).
    pub inexact: bool,
    pub approximation: Option<Approximation>,
    /// Kommandoen som gir samme verdi i algebrafeltet; bare `P(X ≤ b)` har en.
    pub command: Option<String>,
    pub chart: chart::Chart,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Computed {
    pub distribution: &'static str,
    pub discrete: bool,
    pub params: Vec<Parameter>,
    pub moments: Option<Moments>,
    pub error: Option<FieldError>,
    pub result: Option<Outcome>,
}

// ---- Eldre dokumenter -------------------------------------------------------------------------

/// Feltene i panelet slik et dokument har lagret dem, med desimalkomma skrevet om til punktum.
/// Eldre dokumenter godtok komma som desimaltegn, og de skal gi de samme tallene.
pub(crate) fn with_points(mut state: Value) -> Value {
    let bracketed = |text: &str| text.contains(['(', '[', '{']);
    let single = |value: &mut Value| {
        if let Value::String(text) = value
            && !bracketed(text)
        {
            *text = text.replace(',', ".");
        }
    };
    // I en liste skiller komma også leddene; bare et ledd med ett komma mellom sifre var et tall.
    let list = |value: &mut Value| {
        let Value::String(text) = value else { return };
        *text = text
            .split_inclusive(|c: char| c.is_whitespace() || c == ';')
            .map(|word| {
                let end = word.trim_end_matches(|c: char| c.is_whitespace() || c == ';').len();
                let (token, separator) = word.split_at(end);
                let core = token.trim_end_matches(',');
                let decimal = !bracketed(core)
                    && core.matches(',').count() == 1
                    && find_decimal_comma(core).is_some();
                match decimal {
                    true => {
                        format!("{}{}{separator}", core.replace(',', "."), &token[core.len()..])
                    }
                    false => word.to_owned(),
                }
            })
            .collect();
    };
    for key in ["a", "b"] {
        state.get_mut(key).map(single);
    }
    if let Some(families) = state.get_mut("params").and_then(Value::as_object_mut) {
        for values in families.values_mut().filter_map(Value::as_object_mut) {
            values.values_mut().for_each(single);
        }
    }
    if let Some(test) = state.get_mut("test") {
        test.get_mut("alpha").map(single);
        if let Some(fields) = test.get_mut("fields").and_then(Value::as_object_mut) {
            for (key, value) in fields {
                let listed = key.starts_with("data")
                    || ["observed", "expected", "table"].contains(&key.as_str());
                if listed { list(value) } else { single(value) }
            }
        }
    }
    state
}

// ---- Tall -------------------------------------------------------------------------------------

/// Tallet i et felt, skrevet med punktum som desimaltegn.
pub(crate) fn number(c: &Construction, text: &str) -> Option<f64> {
    let expr = c.parse(text.trim()).ok()?;
    c.eval(&expr).ok().filter(|v| !v.is_nan())
}

/// Desimaltekst med høyst `digits` gjeldende siffer.
pub(crate) fn significant(value: f64, digits: u8) -> String {
    significant_text(value, digits)
}

/// En sannsynlighet: seks desimaler, og tierpotens for de aller minste.
pub(crate) fn probability_text(p: f64) -> String {
    if p != 0.0 && p.abs() < 1e-4 {
        significant(p, 4)
    } else {
        // Slingringsmonnet runder eksakte halvveisverdier (0,9453125) opp, slik man gjør for
        // hånd, selv når regnefeilen har lagt dem en hårsbredd under.
        decimal_text((p * 1e6 + 1e-6).round() / 1e6)
    }
}

pub(crate) fn percent_text(p: f64) -> String {
    format!("{} %", significant(100.0 * p, 4))
}

// ---- Fordelingene -----------------------------------------------------------------------------

struct Slot {
    key: &'static str,
    symbol: &'static str,
    default: f64,
    min: f64,
    max: f64,
    step: f64,
}

const fn slot(
    key: &'static str,
    symbol: &'static str,
    default: f64,
    min: f64,
    max: f64,
    step: f64,
) -> Slot {
    Slot { key, symbol, default, min, max, step }
}

struct Family {
    kind: DistributionFamily,
    slots: &'static [Slot],
}

/// Glidere og standardverdier per familie; navn og kommandoer eies av `skolecas-num`.
const FAMILIES: &[Family] = &[
    Family {
        kind: DistributionFamily::Binomial,
        slots: &[slot("n", "n", 10.0, 1.0, 100.0, 1.0), slot("p", "p", 0.5, 0.0, 1.0, 0.01)],
    },
    Family {
        kind: DistributionFamily::Hypergeometric,
        slots: &[
            slot("population", "N", 50.0, 1.0, 200.0, 1.0),
            slot("successes", "M", 20.0, 0.0, 50.0, 1.0),
            slot("draws", "n", 10.0, 0.0, 50.0, 1.0),
        ],
    },
    Family {
        kind: DistributionFamily::Poisson,
        slots: &[slot("lambda", "λ", 4.0, 0.1, 30.0, 0.1)],
    },
    Family {
        kind: DistributionFamily::Normal,
        slots: &[slot("mu", "μ", 0.0, -10.0, 10.0, 0.1), slot("sigma", "σ", 1.0, 0.1, 10.0, 0.1)],
    },
    Family {
        kind: DistributionFamily::Uniform,
        slots: &[slot("low", "a", 0.0, -10.0, 10.0, 0.1), slot("high", "b", 1.0, -10.0, 10.0, 0.1)],
    },
    Family {
        kind: DistributionFamily::Exponential,
        slots: &[slot("lambda", "λ", 1.0, 0.1, 10.0, 0.1)],
    },
    Family {
        kind: DistributionFamily::StudentT,
        slots: &[slot("df", "df", 10.0, 1.0, 100.0, 1.0)],
    },
    Family {
        kind: DistributionFamily::ChiSquared,
        slots: &[slot("df", "df", 4.0, 1.0, 60.0, 1.0)],
    },
];

pub(crate) enum Model {
    Discrete(Box<dyn Discrete>),
    Continuous { family: &'static str, d: Box<dyn Continuous> },
}

fn whole(value: f64, max: f64) -> Option<u64> {
    (value.fract() == 0.0 && value >= 0.0 && value <= max).then_some(value as u64)
}

/// Lag fordelingen, eller si hvilken parameter som er ugyldig.
fn model(family: &'static str, v: &[f64]) -> Result<Model, FieldError> {
    let discrete = |d: Box<dyn Discrete>| Ok(Model::Discrete(d));
    let continuous = |d: Box<dyn Continuous>| Ok(Model::Continuous { family, d });
    let positive = |key: &str, symbol: &str, x: f64| {
        if x > 0.0 && x <= 1e9 {
            Ok(x)
        } else {
            Err(field_error(key, format!("{symbol} må være større enn 0 og høyst 10^9.")))
        }
    };
    let moderate = |key: &str, symbol: &str, x: f64| {
        if x.abs() <= 1e12 {
            Ok(x)
        } else {
            Err(field_error(key, format!("{symbol} må være et endelig tall.")))
        }
    };
    match (family, v) {
        ("binomial", &[n, p]) => {
            let n = whole(n, 1e9)
                .ok_or_else(|| field_error("n", "n må være et helt tall fra 0 til 10^9."))?;
            let d = Binomial::new(n, p)
                .ok_or_else(|| field_error("p", "p må være et tall fra 0 til 1."))?;
            discrete(Box::new(d))
        }
        ("hypergeometric", &[population, successes, draws]) => {
            let size = whole(population, 100_000.0).filter(|n| *n > 0).ok_or_else(|| {
                field_error("population", "N må være et helt tall fra 1 til 100 000.")
            })?;
            let part = |key: &str, symbol: &str, x: f64| {
                whole(x, population).ok_or_else(|| {
                    field_error(key, format!("{symbol} må være et helt tall fra 0 til N."))
                })
            };
            let successes = part("successes", "M", successes)?;
            let draws = part("draws", "n", draws)?;
            let d = Hypergeometric::new(size, successes, draws)
                .ok_or_else(|| field_error("population", "Ugyldige parametre."))?;
            discrete(Box::new(d))
        }
        ("poisson", &[lambda]) => {
            let d = Poisson::new(positive("lambda", "λ", lambda)?);
            discrete(Box::new(d.ok_or_else(|| field_error("lambda", "Ugyldig λ."))?))
        }
        ("normal", &[mu, sigma]) => {
            let mu = moderate("mu", "μ", mu)?;
            let sigma = if sigma > 0.0 && sigma <= 1e12 {
                sigma
            } else {
                return Err(field_error("sigma", "σ må være større enn 0."));
            };
            let d = Normal::new(mu, sigma);
            continuous(Box::new(d.ok_or_else(|| field_error("sigma", "Ugyldig σ."))?))
        }
        ("uniform", &[low, high]) => {
            let (low, high) = (moderate("low", "a", low)?, moderate("high", "b", high)?);
            let d = Uniform::new(low, high)
                .ok_or_else(|| field_error("high", "a må være mindre enn b."))?;
            continuous(Box::new(d))
        }
        ("exponential", &[lambda]) => {
            let d = Exponential::new(positive("lambda", "λ", lambda)?);
            continuous(Box::new(d.ok_or_else(|| field_error("lambda", "Ugyldig λ."))?))
        }
        ("studentT", &[df]) => {
            let d = StudentT::new(positive("df", "df", df)?);
            continuous(Box::new(d.ok_or_else(|| field_error("df", "Ugyldig df."))?))
        }
        ("chiSquared", &[df]) => {
            let d = ChiSquared::new(positive("df", "df", df)?);
            continuous(Box::new(d.ok_or_else(|| field_error("df", "Ugyldig df."))?))
        }
        _ => Err(field_error("distribution", "Ukjent fordeling.")),
    }
}

/// Utvid gliderens område så verdien får plass.
fn slider_range(slot: &Slot, value: f64) -> (f64, f64) {
    let round_up = |x: f64| {
        let unit = 10f64.powf(x.abs().max(1.0).log10().floor());
        (x.abs() / unit).ceil() * unit
    };
    let (mut min, mut max) = (slot.min, slot.max);
    if value.is_finite() && value > max {
        max = round_up(value * 1.5);
    }
    if value.is_finite() && value < min {
        min = if value < 0.0 { -round_up(value * 1.5) } else { 0.0 };
    }
    (min, max)
}

fn parameters(
    c: &Construction,
    family: &Family,
    settings: &Settings,
) -> (Vec<Parameter>, Option<FieldError>) {
    let written = settings.params.get(family.kind.id());
    let mut error = None;
    let mut out: Vec<Parameter> = family
        .slots
        .iter()
        .map(|slot| {
            let text = written
                .and_then(|w| w.get(slot.key))
                .filter(|t| !t.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| decimal_text(slot.default));
            let value = number(c, &text).filter(|v| v.is_finite());
            if value.is_none() && error.is_none() {
                let otherwise = format!("Skriv et tall for {}.", slot.symbol);
                error = Some(unread(c, slot.key, &text, otherwise));
            }
            let (min, max) = slider_range(slot, value.unwrap_or(slot.default));
            Parameter { key: slot.key, symbol: slot.symbol, text, value, min, max, step: slot.step }
        })
        .collect();
    // M og n kan ikke være større enn populasjonen.
    if family.kind == DistributionFamily::Hypergeometric
        && let Some(population) = out[0].value.filter(|n| *n >= 1.0)
    {
        for p in &mut out[1..] {
            p.max = population;
        }
    }
    (out, error)
}

fn moments(model: &Model) -> Moments {
    let (mean, variance) = match model {
        Model::Discrete(d) => (d.mean(), d.variance()),
        Model::Continuous { d, .. } => (d.mean(), d.variance()),
    };
    let text = |v: f64| if v.is_nan() { "–".to_owned() } else { significant(v, 6) };
    Moments { mean: text(mean), variance: text(variance), deviation: text(variance.sqrt()) }
}

// ---- Intervallet ------------------------------------------------------------------------------

/// Største heltall ≤ `x`, der verdier rett ved et heltall regnes som heltallet.
fn floor(x: f64) -> f64 {
    (x + 1e-9).floor()
}

fn ceil(x: f64) -> f64 {
    (x - 1e-9).ceil()
}

/// P(X ≤ x) for en diskret fordeling og en vilkårlig reell grense.
pub(crate) fn discrete_cdf(d: &dyn Discrete, x: f64) -> f64 {
    let (min, max) = d.support();
    // Langt ute i halen er svaret kjent, og så store tall skal ikke regnes ut.
    let far = max.map_or_else(|| d.mean() + 50.0 * d.variance().sqrt() + 100.0, |m| m as f64);
    if x >= far {
        1.0
    } else if x < min as f64 - 1e-9 {
        0.0
    } else {
        d.cdf(floor(x) as i64)
    }
}

/// P(X ≥ x) for en diskret fordeling og en vilkårlig reell grense.
fn discrete_upper(d: &dyn Discrete, x: f64) -> f64 {
    let (min, max) = d.support();
    if x <= min as f64 + 1e-9 {
        return 1.0;
    }
    if max.is_some_and(|m| x > m as f64 + 1e-9) || x == f64::INFINITY {
        return 0.0;
    }
    d.sf(ceil(x) as i64 - 1)
}

/// Største `a` med P(X ≥ a) ≥ p.
fn upper_bound(d: &dyn Discrete, p: f64) -> Option<i64> {
    let k = d.inverse_cdf(1.0 - p)?;
    let above = discrete_upper(d, (k + 1) as f64);
    Some(if above >= p * (1.0 - 1e-10) { k + 1 } else { k })
}

/// Grensene som gir sannsynligheten `p`. Tosidig deles resten likt på de to halene. For diskrete
/// fordelinger velges grensene slik at sannsynligheten blir minst `p` (så nær som mulig).
fn solve(model: &Model, mode: Mode, p: f64) -> Option<(Option<f64>, Option<f64>)> {
    let tail = (1.0 - p) / 2.0;
    Some(match model {
        Model::Discrete(d) => {
            let up = |p| upper_bound(d.as_ref(), p).map(|v| v as f64);
            let down = |p| d.inverse_cdf(p).map(|v| v as f64);
            match mode {
                Mode::Left => (None, Some(down(p)?)),
                Mode::Right => (Some(up(p)?), None),
                Mode::Between => (Some(up(1.0 - tail)?), Some(down(1.0 - tail)?)),
            }
        }
        Model::Continuous { d, .. } => {
            let q = |p| d.inverse_cdf(p).filter(|v| v.is_finite());
            match mode {
                Mode::Left => (None, Some(q(p)?)),
                Mode::Right => (Some(q(1.0 - p)?), None),
                Mode::Between => (Some(q(tail)?), Some(q(1.0 - tail)?)),
            }
        }
    })
}

/// Bredden på fordelingen, til å velge antall desimaler på grensene.
fn spread(model: &Model) -> f64 {
    let variance = match model {
        Model::Discrete(d) => d.variance(),
        Model::Continuous { d, .. } => d.variance(),
    };
    let sd = variance.sqrt();
    if sd.is_finite() && sd > 0.0 { sd } else { 1.0 }
}

/// Avrund til `digits` desimaler regnet i forhold til bredden: en normalfordeling med stor μ og
/// liten σ trenger like mange desimaler som standardfordelingen.
fn rounded(value: f64, spread: f64, digits: i32) -> f64 {
    let decimals = digits - spread.log10().floor() as i32;
    let unit = 10f64.powi(decimals.abs());
    let result =
        if decimals >= 0 { (value * unit).round() / unit } else { (value / unit).round() * unit };
    if result.is_finite() { result } else { value }
}

/// Standardgrensene: omtrent ett standardavvik på hver side av midten.
fn default_bounds(model: &Model) -> (f64, f64) {
    match model {
        Model::Discrete(d) => {
            let (min, max) = d.support();
            let (mean, sd) = (d.mean(), d.variance().sqrt());
            let clamp = |x: f64| x.max(min as f64).min(max.map_or(f64::MAX, |m| m as f64));
            (clamp((mean - sd).round()), clamp((mean + sd).round()))
        }
        Model::Continuous { family, d } => {
            let quantile = |p| d.inverse_cdf(p).unwrap_or(0.0);
            let (low, high) = match *family {
                "normal" => {
                    let (mean, sd) = (d.mean(), d.variance().sqrt());
                    (mean - sd, mean + sd)
                }
                "studentT" => (-1.0, 1.0),
                _ => (quantile(0.25), quantile(0.75)),
            };
            let width = spread(model);
            (rounded(low, width, 2), rounded(high, width, 2))
        }
    }
}

/// Ett steg med piltastene.
fn bound_step(model: &Model) -> f64 {
    match model {
        Model::Discrete(_) => 1.0,
        Model::Continuous { .. } => 10f64.powf((spread(model) / 10.0).log10().floor()),
    }
}

struct Interval {
    mode: Mode,
    /// Nedre grense slik den regnes med (`-∞` når den ikke brukes).
    low: f64,
    high: f64,
}

fn interval(
    c: &Construction,
    model: &Model,
    settings: &Settings,
    solved: Option<(Option<f64>, Option<f64>)>,
) -> Result<(Bound, Bound, Interval), FieldError> {
    let discrete = matches!(model, Model::Discrete(_));
    let step = bound_step(model);
    let defaults = default_bounds(model);
    let read = |field: &str, text: &str, solved: Option<f64>, default: f64| {
        if let Some(value) = solved {
            return Ok(value);
        }
        if text.trim().is_empty() {
            return Ok(default);
        }
        number(c, text).ok_or_else(|| unread(c, field, text, "Skriv et tall."))
    };
    let a = read("a", &settings.a, solved.and_then(|s| s.0), defaults.0)?;
    let b = read("b", &settings.b, solved.and_then(|s| s.1), defaults.1)?;
    let mode = settings.mode;
    if mode == Mode::Between && a > b {
        return Err(field_error("b", "Nedre grense må være mindre enn eller lik øvre grense."));
    }
    // Diskrete fordelinger tar bare heltall: avrund inn mot intervallet.
    let (a, b) = if discrete { (ceil(a), floor(b)) } else { (a, b) };
    let bound = |v: f64| Bound { value: v.is_finite().then_some(v), text: decimal_text(v), step };
    let (low, high) = match mode {
        Mode::Left => (f64::NEG_INFINITY, b),
        Mode::Between => (a, b),
        Mode::Right => (a, f64::INFINITY),
    };
    Ok((bound(a), bound(b), Interval { mode, low, high }))
}

fn probability(model: &Model, i: &Interval) -> f64 {
    let p = match model {
        Model::Discrete(d) => match i.mode {
            Mode::Left => discrete_cdf(d.as_ref(), i.high),
            Mode::Right => discrete_upper(d.as_ref(), i.low),
            Mode::Between if i.low > i.high => 0.0,
            Mode::Between => {
                let below = discrete_cdf(d.as_ref(), i.low - 1.0);
                if below > 0.5 {
                    discrete_upper(d.as_ref(), i.low) - discrete_upper(d.as_ref(), i.high + 1.0)
                } else {
                    discrete_cdf(d.as_ref(), i.high) - below
                }
            }
        },
        Model::Continuous { d, .. } => match i.mode {
            Mode::Left => d.cdf(i.high),
            Mode::Right => d.sf(i.low),
            Mode::Between => d.between(i.low, i.high),
        },
    };
    p.clamp(0.0, 1.0)
}

fn expression(mode: Mode, a: &Bound, b: &Bound) -> String {
    match mode {
        Mode::Left => format!("P(X ≤ {})", b.text),
        Mode::Between => format!("P({} ≤ X ≤ {})", a.text, b.text),
        Mode::Right => format!("P(X ≥ {})", a.text),
    }
}

/// Normaltilnærmingen med heltallskorreksjon.
fn approximation(d: &dyn Discrete, i: &Interval) -> Option<Approximation> {
    let (mean, variance) = (d.mean(), d.variance());
    let normal = Normal::new(mean, variance.sqrt())?;
    let (low, high) = (i.low - 0.5, i.high + 0.5);
    let p = match i.mode {
        Mode::Left => normal.cdf(high),
        Mode::Right => normal.sf(low),
        Mode::Between => normal.between(low, high),
    };
    Some(Approximation {
        probability: p,
        text: probability_text(p),
        mean: significant(mean, 6),
        deviation: significant(variance.sqrt(), 6),
        reasonable: variance >= 5.0,
    })
}

fn family(id: &str) -> &'static Family {
    FAMILIES.iter().find(|f| f.kind.id() == id).unwrap_or(&FAMILIES[0])
}

fn values(params: &[Parameter]) -> Vec<f64> {
    params.iter().filter_map(|p| p.value).collect()
}

/// F.eks. `Binomisk(10, 0.5, 3, sann)`, med parametrene slik de står i feltene.
fn command(family: &Family, params: &[Parameter], b: &Bound) -> String {
    let args: Vec<&str> = params.iter().map(|p| p.text.as_str()).collect();
    format!("{}({}, {}, sann)", family.kind.command(), args.join(", "), b.text)
}

/// Flytt en grense ett piltaststeg, klemt mot den andre grensen. Begge grensene modusen bruker
/// skrives ned, så den andre ikke følger standardverdien videre. `None` når det ikke finnes noe
/// tall å gå ut fra.
fn nudge(c: &Construction, settings: &Settings, key: BoundKey, up: bool) -> Option<Settings> {
    let family = family(&settings.distribution);
    let (params, error) = parameters(c, family, settings);
    if error.is_some() {
        return None;
    }
    let model = model(family.kind.id(), &values(&params)).ok()?;
    let defaults = default_bounds(&model);
    // Standardgrensen slik den vises: diskrete fordelinger runder inn mot intervallet.
    let default = |key: BoundKey| {
        let (value, inward): (f64, fn(f64) -> f64) = match key {
            BoundKey::A => (defaults.0, ceil),
            BoundKey::B => (defaults.1, floor),
        };
        if family.kind.discrete() { inward(value) } else { value }
    };
    let read = |key: BoundKey| {
        let text = settings.bound(key);
        let value = match text.trim() {
            "" => Some(default(key)),
            _ => number(c, text),
        };
        value.filter(|v| v.is_finite())
    };
    let step = bound_step(&model);
    let decimals = ((-step.log10()).ceil() + 2.0).clamp(0.0, 12.0) as usize;
    let moved = read(key)? + if up { step } else { -step };
    let mut value: f64 = format!("{moved:.decimals$}").parse().ok()?;
    if settings.mode == Mode::Between {
        value = match (key, read(key.other())) {
            (BoundKey::A, Some(limit)) => value.min(limit),
            (BoundKey::B, Some(limit)) => value.max(limit),
            (_, None) => value,
        };
    }
    let mut next = settings.clone();
    for &used in settings.mode.bounds() {
        if settings.bound(used).is_empty() {
            *next.bound_mut(used) = decimal_text(default(used));
        }
    }
    // `+ 0.0` gjør -0 til 0.
    *next.bound_mut(key) = crate::format::unrounded(|| decimal_text(value + 0.0));
    Some(next)
}

/// Regn ut alt panelet viser. `target` er en sannsynlighet grensene skal løses ut fra.
fn compute(c: &Construction, settings: &Settings, target: Option<&str>) -> Computed {
    let family = family(&settings.distribution);
    let (params, error) = parameters(c, family, settings);
    let mut computed = Computed {
        distribution: family.kind.id(),
        discrete: family.kind.discrete(),
        params,
        moments: None,
        error,
        result: None,
    };
    if computed.error.is_some() {
        return computed;
    }
    let model = match model(family.kind.id(), &values(&computed.params)) {
        Ok(model) => model,
        Err(e) => {
            computed.error = Some(e);
            return computed;
        }
    };
    computed.moments = Some(moments(&model));

    let mut wanted = None;
    let mut solved = None;
    if let Some(text) = target {
        match number(c, text).filter(|p| *p > 0.0 && *p < 1.0) {
            Some(p) => {
                solved = solve(&model, settings.mode, p);
                wanted = solved.is_some().then_some(p);
                if solved.is_none() {
                    computed.error =
                        Some(field_error("probability", "Fant ingen grense for sannsynligheten."));
                }
            }
            None => {
                computed.error = Some(unread(
                    c,
                    "probability",
                    text,
                    "Sannsynligheten må være større enn 0 og mindre enn 1.",
                ));
            }
        }
    }
    // En løst grense skrives avrundet; sannsynligheten regnes ut fra det som vises.
    let solved = solved.map(|(a, b)| {
        let (discrete, width) = (computed.discrete, spread(&model));
        let shown = |v: f64| if discrete { v } else { rounded(v, width, 6) };
        (a.map(shown), b.map(shown))
    });
    match interval(c, &model, settings, solved) {
        Ok((a, b, i)) => {
            let p = probability(&model, &i);
            let approximation = match &model {
                Model::Discrete(d) if settings.normal_approximation => {
                    approximation(d.as_ref(), &i)
                }
                _ => None,
            };
            let command = (i.mode == Mode::Left).then(|| command(family, &computed.params, &b));
            computed.result = Some(Outcome {
                expression: expression(i.mode, &a, &b),
                a,
                b,
                probability: p,
                probability_text: probability_text(p),
                percent_text: percent_text(p),
                solved: wanted.is_some(),
                inexact: wanted.is_some_and(|w| (w - p).abs() > 1e-6),
                approximation,
                command,
                chart: chart::chart(&model, i.low, i.high, settings.normal_approximation),
            });
        }
        Err(e) => computed.error = Some(e),
    }
    computed
}

// ---- CAS --------------------------------------------------------------------------------------

fn uses_distribution(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, args }
        if distribution_command(name).is_some_and(|c| c.accepts(args.len())))
        || expr.children().into_iter().any(uses_distribution)
}

/// Verdien av en CAS-rad med en fordelingskommando. Den symbolske motoren kjenner dem ikke, så
/// de regnes ut numerisk. `None` for andre rader og når raden ikke gir et tall.
pub(crate) fn cas_value(mode: CasMode, expr: &Expr, c: &Construction) -> Option<Expr> {
    if mode != CasMode::Exact {
        return None;
    }
    let (name, target) = match expr {
        Expr::Assign { name, params: None, value } => (Some(name), &**value),
        other => (None, other),
    };
    if !uses_distribution(target) {
        return None;
    }
    let value = c.eval(target).ok().filter(|v| v.is_finite())?;
    // Senere rader regner videre med full presisjon; raden selv avrunder visningen.
    let number = skolecas_expr::parse(&crate::format::unrounded(|| decimal_text(value))).ok()?;
    Some(match name {
        Some(name) => Expr::Assign { name: name.clone(), params: None, value: Box::new(number) },
        None => number,
    })
}

// ---- Økten ------------------------------------------------------------------------------------

impl Session {
    /// Panelets innstillinger i dette dokumentet.
    pub fn probability_settings(&self) -> Settings {
        self.construction()
            .panel_state(PANEL)
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default()
    }

    /// Lagre innstillingene i dokumentet, som ett angresteg. `false` når ingenting endret seg.
    pub fn set_probability_settings(&mut self, settings: &Settings) -> Result<bool, String> {
        let text = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        if text.len() > MAX_STATE {
            return Err("innstillingene er for store til å lagres".to_owned());
        }
        if *settings == self.probability_settings() {
            return Ok(false);
        }
        self.panel_construction().set_panel_state(PANEL, text);
        Ok(true)
    }

    /// Alt panelet viser for disse innstillingene. Endrer ingenting.
    pub fn probability(&self, settings: &Settings, target: Option<&str>) -> Computed {
        compute(self.construction(), settings, target)
    }

    /// Innstillingene med en grense flyttet ett steg opp eller ned. Endrer ingenting.
    pub fn probability_nudge(
        &self,
        settings: &Settings,
        key: BoundKey,
        up: bool,
    ) -> Option<Settings> {
        nudge(self.construction(), settings, key, up)
    }
}

#[derive(Deserialize)]
struct Compute {
    settings: Settings,
    #[serde(default)]
    target: Option<String>,
}

#[derive(Deserialize)]
struct Nudge {
    settings: Settings,
    bound: BoundKey,
    up: bool,
}

#[derive(Deserialize)]
struct Save {
    settings: Settings,
}

#[derive(Deserialize)]
struct Run {
    test: TestSettings,
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("probability_")
}

/// Panelets kommandoer, se [`crate::rpc`].
pub(crate) fn rpc(session: &mut Session, command: &str, args: Value) -> Result<Value, String> {
    fn arguments<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
        serde_json::from_value(args).map_err(|e| format!("ugyldige argumenter: {e}"))
    }
    let reply = |value: serde_json::Result<Value>| value.map_err(|e| e.to_string());
    match command {
        "probability_settings" => reply(serde_json::to_value(session.probability_settings())),
        "probability_save" => {
            let a: Save = arguments(args)?;
            reply(serde_json::to_value(session.set_probability_settings(&a.settings)?))
        }
        "probability_compute" => {
            let a: Compute = arguments(args)?;
            reply(serde_json::to_value(session.probability(&a.settings, a.target.as_deref())))
        }
        "probability_nudge" => {
            let a: Nudge = arguments(args)?;
            reply(serde_json::to_value(session.probability_nudge(&a.settings, a.bound, a.up)))
        }
        "probability_test" => {
            let a: Run = arguments(args)?;
            reply(serde_json::to_value(session.hypothesis_test(&a.test)))
        }
        other => Err(format!("ukjent kommando «{other}»")),
    }
}
