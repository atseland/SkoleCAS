//! Fordelingskommandoene i uttrykk: `Binomisk(10, 0.5, 3, sann)`, `Normal(μ, σ, x)` …
//!
//! Selve utregningen ligger i [`skolecas_num::distribution_command`]; her er koblingen til
//! konstruksjonen. Et objekt brukeren har gitt samme navn, går foran kommandoen. Fordelingen heter
//! `Normalfordeling`; `Normal` er også det gamle navnet på `Vinkelrett`. `Normal` tolkes etter
//! argumentene: tre eller fire tall er fordelingen, geometri er den vinkelrette linjen.

use skolecas_expr::Expr;
use skolecas_expr::commands::{self, Owner};
use skolecas_num::distribution_command;

use crate::ObjectKind;
use crate::construction::State;

/// Verdiene argumentet `kumulativ` kan skrives med, utover tall.
const FLAGS: [(&str, f64); 4] = [("sann", 1.0), ("usann", 0.0), ("true", 1.0), ("false", 0.0)];

/// Verdien av `sann`, `usann`, `true` og `false`.
pub(crate) fn flag_value(name: &str) -> Option<f64> {
    FLAGS.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

pub(crate) fn flag_names() -> impl Iterator<Item = &'static str> {
    FLAGS.iter().map(|(n, _)| *n)
}

/// Er dette et kall av en fordelingskommando med så mange argumenter?
pub(crate) fn is_call(name: &str, arity: usize) -> bool {
    distribution_command(name).is_some_and(|c| c.accepts(arity))
}

/// Er argumentet et tall (og ikke geometri)?
pub(crate) fn is_numeric(state: &State, arg: &Expr) -> bool {
    match arg {
        Expr::Symbol(name) => match state.by_name(name) {
            Ok(object) => object.kind.is_numeric() || object.kind == ObjectKind::Function,
            Err(_) => true,
        },
        Expr::Tuple(_) | Expr::List(_) | Expr::Equation { .. } => false,
        Expr::Call { name, args } => !crate::command::takes(state, name, args),
        _ => true,
    }
}

pub(crate) const NORMAL_HINT: &str = "«Normal» med tall er normalfordelingen: skriv \
    Normalfordeling(μ, σ, x). Den vinkelrette linjen er Vinkelrett(linje, punkt).";

/// Skal kallet tolkes som en fordeling? `Normal` med geometri som argumenter er aldri det.
pub(crate) fn claims(state: &State, name: &str, args: &[Expr]) -> bool {
    // `Normal` er også en konstruksjon; da er det fordelingen bare med tall.
    is_call(name, args.len())
        && (commands::find(Owner::Construction, name).is_none()
            || args.iter().all(|a| is_numeric(state, a)))
}

/// Sannhetsordet argumentet på plass `position` er, når det er plassen til `kumulativ`.
pub(crate) fn flag_argument<'a>(name: &str, position: usize, arg: &'a Expr) -> Option<&'a str> {
    let Expr::Symbol(word) = arg else { return None };
    let place = distribution_command(name).and_then(|c| c.cumulative_position());
    (place == Some(position) && flag_value(word).is_some()).then_some(word)
}

/// Kallet med tallargumenter; `None` når navnet ikke er en fordelingskommando.
pub(crate) fn call(name: &str, args: &[f64]) -> Option<f64> {
    let command = distribution_command(name)?;
    command.accepts(args.len()).then(|| command.evaluate(args))
}

#[cfg(test)]
mod tests {
    use crate::{Construction, ObjectKind};

    fn input(c: &mut Construction, text: &str) -> f64 {
        let expr = c.parse(text).expect(text);
        let ids = c.input(expr).expect(text);
        assert_eq!(ids.len(), 1, "{text} skal ikke lage glidere");
        c.value(ids[0]).and_then(|v| v.as_number()).expect(text)
    }

