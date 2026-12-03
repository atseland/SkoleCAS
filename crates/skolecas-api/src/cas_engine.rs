//! Koblingen til `skolecas-cas`: adapteren bak [`Cas`], og de eksakte verdiene i algebrafeltet.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use skolecas_expr::{Expr, Number};
use skolecas_geo::angles;
use skolecas_geo::symbolic::{self, Binding, Lookup};
use skolecas_geo::{Construction, Definition as Source, GeoObject, ObjectId, ObjectKind};

use crate::{Cas, CasMode, Definition, Definitions, ValueDto, cas_rows, format};

/// Gjeldende siffer i numeriske svar.
const DIGITS: u8 = 10;
/// Så mange svar huskes før hukommelsen tømmes.
const CACHE: usize = 256;

type Answer = Result<Expr, String>;

/// Den symbolske motoren. Radene regnes ut på nytt ved hver endring i dokumentet, så svarene
/// huskes til spørsmålet eller definisjonene endrer seg.
#[derive(Default)]
pub struct SymbolicCas {
    answers: Mutex<HashMap<String, Answer>>,
}

/// Definisjonene i en CAS-rad sett fra motoren.
struct Scope<'a>(&'a Definitions);

impl Lookup for Scope<'_> {
    fn binding(&self, name: &str) -> Option<Binding> {
        self.0.get(name).map(|d| match &d.params {
            Some(params) => Binding::Function { params: params.clone(), body: d.value.clone() },
            None => Binding::Value(d.value.clone()),
        })
    }
}

/// Kommandoen en knapp utfører; `None` for knappene som bare regner ut.
pub(crate) fn command_of(mode: CasMode) -> Option<&'static str> {
    Some(match mode {
        CasMode::Solve => "Løs",
        CasMode::NSolve => "NLøs",
        CasMode::Factor => "Faktoriser",
        CasMode::Expand => "Utvid",
        CasMode::Derivative => "Deriver",
        CasMode::Integral => "Integrer",
        CasMode::Exact | CasMode::Numeric | CasMode::Keep => return None,
    })
}

/// `a = verdi` skrevet på en rad er en likning når raden skal løses.
fn equation(expr: &Expr) -> Expr {
    match expr {
        Expr::Assign { name, params: None, value } => {
            Expr::equation(Expr::symbol(name.clone()), (**value).clone())
        }
        Expr::List(items) => Expr::List(items.iter().map(equation).collect()),
        other => other.clone(),
    }
}

// --- ode ---
/// Spørsmålet med definerte funksjoner satt inn, så vinkelsvar kjennes igjen også da.
pub(crate) fn with_functions(question: &Expr, definitions: &Definitions) -> Expr {
    // Svar fra tidligere rader er forenklet til `sin(π·x/180)`; skrevet i grader er det `sin(x)`.
    angles::degree_form(&symbolic::with_functions(question, &Scope(definitions)))
}
// --- /ode ---

// --- cas-matrices-series-growth-trig ---
/// Svaret slik det leses i dokumentets vinkelenhet. `question` er kommandoen på radianform eller
/// slik den ble skrevet; vinkelsvar på likninger får gradtegn.
pub(crate) fn in_angle_unit(degrees: bool, question: &Expr, result: &Expr) -> Expr {
    if !degrees {
        return result.clone();
    }
    skolecas_cas::degree_solutions(question, result).unwrap_or_else(|| angles::degree_form(result))
}
/// Desimalformen av et svar skrevet i dokumentets vinkelenhet.
pub(crate) fn decimal_of(degrees: bool, read: &Expr) -> skolecas_cas::Result<Expr> {
    if !degrees {
        return skolecas_cas::numeric(read, DIGITS);
    }
    skolecas_cas::degree_decimal(read, DIGITS)
        .unwrap_or_else(|| skolecas_cas::numeric(&angles::radian_form(read), DIGITS))
}
// --- /cas-matrices-series-growth-trig ---

