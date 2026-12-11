//! CAS-kommandoene slik kommandoregisteret beskriver dem: de leses som kall, og antallet
//! argumenter stemmer.

use skolecas_cas::{CasError, Mode};
use skolecas_expr::commands::{self, Arity, Owner};
use skolecas_expr::{Expr, is_builtin_function, parse};

#[test]
fn every_command_name_is_a_call_even_without_a_context() {
    let products: Vec<String> = skolecas_cas::command_names()
        .map(str::to_lowercase)
        .filter(|name| !is_builtin_function(name))
        .filter(|name| !matches!(parse(&format!("{name}(u)")), Ok(Expr::Call { .. })))
        .collect();
    assert!(products.is_empty(), "leses ikke som kall: {products:?}");
}

/// Antallet argumenter i kommandoregisteret stemmer med motoren: utenfor det gis brukshjelpen,
/// med parameternavnene derfra.
#[test]
fn the_command_table_tells_the_arity_the_engine_enforces() {
    let mut wrong = Vec::new();
    for row in commands::of(Owner::Cas) {
        let (min, max) = (usize::from(row.arity.min), usize::from(row.arity.max));
        let above = (row.arity.max != Arity::ANY).then(|| [max + 1, max + 2]);
        for count in (0..min).chain(above.into_iter().flatten()) {
            let args = vec![Expr::symbol("x"); count];
            match skolecas_cas::eval_command(row.name(), &args, Mode::Exact) {
                Err(CasError::Arguments { parameters, .. }) => {
                    assert_eq!(parameters, row.parameters());
                }
                other => wrong.push(format!("{} med {count}: {other:?}", row.name())),
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
