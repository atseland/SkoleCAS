//! Visningsrekkefølgen til symboler: rekkefølgen de først står i elevens inndata for raden.
//!
//! Bare visning. [`Node`](crate::node::Node) og sammenligning av dem er uendret; `convert` leser
//! rekkefølgen når faktorer og ledd skrives ut. Rekkefølgen er et merke på tråden, som
//! [`budget`](crate::budget)s merker, satt av kalleren rundt ett spørsmål.

use std::cell::RefCell;

use skolecas_expr::Expr;

thread_local! {
    static ORDER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Symbolene i `expr` i den rekkefølgen de først dukker opp, fra venstre mot høyre.
fn symbols_in_order(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Symbol(name) => {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        _ => {
            for child in expr.children() {
                symbols_in_order(child, out);
            }
        }
    }
}

/// Kjør `f` med visningsrekkefølgen hentet fra `question` (inndata til en rad). Gjenoppretter
/// forrige rekkefølge etterpå, så kall kan nøstes.
pub fn with_display_order<R>(question: &Expr, f: impl FnOnce() -> R) -> R {
    let mut order = Vec::new();
    symbols_in_order(question, &mut order);
    let previous = ORDER.with(|o| o.replace(order));
    struct Restore(Vec<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ORDER.with(|o| *o.borrow_mut() = std::mem::take(&mut self.0));
        }
    }
    let _restore = Restore(previous);
    f()
}

/// Plassen til `name` i inndata; symboler som ikke står der kommer etter alle som gjør det.
pub(crate) fn rank(name: &str) -> usize {
    ORDER.with(|o| o.borrow().iter().position(|s| s == name).unwrap_or(usize::MAX))
}
