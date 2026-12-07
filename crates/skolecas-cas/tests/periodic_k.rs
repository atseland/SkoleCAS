//! Periodiske løsninger: generell form, k-begrensning og intervall.
use skolecas_cas::{Mode, eval_command, simplify};
use skolecas_expr::{Expr, parse, to_text};

fn run(text: &str) -> String {
    let e = match text.split_once('(') {
        Some((head, rest)) if rest.contains(":=") && skolecas_cas::is_command(head) => {
            let inner = rest.strip_suffix(')').unwrap();
            Expr::call(head, vec![parse(inner).unwrap()])
        }
        _ => parse(text).unwrap_or_else(|e| panic!("{text}: {e}")),
    };
    let r = match e {
        Expr::Call { name, args } if skolecas_cas::is_command(&name) => eval_command(&name, &args, Mode::Exact),
        other => simplify(&other),
    };
    match r {
        Ok(e) => format!("{}   [{}]", skolecas_cas::display_text(&e), to_text(&e)),
        Err(e) => format!("ERR {e}"),
    }
}

#[test]
fn probe() {
    for t in [
        "Løs(sin(1/x) = 0)",
        "Løs(sin(x)/x = 0)",
        "Løs(sin(x^2) = 0)",
    ] {
        println!("{t}\n   => {}", run(t));
    }
}