/// Raden slik knappen gjør den om til en kommando. En definisjon beholder navnet utenpå.
pub(crate) fn with_command(mode: CasMode, expr: &Expr) -> Expr {
    let Some(command) = command_of(mode) else { return expr.clone() };
    // En rad som allerede er kommandoen, pakkes ikke inn to ganger.
    if let Expr::Call { name, .. } = expr
        && name == command
    {
        return expr.clone();
    }
    match expr {
        Expr::Assign { params: Some(_), .. } => Expr::call(command, vec![expr.clone()]),
        other if matches!(mode, CasMode::Solve | CasMode::NSolve) => {
            Expr::call(command, vec![equation(other)])
        }
        Expr::Assign { value, .. } => Expr::call(command, vec![(**value).clone()]),
        other => Expr::call(command, vec![other.clone()]),
    }
}

fn compute(mode: CasMode, expr: &Expr, definitions: &Definitions) -> Answer {
    // --- ode --- kurver og retningsfelt er tegninger, ikke svar.
    if let Expr::Call { name, .. } = expr
        && ["NLøsODE", "NSolveODE", "Retningsfelt", "SlopeField"].contains(&name.as_str())
    {
        return Err(format!("«{name}» tegnes i grafikken. Skriv den i algebrafeltet."));
    }
    let scope = Scope(definitions);
    let result = symbolic::evaluate(&with_command(mode, expr), &scope)?;
    if mode != CasMode::Numeric {
        return Ok(result);
    }
    skolecas_cas::eval_command(
        "Numerisk",
        &[result],
        skolecas_cas::Mode::Numeric { digits: DIGITS },
    )
    .map_err(|e| e.to_string())
}

impl Cas for SymbolicCas {
    fn simplify(&self, expr: &Expr) -> Option<Expr> {
        skolecas_cas::simplify(expr).ok()
    }

    fn eval_command(
        &self,
        mode: CasMode,
        expr: &Expr,
        definitions: &Definitions,
    ) -> Option<Answer> {
        if mode == CasMode::Keep {
            return Some(Ok(expr.clone()));
        }
        let key = format!("{mode:?}|{expr:?}|{definitions:?}");
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = answers.get(&key) {
            return Some(known.clone());
        }
        let answer = compute(mode, expr, definitions);
        if answers.len() >= CACHE {
            answers.clear();
        }
        answers.insert(key, answer.clone());
        Some(answer)
    }
}

/// Definisjonene i dokumentet, slik CAS-radene og kalkulatoren ser dem.
pub(crate) fn definitions(c: &Construction) -> Definitions {
    let lookup = symbolic::lookup(c);
    // Målefunksjoner inne i definisjonene regnes ut her; motoren kjenner ikke objektene.
    let measured = |e: &Expr| cas_rows::measured(e, c, &Definitions::new());
    c.objects()
        .filter_map(|o| {
            let definition = match lookup.binding(&o.name)? {
                Binding::Function { params, body } => {
                    Definition { params: Some(params), value: measured(&body) }
                }
                Binding::Value(value) => Definition { params: None, value: measured(&value) },
                Binding::Unusable => return None,
            };
            Some((o.name.clone(), definition))
        })
        .collect()
}

pub(crate) fn shown(expr: &Expr) -> ValueDto {
    // Betingede løsninger skrives «x = a^2 når a ≥ 0».
    ValueDto { text: skolecas_cas::display_text(expr), latex: skolecas_cas::display_latex(expr) }
}

/// Verdien og alt den bygger på er skrevet inn, så den kan regnes eksakt.
fn written_all_the_way(c: &Construction, object: &GeoObject) -> bool {
    let mut stack: Vec<ObjectId> = object.parents().to_vec();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(parent) = c.get(id) else { return false };
        // --- 3d --- målinger i rommet regnes numerisk.
        if !matches!(parent.definition, Source::Expression(_)) || parent.kind.is_space() {
            return false;
        }
        stack.extend(parent.parents());
    }
    true
}

