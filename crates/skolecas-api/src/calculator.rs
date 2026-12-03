//! Kalkulatoren: eksakt regning med brøker og røtter, desimaltall ved siden av og tidligere svar
//! som `ans`. Vinkelenheten er dokumentets. Ingenting lagres i dokumentet.

use skolecas_expr::{EmptyEnv, Expr, ParseError, Span, eval_f64, parse_with, to_latex};
use skolecas_geo::angles;

use crate::cas_engine::{self, shown};
use crate::errors::{error, geo_error};
use crate::format::{Value, rounded_expr};
use crate::result;
use crate::{CalcDto, CalcResult, CasMode, Definition, ErrorDto, Session, ValueDto};

/// Flest tidligere svar som kan refereres.
const MAX_ANSWERS: usize = 100;

/// Navnet på det siste svaret; `ans1`, `ans2` … er svarene i rekkefølge.
const ANSWER: &str = "ans";

/// Svaret med linjene det vises med; `read` er det eksakte svaret slik det leses.
fn answered(input_latex: String, read: &Expr, exact: ValueDto, decimal: ValueDto) -> CalcResult {
    let lines = result::exact(result::sign_of(read), exact.clone(), read, || Some(decimal.clone()));
    let statement = result::is_statement(read);
    let decimal_result = vec![result::decimal(Some(&exact), decimal.clone(), statement)];
    let answer = CalcDto { input_latex, exact, decimal, result: lines, decimal_result };
    CalcResult::Ok { answer: Box::new(answer) }
}

fn failure(e: ErrorDto, text: &str) -> CalcResult {
    let e = crate::errors::explained(e, text);
    CalcResult::Error {
        code: e.code,
        name: e.name,
        message: e.message,
        start: 0,
        end: text.encode_utf16().count(),
    }
}

impl Session {
    /// Regn ut uten å lagre noe. `answers` er de tidligere svarene, eldste først.
    pub fn calculate(&self, text: &str, answers: &[String]) -> CalcResult {
        let _format = self.format_scope();
        let c = self.construction();
        let degrees = c.degrees();
        // Motoren regner i radianer, som i CAS-radene.
        let radians = |e: Expr| if degrees { angles::radian_form(&e) } else { e };
        let answers = &answers[answers.len().saturating_sub(MAX_ANSWERS)..];
        let mut ctx = c.parse_context();
        let names: Vec<String> = (1..=answers.len())
            .map(|n| format!("{ANSWER}{n}"))
            .chain([ANSWER.to_owned()])
            .collect();
        for name in &names {
            ctx.define_variable(name.clone());
        }
        let parsed = parse_with(text, &ctx).and_then(|expr| {
            // --- kommandonavn ---
            match crate::errors::ambiguity(&expr) {
                Some(message) => {
                    Err(ParseError { message: message.to_owned(), span: Span::new(0, text.len()) })
                }
                None => Ok(expr),
            }
        });
        let expr = match parsed {
            Ok(expr) => expr,
            Err(ParseError { message, span }) => {
                let at = |byte: usize| text.get(..byte).map_or(0, |s| s.encode_utf16().count());
                let ErrorDto { code, name, message } = crate::errors::written("parse", message);
                return CalcResult::Error {
                    code,
                    name,
                    message,
                    start: at(span.start),
                    end: at(span.end),
                };
            }
        };
        let mut definitions = cas_engine::definitions(c);
        let used = expr.free_symbols();
        let given = answers.iter().enumerate().map(|(i, a)| (format!("{ANSWER}{}", i + 1), a));
        for (name, answer) in given.chain(answers.last().map(|a| (ANSWER.to_owned(), a))) {
            if used.contains(&name)
                && let Ok(value) = parse_with(answer, &c.parse_context())
            {
                // Svaret står slik det ble lest, så det regnes om som annen inntasting.
                definitions.insert(name, Definition { params: None, value: radians(value) });
            }
        }
        if used.contains(ANSWER) && !definitions.contains_key(ANSWER) {
            return failure(error("noAnswer", None), text);
        }
        let input_latex = to_latex(&expr);
        let asked = radians(expr);
        let cas = self.cas();
        let exact = match cas.eval_command(CasMode::Exact, &asked, &definitions) {
            Some(Ok(result)) => result,
            Some(Err(message)) => {
                return failure(ErrorDto { code: "cas".to_owned(), name: None, message }, text);
            }
            None => asked.clone(),
        };
        let question = cas_engine::with_functions(&asked, &definitions);
        let read = angles::read_back(degrees, &question, &exact);
        // Desimaltallene regnes av svaret på radianform.
        let number = eval_f64(&exact, &EmptyEnv).ok().filter(|v| v.is_finite());
        // --- cas-matrices-series-growth-trig --- vinkelsvar på likninger har gradtegn.
        let solutions =
            skolecas_cas::degree_decimal(&read, cas_engine::DIGITS).and_then(Result::ok);
        let decimal: ValueDto = match (number, solutions) {
            (Some(v), _) => Value::Number(v).dto(),
            (None, Some(solutions)) => shown(&rounded_expr(&solutions)),
            (None, None) => match cas.eval_command(CasMode::Numeric, &exact, &Default::default()) {
                Some(Ok(result)) => {
                    shown(&rounded_expr(&angles::read_back(degrees, &question, &result)))
                }
                Some(Err(message)) => {
                    return failure(ErrorDto { code: "cas".to_owned(), name: None, message }, text);
                }
                // Uten symbolsk motor regnes det mot dokumentet.
                None => match c.eval(&read) {
                    Ok(v) => Value::Number(v).dto(),
                    Err(e) => return failure(geo_error(&e, None), text),
                },
            },
        };
        answered(input_latex, &read, shown(&read), decimal)
    }
}
