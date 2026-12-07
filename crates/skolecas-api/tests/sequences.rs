//! Rekursive følger i CAS-radene: tre skrivemåter for samme definisjon, og reglene for
//! startverdier, `n >= k` og leddnummer.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

/// Radene i et CAS-dokument, én etter én.
struct Rows {
    host: Host,
    count: usize,
}

impl Rows {
    fn new() -> Self {
        Rows { host: Host::new(None), count: 0 }
    }

    /// Skriv neste rad og gi raden slik den ble regnet ut.
    fn add(&mut self, text: &str) -> Value {
        self.count += 1;
        let args = json!({ "row": self.count, "text": text, "mode": "exact" });
        let reply =
            rpc::call(&mut self.host, "cas_eval", args).unwrap_or_else(|e| panic!("{text}: {e}"));
        reply["row"].clone()
    }

    fn ok(&mut self, text: &str) -> String {
        let row = self.add(text);
        assert_eq!(row["status"], "ok", "{text}: {row}");
        row["output"]["text"].as_str().unwrap_or_default().to_owned()
    }

    fn code(&mut self, text: &str) -> (String, Value) {
        let row = self.add(text);
        assert_eq!(row["status"], "error", "{text}: {row}");
        (row["error"]["code"].as_str().unwrap().to_owned(), row["error"]["params"].clone())
    }
}

/// Definisjonen i de tre skrivemåtene, som rader.
fn spellings() -> [Vec<&'static str>; 3] {
    [
        vec!["a(n) := Følge(2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4; n >= 3)"],
        vec!["a(n) := Følge(2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4)"],
        vec!["a(1) := 2", "a(2) := 4", "a(n) := 2a(n-1) + 3a(n-2)"],
    ]
}

#[test]
fn the_three_spellings_define_the_same_sequence() {
    for rows in spellings() {
        let mut doc = Rows::new();
        for row in &rows {
            doc.ok(row);
        }
        let name = rows.join(" / ");
        assert_eq!(doc.ok("a(10)"), "29524", "{name}");
        assert_eq!(doc.ok("a(1)"), "2", "{name}");
        assert_eq!(doc.ok("a(2)"), "4", "{name}");
        assert_eq!(
            doc.ok("Følge(a(n); 1 <= n <= 10)"),
            "{2, 4, 14, 40, 122, 364, 1094, 3280, 9842, 29524}"
        );
        assert_eq!(doc.ok("Sum(a(n); n, 1, 30)"), "154418349070986", "{name}");
        assert_eq!(
            doc.ok("Sum(a(k); k, 1, 82)"),
            "997709598546834982383561668893087258806",
            "{name}"
        );
        // Mot den eksplisitte formelen a(n) = (3^n - (-1)^n)/2.
        assert_eq!(doc.ok("a(20) - (3^20 - 1)/2"), "0", "{name}");
        assert_eq!(doc.ok("a(21) - (3^21 + 1)/2"), "0", "{name}");
    }
}

#[test]
fn the_starting_values_may_come_after_the_formula() {
    let mut doc = Rows::new();
    doc.ok("a(n) := 2a(n-1) + 3a(n-2)");
    // Før startverdiene er skrevet, sier svaret hva som mangler.
    let (code, params) = doc.code("a(10)");
    assert_eq!(
        (code.as_str(), params["missing"].as_str()),
        ("sequence.missingStarts", Some("a(1), a(2)"))
    );
    doc.ok("a(2) := 4");
    doc.ok("a(1) := 2");
    assert_eq!(doc.ok("a(10)"), "29524");
}

#[test]
fn starting_values_alone_are_not_a_sequence() {
    let mut doc = Rows::new();
    doc.ok("a(1) := 2");
    assert_eq!(doc.code("a(3)").0, "sequence.noFormula");
}

#[test]
fn exact_big_integers() {
    let mut doc = Rows::new();
    doc.ok("a(n) := Følge((a(n-1) - 1)^2, a(1) = 5)");
    assert_eq!(doc.ok("a(6)"), "6337960442777829376");
    // Når tallet blir for stort, er svaret en feilkode og ikke et gjett.
    assert_eq!(doc.code("a(40)").0, "tooLarge");
}

#[test]
fn terms_are_computed_by_iteration_so_a_long_sequence_is_fast() {
    let mut doc = Rows::new();
    doc.ok("a(n) := Følge(a(n-1) + 2, a(1) = 1)");
    assert_eq!(doc.ok("a(1000)"), "1999");
    assert_eq!(doc.ok("Sum(a(k); k, 1, 900)"), "810000");
}

#[test]
fn a_formula_needs_as_many_starting_values_as_it_looks_back() {
    let mut doc = Rows::new();
    let (code, params) = doc.code("a(n) := Følge(2a(n-1) + 3a(n-2), a(1) = 2)");
    assert_eq!(code, "sequence.missingStarts");
    assert_eq!(params["name"], "a");
    assert_eq!(params["missing"], "a(2)");
    let (code, params) = doc.code("b(n) := Følge(b(n-1) + b(n-3), b(1) = 1, b(2) = 1)");
    assert_eq!(
        (code.as_str(), params["missing"].as_str()),
        ("sequence.missingStarts", Some("b(3)"))
    );
    // Flere startverdier enn formelen trenger går bra.
    doc.ok("c(n) := Følge(c(n-1) + 1, c(1) = 5, c(2) = 6, c(3) = 7)");
    assert_eq!(doc.ok("c(6)"), "10");
    // Et hull i startverdiene sies også.
    let (code, params) = doc.code("d(n) := Følge(d(n-1) + 1, d(1) = 5, d(3) = 7)");
    assert_eq!(
        (code.as_str(), params["missing"].as_str()),
        ("sequence.missingStarts", Some("d(2)"))
    );
}

