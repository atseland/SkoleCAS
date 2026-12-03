//! Kalkulatoren: eksakt regning med brøker og røtter, desimaltall ved siden av, gradmodus og
//! tidligere svar som `ans`. Ingenting lagres i dokumentet.

use skolecas_expr::{
    BinaryOp, Constant, EmptyEnv, Expr, ParseError, Span, UnaryOp, eval_f64, parse_with, to_latex,
};
use skolecas_geo::{Construction, ObjectKind};

use crate::cas_engine::{self, shown};
use crate::errors::{error, geo_error};
use crate::format::{Value, rounded_expr};
use crate::result;
use crate::{CalcDto, CalcResult, CasMode, Definition, Definitions, ErrorDto, Session, ValueDto};

/// Flest tidligere svar som kan refereres.
const MAX_ANSWERS: usize = 100;

/// Navnet på det siste svaret; `ans1`, `ans2` … er svarene i rekkefølge.
const ANSWER: &str = "ans";

fn has_degree(e: &Expr) -> bool {
    matches!(e, Expr::Unary { op: UnaryOp::Degree, .. }) || e.children().into_iter().any(has_degree)
}

// --- cas-matrices-series-growth-trig ---
fn without_degrees(e: &Expr) -> Expr {
    match e {
        Expr::Unary { op: UnaryOp::Degree, expr } => without_degrees(expr),
        Expr::Binary { op, lhs, rhs } => {
            Expr::binary(*op, without_degrees(lhs), without_degrees(rhs))
        }
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: Box::new(without_degrees(start)),
            end: Box::new(without_degrees(end)),
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
        other => other.clone(),
    }
}
// --- /cas-matrices-series-growth-trig ---

/// Regn vinklene i trigonometriske funksjoner i grader.
fn in_degrees(expr: &Expr) -> Expr {
    let go = |e: &Expr| in_degrees(e);
    let all = |v: &[Expr]| v.iter().map(go).collect::<Vec<_>>();
    match expr {
        Expr::Call { name, args } => {
            let mut args = all(args);
            // --- cas-matrices-series-growth-trig --- i `Løs(likning, x, 0°, 360°)` er grensene
            // gradtall, som den ukjente.
            if matches!(name.to_lowercase().as_str(), "løs" | "los" | "solve" | "nløs" | "nsolve")
            {
                for bound in args.iter_mut().skip(2) {
                    *bound = without_degrees(bound);
                }
            }
            match name.as_str() {
                "sin" | "cos" | "tan" | "cot" | "sec" | "csc" if args.len() == 1 => {
                    if !has_degree(&args[0]) {
                        args[0] = Expr::unary(UnaryOp::Degree, args[0].clone());
                    }
                    Expr::call(name.clone(), args)
                }
                "asin" | "acos" | "atan" | "acot" | "atan2" => Expr::binary(
                    BinaryOp::Mul,
                    Expr::call(name.clone(), args),
                    Expr::binary(BinaryOp::Div, Expr::int(180), Expr::Constant(Constant::Pi)),
                ),
                _ => Expr::call(name.clone(), args),
            }
        }
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs), go(rhs)),
        Expr::Equation { lhs, rhs } => Expr::equation(go(lhs), go(rhs)),
        Expr::Relation { op, lhs, rhs } => Expr::relation(*op, go(lhs), go(rhs)),
        Expr::List(v) => Expr::List(all(v)),
        Expr::Tuple(v) => Expr::Tuple(all(v)),
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: Box::new(go(value)) }
        }
        other => other.clone(),
    }
}

/// Vinkelobjektene i kalkulatorens egen enhet: tallet i grader når kalkulatoren regner i grader,
/// ellers vinkelen i radianer. Dokumentets enhet bestemmer hvordan definisjonen leses.
fn angle_values(definitions: &mut Definitions, c: &Construction, degrees: bool) {
    if degrees == c.degrees() {
        return;
    }
    for o in c.objects().filter(|o| o.kind == ObjectKind::Angle) {
        if let Some(d) = definitions.get_mut(&o.name) {
            d.value = if degrees {
                Expr::binary(
                    BinaryOp::Mul,
                    d.value.clone(),
                    Expr::binary(BinaryOp::Div, Expr::int(180), Expr::Constant(Constant::Pi)),
                )
            } else {
                Expr::unary(UnaryOp::Degree, d.value.clone())
            };
        }
    }
}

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
    pub fn calculate(&self, text: &str, degrees: bool, answers: &[String]) -> CalcResult {
        let _format = self.format_scope();
        let c = self.construction();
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
                definitions.insert(name, Definition { params: None, value });
            }
        }
        if used.contains(ANSWER) && !definitions.contains_key(ANSWER) {
            return failure(error("noAnswer", None), text);
        }
        angle_values(&mut definitions, c, degrees);
        let input_latex = to_latex(&expr);
        let asked = if degrees { in_degrees(&expr) } else { expr };
        let cas = self.cas();
        let exact = match cas.eval_command(CasMode::Exact, &asked, &definitions) {
            Some(Ok(result)) => result,
            Some(Err(message)) => {
                return failure(ErrorDto { code: "cas".to_owned(), name: None, message }, text);
            }
            None => asked.clone(),
        };
        // --- cas-matrices-series-growth-trig --- vinkelsvar på likninger vises med gradtegn, og
        // desimaltallene regnes av svaret på radianform.
        if degrees
            && let Some(read) = skolecas_cas::degree_solutions(
                &cas_engine::with_functions(&asked, &definitions),
                &exact,
            )
        {
            let decimal = cas_engine::decimal_of(true, &read)
                .map_or_else(|_| shown(&read), |e| shown(&rounded_expr(&e)));
            return answered(input_latex, &read, shown(&read), decimal);
        }
        // --- /cas-matrices-series-growth-trig ---
        let number = eval_f64(&exact, &EmptyEnv).ok().filter(|v| v.is_finite());
        let decimal: ValueDto = match number {
            Some(v) => Value::Number(v).dto(),
            None => match cas.eval_command(CasMode::Numeric, &exact, &Default::default()) {
                Some(Ok(result)) => shown(&rounded_expr(&result)),
                Some(Err(message)) => {
                    return failure(ErrorDto { code: "cas".to_owned(), name: None, message }, text);
                }
                // Uten symbolsk motor regnes det mot dokumentet.
                None => match c.eval(&exact) {
                    Ok(v) => Value::Number(v).dto(),
                    Err(e) => return failure(geo_error(&e, None), text),
                },
            },
        };
        answered(input_latex, &exact, shown(&exact), decimal)
    }
}
