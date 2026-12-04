//! Hypotesetestene i sannsynlighetspanelet: feltene tolkes her, utregningen ligger i
//! [`skolecas_num`]. Konklusjonsteksten settes sammen av grensesnittet ut fra `reject`.

use skolecas_expr::Param;
use skolecas_expr::msg;
use std::collections::BTreeMap;

use serde::de::value::StrDeserializer;
use serde::{Deserialize, Serialize};
use skolecas_expr::find_decimal_comma;
use skolecas_geo::Construction;
use skolecas_num::{
    Alternative, ChiTest, Test, chi_squared_fit, chi_squared_independence, mean, proportion_test,
    stddev_sample, sum, t_test, welch_test, z_test,
};

use crate::Session;
use crate::format::field_value;
use crate::probability::{
    FieldError, field_error, percent_text, probability_text, significant, unread,
};

/// Flest tall i en dataliste.
const MAX_DATA: usize = 10_000;
/// Flest rader og kolonner i en krysstabell.
const MAX_SIDE: usize = 30;

/// Testene skjemaet har.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TestKind {
    ZMean,
    TMean,
    Proportion,
    Welch,
    ChiFit,
    ChiIndependence,
}

/// Siden den alternative hypotesen går til.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TestSide {
    Two,
    Less,
    Greater,
}

/// Et forbehold om resultatet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TestWarning {
    SmallExpected,
    SmallProportion,
    ScaledExpected,
}

/// Verdien i et tekstfelt i skjemaet; skjemaet lagres i dokumentet, så ukjente tekster tåles.
fn chosen<'a, T: Deserialize<'a>>(text: &'a str) -> Option<T> {
    T::deserialize(StrDeserializer::<serde::de::value::Error>::new(text)).ok()
}

/// Valgene og feltene i testskjemaet. Lagres i dokumentet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TestSettings {
    /// En [`TestKind`].
    pub kind: String,
    pub fields: BTreeMap<String, String>,
    /// En [`TestSide`].
    pub alternative: String,
    /// Signifikansnivået.
    pub alpha: String,
}

