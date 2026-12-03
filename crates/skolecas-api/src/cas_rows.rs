//! De nummererte CAS-radene og `$n`-referansene mellom dem.

use skolecas_expr::{Expr, ParseError, Span, parse_with, to_latex, to_text};

use crate::store::{Object, StoreEnv, context, definitions, error, eval_error};
use crate::{Cas, CasMode, CasRowDto, CasStatus, ErrorDto, SavedCasRow, ValueDto};

/// Navnet en `$n`-referanse leses som før den byttes ut.
const PLACEHOLDER: &str = "Zref";
/// Flere noder enn dette gir ikke et svar; referanser kan ellers doble uttrykket for hver rad.
const MAX_NODES: usize = 5_000;

/// Feil ved tolkning av en CAS-rad, med posisjon i byte.
pub(crate) struct RowError {
    pub code: String,
    pub name: Option<String>,
    pub message: String,
    pub span: Span,
}

impl RowError {
    fn whole(text: &str, e: ErrorDto) -> Self {
        RowError { code: e.code, name: e.name, message: e.message, span: Span::new(0, text.len()) }
    }
}

/// Bytt `$n` med plassholdernavn. Returnerer teksten og radnumrene som ble brukt.
fn placeholders(text: &str) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut refs = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        match after[..digits].parse::<usize>() {
            Ok(n) => {
                out.push_str(&format!(" {PLACEHOLDER}_{n} "));
                refs.push(n);
                rest = &after[digits..];
            }
            Err(_) => {
                out.push('$');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    (out, refs)
}

/// Tolk teksten på rad `row` (fra 1). Bare tidligere rader kan refereres.
pub(crate) fn parse_row(
    text: &str,
    row: usize,
    objects: &[Object],
) -> Result<(Expr, Vec<usize>), RowError> {
    let (source, refs) = placeholders(text);
    let mut ctx = context(objects);
    for &n in &refs {
        if n == 0 || n >= row {
            let name = format!("${n}");
            return Err(RowError::whole(text, error("unknownRow", Some(&name))));
        }
        ctx.define_variable(format!("{PLACEHOLDER}_{n}"));
    }
    let expr = parse_with(&source, &ctx).map_err(|ParseError { message, span }| RowError {
        code: "parse".to_owned(),
        name: None,
        message,
        // Posisjonene gjelder den omskrevne teksten når raden har referanser.
        span: if refs.is_empty() { span } else { Span::new(0, text.len()) },
    })?;
    Ok((expr, refs))
}

fn size(expr: &Expr) -> usize {
    1 + expr.children().into_iter().map(size).sum::<usize>()
}

/// Sett inn resultatene fra tidligere rader.
fn substitute(expr: &Expr, results: &[Option<Expr>]) -> Option<Expr> {
    let go = |e: &Expr| substitute(e, results);
    let boxed = |e: &Expr| go(e).map(Box::new);
    let all = |v: &[Expr]| v.iter().map(go).collect::<Option<Vec<_>>>();
    Some(match expr {
        Expr::Symbol(name) => match name.strip_prefix(PLACEHOLDER) {
            Some(n) => {
                let n: usize = n.strip_prefix('_')?.parse().ok()?;
                match results.get(n.checked_sub(1)?)?.as_ref()? {
                    Expr::Assign { value, .. } => (**value).clone(),
                    other => other.clone(),
                }
            }
            None => expr.clone(),
        },
        Expr::Number(_) | Expr::Constant(_) | Expr::Text(_) => expr.clone(),
        Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: boxed(expr)? },
        Expr::Binary { op, lhs, rhs } => {
            Expr::Binary { op: *op, lhs: boxed(lhs)?, rhs: boxed(rhs)? }
        }
        Expr::Equation { lhs, rhs } => Expr::Equation { lhs: boxed(lhs)?, rhs: boxed(rhs)? },
        Expr::Relation { op, lhs, rhs } => {
            Expr::Relation { op: *op, lhs: boxed(lhs)?, rhs: boxed(rhs)? }
        }
        Expr::Call { name, args } => Expr::Call { name: name.clone(), args: all(args)? },
        Expr::List(v) => Expr::List(all(v)?),
        Expr::Tuple(v) => Expr::Tuple(all(v)?),
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: boxed(value)? }
        }
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| all(r)).collect::<Option<_>>()?),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: boxed(start)?,
            end: boxed(end)?,
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
    })
}

