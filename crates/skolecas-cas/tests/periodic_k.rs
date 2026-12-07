//! Periodiske løsninger: generell form, k-begrensning og intervall.
use skolecas_cas::{Mode, eval_command, simplify};
use skolecas_expr::{Expr, parse, to_text};

fn run(text: &str) -> String {
    let e = parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let r = match e {
        Expr::Call { name, args } => eval_command(&name, &args, Mode::Exact),
        other => simplify(&other),
    };
    match r {
        Ok(e) => to_text(&e),
        Err(e) => format!("ERR {e}"),
    }
}

#[test]
fn probe() {
    for t in [
        "Løs(sin(x) = 0, x >= 0)",
        "Løs({sin(x) = 0, x > 0}, x)",
        "Løs({cos(x) = 1/2, x <= 1}, x)",
        "Løs({sin(x) = 0, x >= 1000}, x)",
        "Løs((12*m - cos(6*m) + 1)/m = 12, m)",
        "Løs(Integral(sin(m x) + 2, x, 0, 6) = 12, m)",
        "Nullpunkt(sin(x))",
        "Løs(sin(x)=0)",
    ] {
        println!("{t}\n   => {}", run(t));
    }
}
