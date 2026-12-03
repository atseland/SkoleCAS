//! Leksikalanalysen uten kontekst har sin egen liste over kommandoer med små bokstaver. Den må
//! ikke komme bak motorens tabell.

use skolecas_expr::{Expr, is_builtin_function, parse};

#[test]
fn every_command_name_is_a_call_even_without_a_context() {
    let products: Vec<String> = skolecas_cas::command_names()
        .map(str::to_lowercase)
        .filter(|name| !is_builtin_function(name))
        .filter(|name| !matches!(parse(&format!("{name}(u)")), Ok(Expr::Call { .. })))
        .collect();
    assert!(products.is_empty(), "mangler i COMMAND_WORDS: {products:?}");
}
