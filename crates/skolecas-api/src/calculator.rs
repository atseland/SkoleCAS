//! Kalkulatoren: eksakt regning med brøker og røtter, desimaltall ved siden av og tidligere svar
//! som `ans`. Den er en frakoblet flate: den regner bare med det som står i regnestykket (tall,
//! konstanter, innebygde funksjoner og tidligere svar) og ser ikke dokumentets objekter. Et navn
//! fra figuren, som en glider `a` eller en funksjon `f`, er for Kalkulatoren et navn uten verdi,
//! akkurat som når figuren er tom. Det eneste som hentes fra dokumentet, er vinkelenheten.
//! Ingenting lagres i dokumentet.

mod history;

pub(crate) use history::History;
pub use history::{CalcEntry, CalcRun};

use skolecas_doc::Language;
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_expr::{
    EmptyEnv, Expr, ParseError, Span, eval_f64, language_scope, parse_with, to_latex, to_text,
};
use skolecas_geo::angles;

use skolecas_geo::Construction;

use crate::cas_engine::{self, Definition, Definitions, shown};
use crate::format::{Value, rounded_expr};
use crate::result;
use crate::{CalcDto, CalcResult, CalcTranslation, CasMode, Session, ValueDto};

/// Flest tidligere svar som kan refereres.
const MAX_ANSWERS: usize = 100;

/// Navnet på det siste svaret; `ans1`, `ans2` … er svarene i rekkefølge.
const ANSWER: &str = "ans";

/// Desimalverdien av et svar: ett tall, eller et uttrykk som skrives som det eksakte svaret.
enum Decimal {
    Number(f64),
    Written(Expr),
}

/// Svaret med linjene det vises med, på språket som gjelder; `read` er det eksakte svaret slik
/// det leses.
fn written(input: &Expr, read: &Expr, decimal: &Decimal) -> CalcDto {
    let input_latex = to_latex(input);
    let exact = shown(read);
    let decimal: ValueDto = match decimal {
        Decimal::Number(v) => Value::Number(*v).dto(),
        Decimal::Written(e) => shown(e),
    };
    let lines = result::exact(result::sign_of(read), exact.clone(), read, || Some(decimal.clone()));
    let statement = result::is_statement(read);
    let decimal_result = vec![result::decimal(Some(&exact), decimal.clone(), statement)];
    let (note, translations) = (None, Vec::new());
    let reuse = to_text(read);
    CalcDto {
        input_latex,
        exact,
        decimal,
        reuse,
        result: lines,
        decimal_result,
        note,
        translations,
    }
}

/// Svaret på språket `chosen`, med oversettelsene der ordlyden er en annen. `note` er en kode
/// med verdier, og oversettes av grensesnittet.
fn answered(
    chosen: Language,
    input: &Expr,
    read: &Expr,
    decimal: &Decimal,
    note: Option<Message>,
) -> CalcResult {
    let mut answer = written(input, read, decimal);
    answer.note = note.map(Into::into);
    for language in Language::ALL.into_iter().filter(|l| *l != chosen) {
        let _words = language_scope(language.code());
        let other = written(input, read, decimal);
        let differs = other.input_latex != answer.input_latex
            || other.result != answer.result
            || other.decimal_result != answer.decimal_result;
        if differs {
            answer.translations.push(CalcTranslation {
                language,
                input_latex: other.input_latex,
                exact: other.exact,
                decimal: other.decimal,
                result: other.result,
                decimal_result: other.decimal_result,
            });
        }
    }
    CalcResult::Ok { answer: Box::new(answer) }
}

