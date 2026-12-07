//! G7: rekker i CAS-raden, og løsning av likninger med en rekke i.

use skolecas_api::{CasMode, CasResult, Session};

fn cas(s: &mut Session, id: usize, line: &str) -> String {
    match s.cas_eval(id, line, CasMode::Exact) {
        CasResult::Ok { row } => {
            row.output.map_or_else(|| format!("FEIL {:?}", row.error), |o| o.text)
        }
        other => format!("{other:?}"),
    }
}

#[test]
fn solving_with_a_geometric_series_keeps_the_convergence_condition() {
    let mut s = Session::new();
    // Kvotienten 1/x krever |x| > 1.
    assert_eq!(cas(&mut s, 1, "Løs(Rekke(3 x^(-k); k, 0, ∞) = 9; x)"), "{x = 3/2}");
    // x = 1/3 løser 3x/(x - 1) = -3/2, men rekken divergerer der.
    assert_eq!(cas(&mut s, 2, "Løs(Rekke(3 x^(-k); k, 0, ∞) = -3/2; x)"), "{}");
    assert_eq!(cas(&mut s, 3, "Løs(Rekke(3 x^(-k); k, 0, ∞) = 1; x)"), "{}");
}

#[test]
fn solving_with_a_defined_series_function() {
    let mut s = Session::new();
    cas(&mut s, 1, "s(x) := Rekke(2 (2x-3)^k; k, 0, ∞)");
    assert_eq!(cas(&mut s, 2, "Løs(s(x) = 2, 1 <= x <= 2; x)"), "{x = 3/2}");
    assert_eq!(cas(&mut s, 3, "Løs(s(x) = 2; x)"), "{x = 3/2}");
    // -1/(x - 2) = 1/2 gir x = 0, utenfor konvergensområdet 1 < x < 2.
    assert_eq!(cas(&mut s, 4, "Løs(s(x) = 1/2; x)"), "{}");
}