impl Default for TestSettings {
    fn default() -> Self {
        TestSettings {
            kind: "tMean".to_owned(),
            fields: BTreeMap::new(),
            alternative: "two".to_owned(),
            alpha: "0.05".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hypotheses {
    pub null: String,
    pub alternative: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quantity {
    pub symbol: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfidenceInterval {
    pub parameter: String,
    /// F.eks. `95 %`.
    pub level: String,
    pub low: f64,
    pub high: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestOutcome {
    /// `z`, `t` eller `χ²`.
    pub symbol: &'static str,
    pub statistic: f64,
    pub statistic_text: String,
    pub df: Option<String>,
    pub p_value: f64,
    pub p_value_text: String,
    pub alpha: f64,
    pub alpha_text: String,
    /// Forkastes H₀ på dette nivået (p < α)?
    pub reject: bool,
    /// Hypotesene for testene av en parameter; kjikvadrattestene beskrives av grensesnittet.
    pub hypotheses: Option<Hypotheses>,
    /// Størrelser regnet ut fra utvalget.
    pub sample: Vec<Quantity>,
    pub interval: Option<ConfidenceInterval>,
    /// Forventede frekvenser i kjikvadrattestene.
    pub expected: Option<Vec<Vec<String>>>,
    pub warnings: Vec<TestWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestReply {
    pub error: Option<FieldError>,
    pub result: Option<TestOutcome>,
}

/// Leddene i `word`, delt ved kommaene utenfor parenteser.
fn items(word: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0i32;
    word.split(move |c: char| {
        depth += match c {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
        c == ',' && depth == 0
    })
    .filter(|t| !t.is_empty())
}

/// Leser feltene i skjemaet.
struct Form<'a> {
    c: &'a Construction,
    settings: &'a TestSettings,
}

type Read<T> = Result<T, FieldError>;

impl Form<'_> {
    fn text(&self, key: &str) -> &str {
        self.settings.fields.get(key).map_or("", |t| t.trim())
    }

    fn number(&self, key: &str, label: impl Into<Param>) -> Read<f64> {
        let label = label.into();
        field_value(self.c, self.text(key)).filter(|v| v.is_finite()).ok_or_else(|| {
            unread(self.c, key, self.text(key), msg!("prob.numberFor", label = label.clone()))
        })
    }

    fn positive(&self, key: &str, label: impl Into<Param>) -> Read<f64> {
        let label = label.into();
        let v = self.number(key, label.clone())?;
        if v > 0.0 { Ok(v) } else { Err(field_error(key, msg!("prob.positive", label = label))) }
    }

    fn count(&self, key: &str, label: impl Into<Param>, min: u64) -> Read<u64> {
        let label = label.into();
        let v = self.number(key, label.clone())?;
        if v.fract() == 0.0 && v >= min as f64 && v <= 1e9 {
            Ok(v as u64)
        } else {
            Err(field_error(key, msg!("prob.count", label = label, min = min)))
        }
    }

    /// Tall skilt med mellomrom, linjeskift, semikolon eller komma. Desimaltegnet er punktum.
    fn list(&self, key: &str, text: &str) -> Read<Vec<f64>> {
        let mut out = Vec::new();
        for word in text.split(|c: char| c.is_whitespace() || c == ';') {
            // Ett komma mellom to sifre, som i «2,5», er ment som et desimaltegn.
            if word.matches(',').count() == 1 && find_decimal_comma(word).is_some() {
                return Err(unread(self.c, key, word, msg!("prob.dotDecimal")));
            }
            for token in items(word) {
                let value =
                    field_value(self.c, token).filter(|v| v.is_finite()).ok_or_else(|| {
                        let message = msg!("prob.notNumber", token = token);
                        field_error(key, message)
                    })?;
                out.push(value);
                if out.len() > MAX_DATA {
                    return Err(field_error(key, msg!("prob.listTooLong")));
                }
            }
        }
        Ok(out)
    }

    /// Gjennomsnitt, standardavvik og antall: fra datalisten når den er utfylt, ellers fra
    /// feltene med endelsen `suffix`.
    fn sample(&self, suffix: &str) -> Read<(f64, f64, u64)> {
        let key = format!("data{suffix}");
        let data = self.text(&key);
        if !data.is_empty() {
            let values = self.list(&key, data)?;
            let too_few = || field_error(&key, msg!("prob.atLeastTwo"));
            let m = mean(&values).ok_or_else(too_few)?;
            let s = stddev_sample(&values).ok_or_else(too_few)?;
            return Ok((m, s, values.len() as u64));
        }
        let m = self.number(&format!("mean{suffix}"), msg!("prob.label.mean"))?;
        let s = self.positive(&format!("s{suffix}"), msg!("prob.label.deviation"))?;
        let n = self.count(&format!("n{suffix}"), "n", 2)?;
        Ok((m, s, n))
    }
}

fn sample_quantities((m, s, n): (f64, f64, u64), index: &str) -> [Quantity; 3] {
    let quantity = |symbol: String, text: String| Quantity { symbol, text };
    [
        quantity(format!("x̄{index}"), significant(m, 6)),
        quantity(format!("s{index}"), significant(s, 6)),
        quantity(format!("n{index}"), n.to_string()),
    ]
}

fn hypotheses(parameter: &str, value: &str, alternative: Alternative) -> Hypotheses {
    let sign = match alternative {
        Alternative::TwoSided => "≠",
        Alternative::Less => "<",
        Alternative::Greater => ">",
    };
    Hypotheses {
        null: format!("{parameter} = {value}"),
        alternative: format!("{parameter} {sign} {value}"),
    }
}

struct Level {
    alpha: f64,
}

impl Level {
    fn confidence(&self) -> f64 {
        1.0 - self.alpha
    }

    fn outcome(&self, symbol: &'static str, statistic: f64, p_value: f64) -> TestOutcome {
        TestOutcome {
            symbol,
            statistic,
            statistic_text: significant(statistic, 5),
            df: None,
            p_value,
            p_value_text: probability_text(p_value),
            alpha: self.alpha,
            alpha_text: significant(self.alpha, 4),
            reject: p_value < self.alpha,
            hypotheses: None,
            sample: Vec::new(),
            interval: None,
            expected: None,
            warnings: Vec::new(),
        }
    }

    fn parameter(&self, symbol: &'static str, parameter: &str, test: Test) -> TestOutcome {
        let (low, high) = test.interval;
        TestOutcome {
            df: test.df.map(|df| significant(df, 5)),
            interval: Some(ConfidenceInterval {
                parameter: parameter.to_owned(),
                level: percent_text(self.confidence()),
                low,
                high,
                text: format!("[{}, {}]", significant(low, 5), significant(high, 5)),
            }),
            ..self.outcome(symbol, test.statistic, test.p_value)
        }
    }

    fn chi(&self, test: ChiTest) -> TestOutcome {
        let small = test.expected.iter().flatten().any(|e| *e < 5.0);
        TestOutcome {
            df: Some(significant(test.df, 5)),
            expected: Some(
                test.expected
                    .iter()
                    .map(|row| row.iter().map(|e| significant(*e, 5)).collect())
                    .collect(),
            ),
            warnings: if small { vec![TestWarning::SmallExpected] } else { Vec::new() },
            ..self.outcome("χ²", test.statistic, test.p_value)
        }
    }
}

fn run(c: &Construction, settings: &TestSettings) -> Read<TestOutcome> {
    let form = Form { c, settings };
    let alpha = field_value(c, &settings.alpha)
        .filter(|a| *a > 0.0 && *a < 1.0)
        .ok_or_else(|| unread(c, "alpha", &settings.alpha, msg!("prob.alpha")))?;
    let level = Level { alpha };
    let alternative = match chosen(&settings.alternative) {
        Some(TestSide::Less) => Alternative::Less,
        Some(TestSide::Greater) => Alternative::Greater,
        Some(TestSide::Two) | None => Alternative::TwoSided,
    };
    let impossible = || field_error("data", msg!("prob.testImpossible"));
    let kind: TestKind =
        chosen(&settings.kind).ok_or_else(|| field_error("kind", msg!("prob.unknownTest")))?;
    match kind {
        TestKind::ZMean => {
            let mu0 = form.number("mu0", "μ₀")?;
            let sigma = form.positive("sigma", "σ")?;
            let data = form.text("data");
            let (m, n) = if data.is_empty() {
                (form.number("mean", msg!("prob.label.mean"))?, form.count("n", "n", 1)?)
            } else {
                let values = form.list("data", data)?;
                let m =
                    mean(&values).ok_or_else(|| field_error("data", msg!("prob.atLeastOne")))?;
                (m, values.len() as u64)
            };
            let test =
                z_test(m, sigma, n, mu0, alternative, level.confidence()).ok_or_else(impossible)?;
            Ok(TestOutcome {
                hypotheses: Some(hypotheses("μ", &significant(mu0, 6), alternative)),
                sample: vec![
                    Quantity { symbol: "x̄".to_owned(), text: significant(m, 6) },
                    Quantity { symbol: "n".to_owned(), text: n.to_string() },
                ],
                ..level.parameter("z", "μ", test)
            })
        }
        TestKind::TMean => {
            let mu0 = form.number("mu0", "μ₀")?;
            let sample = form.sample("")?;
            let test = t_test(sample.0, sample.1, sample.2, mu0, alternative, level.confidence())
                .ok_or_else(impossible)?;
            Ok(TestOutcome {
                hypotheses: Some(hypotheses("μ", &significant(mu0, 6), alternative)),
                sample: sample_quantities(sample, "").into(),
                ..level.parameter("t", "μ", test)
            })
        }
        TestKind::Proportion => {
            let n = form.count("n", "n", 1)?;
            let successes = form.count("successes", msg!("prob.label.successes"), 0)?;
            if successes > n {
                return Err(field_error("successes", msg!("prob.successesAboveN")));
            }
            let p0 = form.number("p0", "p₀")?;
            if !(p0 > 0.0 && p0 < 1.0) {
                return Err(field_error("p0", msg!("prob.p0")));
            }
            let test = proportion_test(successes, n, p0, alternative, level.confidence())
                .ok_or_else(impossible)?;
            let expected = n as f64 * p0.min(1.0 - p0);
            Ok(TestOutcome {
                hypotheses: Some(hypotheses("p", &significant(p0, 6), alternative)),
                sample: vec![Quantity {
                    symbol: "p̂".to_owned(),
                    text: significant(test.estimate, 6),
                }],
                warnings: if expected < 5.0 {
                    vec![TestWarning::SmallProportion]
                } else {
                    Vec::new()
                },
                ..level.parameter("z", "p", test)
            })
        }
        TestKind::Welch => {
            let (first, second) = (form.sample("1")?, form.sample("2")?);
            let test = welch_test(first, second, alternative, level.confidence())
                .ok_or_else(impossible)?;
            let mut sample: Vec<Quantity> = sample_quantities(first, "₁").into();
            sample.extend(sample_quantities(second, "₂"));
            Ok(TestOutcome {
                hypotheses: Some(hypotheses("μ₁ − μ₂", "0", alternative)),
                sample,
                ..level.parameter("t", "μ₁ − μ₂", test)
            })
        }
        TestKind::ChiFit => {
            let observed = form.list("observed", form.text("observed"))?;
            if observed.len() < 2 || observed.iter().any(|v| *v < 0.0) {
                return Err(field_error("observed", msg!("prob.frequencies")));
            }
            let weights = match form.text("expected") {
                "" => vec![1.0; observed.len()],
                text => form.list("expected", text)?,
            };
            if weights.len() != observed.len() || weights.iter().any(|w| *w <= 0.0) {
                return Err(field_error("expected", msg!("prob.expected")));
            }
            let (total, weight) = (sum(&observed), sum(&weights));
            let test = chi_squared_fit(&observed, &weights)
                .ok_or_else(|| field_error("observed", msg!("prob.observedSum")))?;
            let mut outcome = level.chi(test);
            // Andeler (sum 1) og antall (samme sum) er ventet; alt annet leses som forholdstall.
            let given = !form.text("expected").is_empty();
            if given && (weight - 1.0).abs() > 1e-6 && (weight - total).abs() > 1e-6 * total {
                outcome.warnings.push(TestWarning::ScaledExpected);
            }
            Ok(outcome)
        }
        TestKind::ChiIndependence => {
            let mut table = Vec::new();
            for line in form.text("table").lines().filter(|l| !l.trim().is_empty()) {
                table.push(form.list("table", line)?);
                if table.len() > MAX_SIDE {
                    return Err(field_error("table", msg!("prob.tableRows")));
                }
            }
            let columns = table.first().map_or(0, Vec::len);
            let shaped = table.len() >= 2
                && (2..=MAX_SIDE).contains(&columns)
                && table.iter().all(|r| r.len() == columns && r.iter().all(|v| *v >= 0.0));
            if !shaped {
                return Err(field_error("table", msg!("prob.tableShape")));
            }
            let test = chi_squared_independence(&table)
                .ok_or_else(|| field_error("table", msg!("prob.tableZero")))?;
            Ok(level.chi(test))
        }
    }
}

impl Session {
    /// Utfør testen i skjemaet. Endrer ingenting.
    pub fn hypothesis_test(&self, settings: &TestSettings) -> TestReply {
        match run(self.construction(), settings) {
            Ok(result) => TestReply { error: None, result: Some(result) },
            Err(error) => TestReply { error: Some(error), result: None },
        }
    }
}