fn input_latex(expr: &Expr, refs: &[usize]) -> String {
    let mut latex = to_latex(expr);
    // Høyeste nummer først, så `1` ikke treffer begynnelsen av `12`.
    let mut sorted = refs.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted.dedup();
    for n in sorted {
        let shown = to_latex(&Expr::symbol(format!("{PLACEHOLDER}_{n}")));
        latex = latex.replace(&shown, &format!(r"\$ {n}"));
    }
    latex
}

fn shown(expr: &Expr) -> ValueDto {
    ValueDto { text: to_text(expr), latex: to_latex(expr) }
}

struct Outcome {
    output: Option<ValueDto>,
    status: CasStatus,
    error: Option<ErrorDto>,
    /// Det senere rader får når de viser til denne.
    result: Option<Expr>,
}

impl Outcome {
    fn failed(error: ErrorDto) -> Self {
        Outcome { output: None, status: CasStatus::Error, error: Some(error), result: None }
    }
}

fn run(mode: CasMode, expr: Expr, objects: &[Object], cas: &dyn Cas) -> Outcome {
    if size(&expr) > MAX_NODES {
        return Outcome::failed(error("tooLarge", None));
    }
    let ok = |output, result| Outcome {
        output: Some(output),
        status: CasStatus::Ok,
        error: None,
        result: Some(result),
    };
    let echo = |expr: Expr| Outcome {
        output: Some(shown(&expr)),
        status: CasStatus::Echo,
        error: None,
        result: Some(expr),
    };
    if mode == CasMode::Numeric {
        let target = match &expr {
            Expr::Assign { params: None, value, .. } => value,
            other => other,
        };
        return match StoreEnv::new(objects).value(target) {
            Ok(value) => {
                let dto = value.dto();
                let result = skolecas_expr::parse(&dto.text).unwrap_or_else(|_| target.clone());
                ok(dto, result)
            }
            Err(e) => Outcome::failed(eval_error(&e)),
        };
    }
    let answer = cas
        .eval_command(mode, &expr, &definitions(objects))
        .or_else(|| (mode == CasMode::Exact).then(|| cas.simplify(&expr).map(Ok)).flatten());
    match answer {
        Some(Ok(result)) => ok(shown(&result), result),
        Some(Err(message)) => {
            Outcome::failed(ErrorDto { code: "cas".to_owned(), name: None, message })
        }
        None => echo(expr),
    }
}

/// Regn ut alle radene i rekkefølge mot dokumentet slik det er nå.
pub(crate) fn evaluate(rows: &[SavedCasRow], objects: &[Object], cas: &dyn Cas) -> Vec<CasRowDto> {
    let mut results: Vec<Option<Expr>> = Vec::new();
    let mut out = Vec::new();
    for (index, saved) in rows.iter().enumerate() {
        let row = index + 1;
        let (latex, outcome) = match parse_row(&saved.input, row, objects) {
            Ok((expr, refs)) => {
                let latex = input_latex(&expr, &refs);
                let outcome = match substitute(&expr, &results) {
                    Some(full) => run(saved.mode, full, objects, cas),
                    None => Outcome::failed(error("unknownRow", None)),
                };
                (latex, outcome)
            }
            Err(e) => (
                String::new(),
                Outcome::failed(ErrorDto { code: e.code, name: e.name, message: e.message }),
            ),
        };
        results.push(outcome.result);
        out.push(CasRowDto {
            row,
            input: saved.input.clone(),
            mode: saved.mode,
            input_latex: latex,
            output: outcome.output,
            status: outcome.status,
            error: outcome.error,
        });
    }
    out
}
