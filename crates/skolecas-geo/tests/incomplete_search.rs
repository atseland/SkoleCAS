//! Et numerisk søk som ikke kan se alle løsningene, skal si fra.

use skolecas_geo::{Construction, ObjectId, Suggestion, WHOLE_LINE};

fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn incomplete(c: &Construction, id: ObjectId) -> bool {
    c.get(id).expect("objektet finnes").search_incomplete()
}

/// Svinger uendelig tett mot null.
const DENSE: &str = "f(x) := sin(1/x), -1 <= x <= 1";

#[test]
fn a_chosen_interval_says_when_the_search_could_not_see_everything() {
    let mut c = Construction::new();
    input(&mut c, DENSE);
    input(&mut c, "g(x) := sin(x), -1 <= x <= 1");
    input(&mut c, "h(x) := sin(x), 0 <= x <= 3");
    input(&mut c, "k(x) := sin(1/x), 0.2 <= x <= 3");
    for (line, expected) in [
        ("A = Nullpunkt(f, 1)", true),
        ("B = Ekstremalpunkt(f, 1)", true),
        ("C = GrafSkjæring(f, g, 1, -1, 1)", true),
        ("D = Nullpunkt(g, 1)", false),
        ("E = Ekstremalpunkt(h, 1)", false),
        ("F = Nullpunkt(k, 1)", false),
    ] {
        let id = input(&mut c, line)[0];
        assert_eq!(incomplete(&c, id), expected, "{line}");
    }
    // Flagget følger intervallet gjennom lagring og omregning.
    let records = c.export().expect("kan lagres");
    let back = Construction::import(&records, c.rows().to_vec()).expect("kan åpnes");
    assert!(incomplete(&back, back.find("A").unwrap()));
    assert!(!incomplete(&back, back.find("D").unwrap()));
}

#[test]
fn the_flag_goes_away_when_the_graph_calms_down() {
    let mut c = Construction::new();
    input(&mut c, "a = 1");
    input(&mut c, "f(x) := sin(a/x), -1 <= x <= 1");
    let id = input(&mut c, "A = Nullpunkt(f, 1)")[0];
    assert!(incomplete(&c, id));
    input(&mut c, "f(x) = x - a/2");
    assert!(!incomplete(&c, id));
}

/// Punktene på samme graf deler søket; alle skal likevel si fra.
#[test]
fn shared_searches_flag_every_point() {
    let mut c = Construction::new();
    input(&mut c, "a = 1");
    let f = input(&mut c, "f(x) := sin(a/x), -1 <= x <= 1")[0];
    let first = input(&mut c, "A = Nullpunkt(f, 1)")[0];
    let second = input(&mut c, "B = Nullpunkt(f, 2)")[0];
    input(&mut c, "a = 2");
    assert!(incomplete(&c, first) && incomplete(&c, second));
    let (_, unseen) = c.suggestion_count_checked(f, Suggestion::Roots);
    assert!(unseen);
    let (from, to) = WHOLE_LINE;
    for id in c.apply_suggestion(f, Suggestion::Extrema, from, to).expect("finner punkter") {
        assert!(incomplete(&c, id));
    }
}