    #[test]
    fn distribution_commands_are_numbers() {
        let mut c = Construction::new();
        assert!((input(&mut c, "Binomial(10, 0.5, 3, true)") - 0.171875).abs() < 1e-14);
        assert!((input(&mut c, "p = Binomisk(10, 0.5, 3, sann)") - 0.171875).abs() < 1e-14);
        // `usann` og `false` gir punktsannsynligheten, aldri den kumulative.
        let point = 120.0 / 1024.0;
        for text in [
            "Binomial(10, 0.5, 3, false)",
            "Binomisk(10, 0.5, 3, usann)",
            "Binomisk(10, 0.5, 3)",
            "Binomisk(10, 0.5, 3, 0)",
        ] {
            assert!((input(&mut c, text) - point).abs() < 1e-14, "{text}");
        }
        assert!(
            (input(&mut c, "Normal(0, 1, 1.96, sann)") - 0.975_002_104_851_779_5).abs() < 1e-14
        );
        assert!((input(&mut c, "InversNormal(0, 1, 0.975)") - 1.959_963_984_540_054).abs() < 1e-11);
        assert!((input(&mut c, "Poisson(3, 2)") - 4.5 * (-3.0f64).exp()).abs() < 1e-14);
        // Ugyldige parametre gir en udefinert verdi, ikke en feil.
        let expr = c.parse("Normal(0, -1, 2)").unwrap();
        let id = c.input(expr).unwrap()[0];
        assert!(c.value(id).is_some_and(|v| !v.is_defined()));
    }

    #[test]
    fn parameters_become_sliders_and_functions_work() {
        let mut c = Construction::new();
        let expr = c.parse("f(x) = Normal(0, s, x, usann)").unwrap();
        let ids = c.input(expr).unwrap();
        assert_eq!(ids.len(), 2, "funksjonen og glideren s");
        let value = c.eval_function(ids[0], &[0.0]).unwrap();
        assert!((value - 0.398_942_280_401_432_7).abs() < 1e-14);
        let expr = c.parse("g(x) = Normal(0, 1, x, true)").unwrap();
        let ids = c.input(expr).unwrap();
        assert_eq!(ids.len(), 1);
        assert!((c.eval_function(ids[0], &[0.0]).unwrap() - 0.5).abs() < 1e-14);
    }

    #[test]
    fn perpendicular_command_keeps_its_name() {
        let mut c = Construction::new();
        for text in ["A = (0, 0)", "B = (2, 0)", "C = (1, 1)", "g = Linje(A, B)"] {
            let expr = c.parse(text).unwrap();
            c.input(expr).unwrap();
        }
        let expr = c.parse("h = Normal(g, C)").unwrap();
        let id = c.input(expr).unwrap()[0];
        assert_eq!(c.get(id).unwrap().kind, ObjectKind::Line);
    }

    #[test]
    fn normal_is_read_from_its_arguments() {
        let mut c = Construction::new();
        for text in ["A = (0, 0)", "B = (2, 0)", "C = (1, 1)", "g = Linje(A, B)", "m = 0"] {
            let expr = c.parse(text).unwrap();
            c.input(expr).unwrap();
        }
        for text in ["Normal(g, C)", "Vinkelrett(g, C)", "Perpendicular(g, C)"] {
            let expr = c.parse(text).unwrap();
            let id = c.input(expr).unwrap()[0];
            assert_eq!(c.get(id).unwrap().kind, ObjectKind::Line, "{text}");
        }
        assert!((input(&mut c, "Normal(m, 1, 0, sann)") - 0.5).abs() < 1e-14);
        assert!((input(&mut c, "Normalfordeling(m, 1, 0)") - 0.5).abs() < 1e-14);
        // Geometri blir aldri en fordeling, og tall aldri en linje.
        for text in ["Normal(g, C, 1)", "Normal(1, 2)"] {
            let expr = c.parse(text).unwrap();
            let error = c.input(expr).expect_err(text).to_string();
            assert!(error.contains("Normal"), "{text}: {error}");
        }
    }

    #[test]
    fn saved_and_loaded() {
        let mut c = Construction::new();
        input(&mut c, "sannsynlighet = Binomisk(10, 0.5, 3, sann)");
        input(&mut c, "q = Normal(0, 1, 1, false)");
        let copy = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
        let values = |c: &Construction| {
            c.objects().map(|o| (o.name.clone(), o.value.as_number())).collect::<Vec<_>>()
        };
        assert_eq!(values(&copy), values(&c));
    }
}