fn literal(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) => true,
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg | skolecas_expr::UnaryOp::Degree, expr } => {
            literal(expr)
        }
        Expr::Tuple(v) | Expr::List(v) => v.iter().all(literal),
        _ => false,
    }
}

/// Det symbolske svaret på et objekt definert med kommandoer: eksakt og som desimaltall.
pub(crate) fn answer(
    object: &GeoObject,
    degrees: bool,
) -> Option<Result<(Expr, ValueDto), String>> {
    let result = match object.symbolic_result()? {
        Ok(result) => result,
        Err(message) => return Some(Err(message.to_owned())),
    };
    // Funksjoner vises uten hodet; det står i definisjonen.
    let result = match result {
        Expr::Assign { value, .. } => value,
        other => other,
    };
    // Koeffisientene i en regresjon er flyttall og avrundes i all visning; den full presisjonen
    // beholdes i objektet.
    let rounded = object.is_regression().then(|| format::short_expr(result));
    let result = rounded.as_ref().unwrap_or(result);
    let exact = shown(result);
    let decimal = match object.kind {
        // Funksjoner og linjer vises i den eksakte formen også i desimalvisningen.
        // --- matrix --- matriser får elementene som desimaltall.
        ObjectKind::List | ObjectKind::Matrix => {
            // --- cas-matrices-series-growth-trig --- svaret står slik det leses i gradmodus;
            // motoren regner i radianer.
            decimal_of(degrees, result)
                .map_or_else(|_| exact.clone(), |e| shown(&format::rounded_expr(&e)))
        }
        _ => exact.clone(),
    };
    Some(Ok((result.clone(), decimal)))
}

fn has_decimal(expr: &Expr) -> bool {
    matches!(expr, Expr::Number(Number::Decimal { .. }))
        || expr.children().into_iter().any(has_decimal)
}

/// Den eksakte, forenklede formen av et inntastet objekt, når den skiller seg fra definisjonen.
pub(crate) fn exact_value(c: &Construction, object: &GeoObject, cas: &dyn Cas) -> Option<Expr> {
    // --- 3d --- objekter i rommet har bare tallverdien.
    if object.kind.is_space() {
        return None;
    }
    let Source::Expression(e) = &object.definition else { return None };
    let value = match e {
        Expr::Assign { value, .. } => value,
        other => other,
    };
    if literal(value) || matches!(object.kind, ObjectKind::Angle | ObjectKind::Text) {
        return None;
    }
    // --- lists --- vektorer og regnede punkter har tallparet som verdi.
    if object.kind == ObjectKind::Vector
        || object.kind == ObjectKind::Point && !matches!(value, Expr::Tuple(_))
    {
        return None;
    }
    let value = &*c.scalar_form(value);
    // --- /lists ---
    let asked = if c.degrees() { angles::radian_form(value) } else { value.clone() };
    let source = if object.kind == ObjectKind::Number {
        if !object.value.is_defined() || !written_all_the_way(c, object) {
            return None;
        }
        symbolic::expand(&asked, &symbolic::lookup(c)).ok()?
    } else {
        asked
    };
    // Desimaltall i et uttrykk med ukjente (en regresjonsmodell, `y = 1.99x`) står slik de er;
    // omskrevet til brøker sier de ingenting mer.
    if has_decimal(&source) && !source.free_symbols().is_empty() {
        return None;
    }
    let simple = cas.simplify(&source)?;
    let simple = if c.degrees() { angles::degree_form(&simple) } else { simple };
    (simple != *value).then_some(simple)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::{parse, to_text};

    #[test]
    fn answers_depend_on_definitions() {
        let cas = SymbolicCas::default();
        let expr = parse("a + 1").unwrap();
        let mut definitions = Definitions::new();
        let run = |d: &Definitions| {
            to_text(&cas.eval_command(CasMode::Exact, &expr, d).unwrap().unwrap())
        };
        assert_eq!(run(&definitions), "a + 1");
        definitions.insert("a".into(), Definition { params: None, value: parse("2").unwrap() });
        assert_eq!(run(&definitions), "3");
    }
}
