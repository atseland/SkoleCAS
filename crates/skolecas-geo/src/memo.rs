//! Hukommelse for symbolske svar. Svaret er bestemt av definisjonen, vinkelenheten og det motoren
//! kan slå opp, så nøkkelen er nettopp det: definisjonen og alle navnene den kan nå, med hva de
//! står for nå. Da trengs ingen ugyldiggjøring ved angring, lasting eller omdøping.

use skolecas_expr::Message;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::time::Duration;

use skolecas_cas::GraphPoints;
use skolecas_expr::Expr;

use crate::expression;
use crate::symbolic::{Binding, Lookup};

/// Flest svar som huskes før hukommelsen tømmes.
const ENTRIES: usize = 1024;
/// Svar som regnes ut raskere enn dette, er ikke verdt plassen.
const WORTH_KEEPING: Duration = Duration::from_micros(200);
/// Feil etter lengre tid kan skyldes tidsgrensen i motoren og huskes ikke.
const SLOW_FAILURE: Duration = Duration::from_secs(1);

type Answer = Result<Expr, Message>;

/// Svaret på et spørsmål om punkter på en graf.
type Points = Result<GraphPoints, Message>;

thread_local! {
    static ANSWERS: RefCell<HashMap<String, Answer>> = RefCell::new(HashMap::new());
    static POINTS: RefCell<HashMap<String, Points>> = RefCell::new(HashMap::new());
}

fn names<'a>(expr: &'a Expr, stack: &mut Vec<String>, hooks: &mut Vec<(&'a str, &'a [Expr])>) {
    match expr {
        Expr::Symbol(s) => stack.push(s.clone()),
        Expr::Call { name, args } => {
            stack.push(name.clone());
            if expression::is_hook(name) {
                hooks.push((name, args));
            }
        }
        _ => {}
    }
    for child in expr.children() {
        names(child, stack, hooks);
    }
}

fn describe(out: &mut String, expr: &Expr, lookup: &dyn Lookup, stack: &mut Vec<String>) {
    let mut hooks = Vec::new();
    names(expr, stack, &mut hooks);
    for (name, args) in hooks {
        let _ = write!(out, "|{name}{args:?}={:?}", lookup.hook(name, args));
    }
}

/// Nøkkelen til svaret på `expr` slik navnene står nå.
pub(crate) fn key(expr: &Expr, lookup: &dyn Lookup, degrees: bool) -> String {
    let mut out = format!("{degrees}|{expr:?}");
    let mut stack = Vec::new();
    let mut seen = BTreeSet::new();
    describe(&mut out, expr, lookup, &mut stack);
    while let Some(name) = stack.pop() {
        // `f'` slår også opp `f`.
        let base = name.trim_end_matches('\'');
        if base.len() < name.len() {
            stack.push(base.to_owned());
        }
        if !seen.insert(name.clone()) {
            continue;
        }
        let binding = lookup.binding(&name);
        let _ = write!(out, "|{name}={binding:?}");
        match &binding {
            Some(Binding::Function { pieces, .. }) => {
                for piece in pieces {
                    describe(&mut out, &piece.value, lookup, &mut stack);
                    if let Some(condition) = &piece.condition {
                        describe(&mut out, condition, lookup, &mut stack);
                    }
                }
            }
            Some(Binding::Value(e)) => describe(&mut out, e, lookup, &mut stack),
            Some(Binding::Sequence(s)) => {
                for e in s.formula.iter().map(|(_, e)| e).chain(s.starts.values()) {
                    describe(&mut out, e, lookup, &mut stack);
                }
            }
            Some(Binding::Unusable) | None => {}
        }
        // Motoren spør også om hva slags navn det er, og om definisjonen slik den er skrevet
        // (`Forklaringsgrad(f)` leser dataene bak regresjonen).
        let _ = write!(
            out,
            "|{}{}{}",
            u8::from(lookup.defines(&name)),
            u8::from(lookup.is_list(&name)),
            u8::from(lookup.is_matrix(&name)),
        );
        if let Some(written) = lookup.definition(&name) {
            let _ = write!(out, ":={written:?}");
            describe(&mut out, &written, lookup, &mut stack);
        }
    }
    out
}

pub(crate) fn get(key: &str) -> Option<Answer> {
    ANSWERS.with_borrow(|a| a.get(key).cloned())
}

pub(crate) fn put(key: String, answer: &Answer, cost: Duration) {
    if cost < WORTH_KEEPING || (answer.is_err() && cost > SLOW_FAILURE) {
        return;
    }
    ANSWERS.with_borrow_mut(|a| {
        if a.len() >= ENTRIES {
            a.clear();
        }
        a.insert(key, answer.clone());
    });
}

pub(crate) fn get_points(key: &str) -> Option<Points> {
    POINTS.with_borrow(|a| a.get(key).cloned())
}

pub(crate) fn put_points(key: String, answer: &Points, cost: Duration) {
    if cost < WORTH_KEEPING || (answer.is_err() && cost > SLOW_FAILURE) {
        return;
    }
    POINTS.with_borrow_mut(|a| {
        if a.len() >= ENTRIES {
            a.clear();
        }
        a.insert(key, answer.clone());
    });
}

#[cfg(test)]
mod tests {
    use crate::Construction;
    use crate::symbolic;

    use super::*;

    fn add(c: &mut Construction, text: &str) {
        let expr = c.parse(text).expect("tolkes");
        c.input(expr).expect("legges inn");
    }

    #[test]
    fn the_key_follows_everything_the_engine_can_reach() {
        let mut c = Construction::new();
        add(&mut c, "a = 2");
        add(&mut c, "f(x) = a*x^2");
        let ask = c.parse("Deriver(f)").expect("tolkes");
        let first = key(&ask, &symbolic::lookup(&c), false);
        assert_eq!(first, key(&ask, &symbolic::lookup(&c), false));
        assert_ne!(first, key(&ask, &symbolic::lookup(&c), true));
        // `a` nås bare gjennom `f`.
        let a = c.find("a").expect("a");
        c.set_number(a, 3.0).expect("tall");
        assert_ne!(first, key(&ask, &symbolic::lookup(&c), false));
        c.set_number(a, 2.0).expect("tall");
        assert_eq!(first, key(&ask, &symbolic::lookup(&c), false));
    }

    #[test]
    fn the_key_follows_the_data_behind_a_regression() {
        let mut c = Construction::new();
        for text in ["d = 2", "A = (1, 1 + d)", "B = (2, 2 - 2d)", "C = (3, 3 + d)"] {
            add(&mut c, text);
        }
        add(&mut c, "l = {A, B, C}");
        add(&mut c, "f(x) = RegLin(l)");
        // Regresjonslinjen er den samme for alle `d`; bare dataene endres.
        let ask = c.parse("Forklaringsgrad(f)").expect("tolkes");
        let first = key(&ask, &symbolic::lookup(&c), false);
        let d = c.find("d").expect("d");
        c.set_number(d, 3.0).expect("tall");
        assert_ne!(first, key(&ask, &symbolic::lookup(&c), false));
        c.set_number(d, 2.0).expect("tall");
        assert_eq!(first, key(&ask, &symbolic::lookup(&c), false));
    }
}
