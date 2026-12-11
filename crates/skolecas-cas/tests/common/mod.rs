//! Delt av testene som skriver kommandoene som tekst.

use skolecas_cas::command_op;
use skolecas_expr::commands::CasOp;
use skolecas_expr::{Expr, parse, to_text};

/// `Nullpunkt(f, a, b)` og de andre punktkommandoene med et intervall som argument finnes ikke
/// lenger: definisjonsmengden hører til funksjonen. Testene som skrev intervallet slik, får det
/// som `f(x) := …, a <= x <= b` her, så dekningen av intervallsøket er den samme.
#[allow(dead_code, reason = "brukes bare av noen av testfilene som deler modulen")]
pub fn on_domain(name: &str, args: Vec<Expr>) -> Vec<Expr> {
    let pointed = matches!(
        command_op(name),
        Some(
            CasOp::Roots
                | CasOp::Extremum
                | CasOp::LocalMaximum
                | CasOp::LocalMinimum
                | CasOp::StationaryInflection
                | CasOp::Inflection
        )
    );
    let [body, from, to] = args.as_slice() else { return args };
    if !pointed {
        return args;
    }
    let text = format!("f(x) := {}, {} <= x <= {}", to_text(body), to_text(from), to_text(to));
    vec![parse(&text).unwrap_or_else(|e| panic!("{text}: {e}"))]
}