#[test]
fn n_greater_than_k_must_fit_the_starting_values() {
    let mut doc = Rows::new();
    doc.ok("a(n) := Følge(a(n-1) + a(n-2), a(1) = 1, a(2) = 1; n >= 3)");
    assert_eq!(doc.ok("a(10)"), "55");
    for text in [
        "a(n) := Følge(a(n-1) + a(n-2), a(1) = 1, a(2) = 1; n >= 4)",
        "a(n) := Følge(a(n-1) + a(n-2), a(1) = 1, a(2) = 1; n >= 2)",
        "a(n) := Følge(a(n-1) + a(n-2), a(1) = 1, a(2) = 1; n > 3)",
    ] {
        let (code, params) = doc.code(text);
        assert_eq!(code, "sequence.fromMismatch", "{text}");
        assert_eq!(params["expected"], "3", "{text}");
    }
    doc.ok("b(n) := Følge(b(n-1) + b(n-2), b(1) = 1, b(2) = 1; n > 2)");
    assert_eq!(doc.ok("b(10)"), "55");
}

#[test]
fn indices_below_the_first_or_not_whole_are_errors() {
    for rows in spellings() {
        let mut doc = Rows::new();
        for row in &rows {
            doc.ok(row);
        }
        let (code, params) = doc.code("a(0)");
        assert_eq!((code.as_str(), params["first"].as_str()), ("sequence.belowFirst", Some("1")));
        assert_eq!(doc.code("a(-3)").0, "sequence.belowFirst");
        assert_eq!(doc.code("a(2.5)").0, "sequence.notInteger");
        assert_eq!(doc.code("a(1/2)").0, "sequence.notInteger");
        // 2.0 er et helt tall.
        assert_eq!(doc.ok("a(3.0)"), "14");
        let (code, params) = doc.code("a(1001)");
        assert_eq!((code.as_str(), params["limit"].as_str()), ("sequence.tooFar", Some("1000")));
    }
}

#[test]
fn the_formula_can_only_look_at_earlier_terms() {
    let mut doc = Rows::new();
    assert_eq!(doc.code("a(n) := Følge(a(n+1) + 1, a(1) = 1)").0, "sequence.reference");
    assert_eq!(doc.code("a(n) := Følge(a(n/2) + 1, a(1) = 1)").0, "sequence.reference");
    assert_eq!(doc.code("a(n) := Følge(a(2n) + 1, a(1) = 1)").0, "sequence.reference");
}

#[test]
fn what_follows_the_comma_must_be_starting_values() {
    let mut host = Host::new(None);
    let args = json!({ "row": 1, "text": "a(n) := Følge(a(n-1) + 1, 5)", "mode": "exact" });
    let reply = rpc::call(&mut host, "cas_eval", args).unwrap();
    assert_eq!(reply["code"], "parse.sequencePart", "{reply}");
    // Den gamle skrivemåten uten `Følge` peker til kommandoen.
    let args = json!({ "row": 1, "text": "a(n) := a(n-1) + 1, a(1) = 5", "mode": "exact" });
    let reply = rpc::call(&mut host, "cas_eval", args).unwrap();
    assert_eq!(reply["code"], "parse.sequenceUseCommand", "{reply}");
}

#[test]
fn the_sequence_works_inside_other_definitions_and_expressions() {
    let mut doc = Rows::new();
    doc.ok("a(1) := 2");
    doc.ok("a(n) := 2a(n-1)");
    assert_eq!(doc.ok("a(4) + a(3)"), "24");
    assert_eq!(doc.ok("2a(5) - 1"), "63");
    doc.ok("b(n) := a(n) + 1");
    assert_eq!(doc.ok("b(4)"), "17");
    assert_eq!(doc.ok("Sum(b(k); k, 1, 5)"), "67");
    // Et ukjent leddnummer lar leddet stå.
    assert_eq!(doc.ok("a(k + 1)"), "a(k + 1)");
}

#[test]
fn a_formula_with_if_works_without_starting_values() {
    let mut doc = Rows::new();
    doc.ok("a(n) := hvis(n = 1, 2, 3 a(n-1) - 1)");
    assert_eq!(doc.ok("a(6)"), "365");
    assert_eq!(doc.ok("Sum(a(k); k, 1, 30)"), "154418349071001");
    assert_eq!(doc.code("a(0)").0, "sequence.belowFirst");
}

#[test]
fn a_new_definition_replaces_the_old_one() {
    let mut doc = Rows::new();
    doc.ok("a(n) := Følge(a(n-1) + 1, a(1) = 1)");
    assert_eq!(doc.ok("a(4)"), "4");
    doc.ok("a(n) := Følge(a(n-1) + 2, a(1) = 1)");
    assert_eq!(doc.ok("a(4)"), "7");
}

#[test]
fn a_plain_function_and_an_equation_are_not_sequences() {
    let mut doc = Rows::new();
    doc.ok("f(n) := 2n + 1");
    assert_eq!(doc.ok("Sum(f(k); k, 1, 30)"), "960");
    // `f(2) = 3` uten `:=` er en likning, ikke en startverdi.
    assert_eq!(doc.ok("g(2) = 3"), "g(2) = 3");
    assert_eq!(doc.ok("g(2)"), "g(2)");
}