/// `ans` eller `ans3`.
fn names_answer(name: &str) -> bool {
    name.strip_prefix(ANSWER).is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

/// Har svaret et vilkår («når a ≥ 0», «k ∈ ℤ»)? Bare slike skrives annerledes enn de leses.
fn conditional(answer: &Expr) -> bool {
    skolecas_cas::has_conditions(answer) && skolecas_cas::display_text(answer) != to_text(answer)
}

/// Står et vilkår i `expr` et sted der `shown`, teksten svaret vises med, har den interne formen?
/// Vilkår skrives ut ved svaret selv og i lister, men ikke i punkter eller funksjonsuttrykk.
fn unrendered(expr: &Expr, shown: &str) -> bool {
    matches!(expr, Expr::Call { .. }) && conditional(expr) && shown.contains(&to_text(expr))
        || expr.children().into_iter().any(|part| unrendered(part, shown))
}

fn failure(e: Message, text: &str) -> CalcResult {
    let error = crate::errors::explained(e, text).into();
    CalcResult::Error { error, start: 0, end: text.encode_utf16().count() }
}

impl Session {
    /// Regn ut uten å lagre noe. `answers` er de tidligere svarene ([`CalcDto::reuse`]), eldste
    /// først.
    pub fn calculate(&self, text: &str, answers: &[String]) -> CalcResult {
        let _format = self.format_scope();
        let degrees = self.construction().degrees();
        // Et tomt dokument med dokumentets vinkelenhet: Kalkulatoren ser ikke figurens objekter.
        let mut blank = Construction::new();
        blank.set_degrees(degrees);
        let c = &blank;
        // Motoren regner i radianer, som i CAS-radene.
        let radians = |e: Expr| if degrees { angles::radian_form(&e) } else { e };
        let answers = &answers[answers.len().saturating_sub(MAX_ANSWERS)..];
        let mut ctx = c.parse_context();
        // Alle numrene er navn, ellers leses `ans5` før det finnes som `ans·5`.
        let names: Vec<String> =
            (1..=MAX_ANSWERS).map(|n| format!("{ANSWER}{n}")).chain([ANSWER.to_owned()]).collect();
        for name in &names {
            ctx.define_variable(name.clone());
        }
        let parsed =
            parse_with(text, &ctx).and_then(|expr| match crate::errors::ambiguity(&expr) {
                Some(message) => Err(ParseError { message, span: Span::new(0, text.len()) }),
                None => Ok(expr),
            });
        let expr = match parsed {
            Ok(expr) => expr,
            Err(ParseError { message, span }) => {
                let at = |byte: usize| text.get(..byte).map_or(0, |s| s.encode_utf16().count());
                return CalcResult::Error {
                    error: message.into(),
                    start: at(span.start),
                    end: at(span.end),
                };
            }
        };
        let mut definitions = Definitions::new();
        let used = expr.free_symbols();
        // Det første brukte svaret som har et vilkår.
        let mut limited = None;
        for name in used.iter().filter(|n| names_answer(n)) {
            let answer = match name.strip_prefix(ANSWER) {
                Some("") => answers.last(),
                Some(n) => n.parse::<usize>().ok().and_then(|n| answers.get(n.checked_sub(1)?)),
                None => None,
            };
            let Some(answer) = answer else {
                let message = match answers.is_empty() {
                    true => msg!("noAnswer"),
                    false => msg!("calc.noSuchAnswer", name = name),
                };
                return failure(message, text);
            };
            let value = match c.parse_stored(answer) {
                Ok(value) => value,
                Err(e) => {
                    return failure(
                        msg!("calc.unreadAnswer", name = name, reason = e.message),
                        text,
                    );
                }
            };
            if conditional(&value) {
                limited.get_or_insert_with(|| name.clone());
            }
            // Svaret står slik det ble lest, så det regnes om som annen inntasting.
            definitions.insert(name.clone(), Definition::plain(None, radians(value)));
        }
        // Alene gjentas svaret; regnet videre med kan et vilkår stoppe utregningen.
        let refusal = |reason: Message| match &limited {
            Some(name) if !matches!(&expr, Expr::Symbol(_)) => {
                msg!("calc.conditionalAnswer", name = name, reason = reason)
            }
            _ => reason,
        };
        let input = expr.clone();
        let asked = radians(expr.clone());
        let cas = self.cas();
        // Fordelinger kjenner den symbolske motoren ikke.
        let exact = match crate::probability::cas_value(CasMode::Exact, &asked, c) {
            Some(value) => value,
            None => match cas.evaluate(CasMode::Exact, &asked, &definitions) {
                Ok(result) => result,
                Err(message) => {
                    return failure(refusal(message), text);
                }
            },
        };
        let question = cas_engine::with_functions(&asked, &definitions);
        let read = angles::read_back(degrees, &question, &exact);
        if limited.is_some() && unrendered(&read, &skolecas_cas::display_text(&read)) {
            return failure(refusal(msg!("calc.conditionPlace")), text);
        }
        // Desimaltallene regnes av svaret på radianform.
        let number = eval_f64(&exact, &EmptyEnv).ok().filter(|v| v.is_finite());
        // Vinkelsvar på likninger har gradtegn.
        let solutions =
            skolecas_cas::degree_decimal(&read, cas_engine::DIGITS).and_then(Result::ok);
        let decimal = match (number, solutions) {
            (Some(v), _) => Decimal::Number(v),
            (None, Some(solutions)) => Decimal::Written(rounded_expr(&solutions)),
            (None, None) => match cas.evaluate(CasMode::Numeric, &exact, &Default::default()) {
                Ok(result) => {
                    Decimal::Written(rounded_expr(&angles::read_back(degrees, &question, &result)))
                }
                Err(message) => {
                    return failure(refusal(message), text);
                }
            },
        };
        let note = crate::solve_note::empty_solution(&asked, &exact, |complex| {
            cas.evaluate(CasMode::Exact, &complex, &definitions).ok()
        });
        answered(self.language, &input, &read, &decimal, note)
    }
}
