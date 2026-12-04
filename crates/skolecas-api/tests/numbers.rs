//! Tall, vinkler og resultatform gjennom kommandotolken, slik grensesnittet ser dem: desimalpunktum
//! overalt, én vinkelenhet per dokument og én regel for når `≈` vises i tillegg til eksakt svar.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

fn host() -> Host {
    Host::new(None)
}

fn call(host: &mut Host, command: &str, args: Value) -> Value {
    rpc::call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
}

fn input(host: &mut Host, text: &str) -> Value {
    call(host, "eval_input", json!({ "text": text }))
}

fn object(host: &mut Host, text: &str) -> Value {
    let reply = input(host, text);
    assert_eq!(reply["status"], "ok", "{text}: {reply}");
    reply["object"].clone()
}

fn cas(host: &mut Host, row: usize, text: &str) -> Value {
    call(host, "cas_eval", json!({ "row": row, "text": text, "mode": "exact" }))
}

fn calculate(host: &mut Host, text: &str) -> Value {
    call(host, "calculate", json!({ "text": text }))
}

fn degrees(host: &mut Host, unit: &str) {
    let mut settings = call(host, "view_state", json!({}))["settings"].clone();
    settings["angleUnit"] = json!(unit);
    call(host, "set_settings", json!({ "settings": settings }));
}

/// Linjene som vises under et objekt, en CAS-rad eller et kalkulatorsvar: `= 1/3`, `≈ 0.5`.
fn lines(result: &Value) -> Vec<String> {
    result
        .as_array()
        .unwrap_or_else(|| panic!("ingen resultatlinjer: {result}"))
        .iter()
        .map(|line| {
            let sign = match line["sign"].as_str().unwrap() {
                "equals" => "=",
                "approx" => "≈",
                "gives" => "→",
                "check" => "✓",
                other => panic!("ukjent tegn {other}"),
            };
            format!("{sign} {}", line["value"]["text"].as_str().unwrap())
        })
        .collect()
}

fn calculated(host: &mut Host, text: &str) -> Vec<String> {
    let reply = calculate(host, text);
    assert_eq!(reply["status"], "ok", "{text}: {reply}");
    lines(&reply["answer"]["result"])
}

#[track_caller]
fn comma(reply: &Value, corrected: &str) {
    let error = if reply["error"].is_object() { &reply["error"] } else { reply };
    assert_eq!(error["code"], "decimalComma", "{reply}");
    assert_eq!(error["params"]["name"], corrected, "{reply}");
}

#[test]
fn a_decimal_comma_is_explained_wherever_it_is_typed() {
    let mut h = host();
    for (text, corrected) in [
        ("f(x) = x^2,5", "2.5"),
        ("K(x) = 100*1,03^x", "1.03"),
        ("p = 0,3", "0.3"),
        ("sin(2,5)", "2.5"),
    ] {
        comma(&input(&mut h, text), corrected);
    }
    comma(&cas(&mut h, 1, "2x+5,5=10"), "5.5");
    comma(&calculate(&mut h, "2,5*4"), "2.5");
    comma(&calculate(&mut h, "sqrt(2,25)"), "2.25");
    object(&mut h, "g(x) = 2x");
    comma(&input(&mut h, "g(2,5)"), "2.5");
}

#[test]
fn commas_between_arguments_and_elements_still_work() {
    let mut h = host();
    for text in ["A = (2,5)", "L = {1,5}", "n = max(2,5)", "m = nCr(5,2)"] {
        object(&mut h, text);
    }
    assert_eq!(calculated(&mut h, "max(2,5)"), ["= 5"]);
}

#[test]
fn number_fields_do_not_accept_a_comma() {
    let mut h = host();
    let mut settings = call(&mut h, "probability_settings", json!({}));
    settings["params"] = json!({ "binomial": { "n": "10", "p": "0,3" } });
    let computed = call(&mut h, "probability_compute", json!({ "settings": settings }));
    assert_eq!(computed["error"]["field"], "p", "{computed}");
    comma(&computed, "0.3");

    let test = json!({ "kind": "zMean", "alpha": "0.05", "alternative": "two",
        "fields": { "mu0": "2,5", "sigma": "1", "mean": "2", "n": "10" } });
    comma(&call(&mut h, "probability_test", json!({ "test": test })), "2.5");
    let data = json!({ "kind": "tMean", "alpha": "0.05", "alternative": "two",
        "fields": { "mu0": "2", "data": "1,5 2,5 3" } });
    comma(&call(&mut h, "probability_test", json!({ "test": data })), "1.5");
    let listed = json!({ "kind": "tMean", "alpha": "0.05", "alternative": "two",
        "fields": { "mu0": "2", "data": "1.5, 2.5, 3" } });
    assert!(call(&mut h, "probability_test", json!({ "test": listed }))["result"].is_object());

    let table = call(&mut h, "table_manual_set", json!({ "id": null, "rows": [["2,5", "1"]] }));
    comma(&table, "2.5");
    object(&mut h, "f(x) = x");
    let id = call(&mut h, "table_functions", json!({}))[0]["id"].clone();
    let values = json!({ "ids": [id], "start": "0", "end": "1", "step": "0,5" });
    comma(&call(&mut h, "table_values", values), "0.5");

    comma(&call(&mut h, "number_fields", json!({ "texts": ["1.5", "−2,5"] })), "2.5");
    let read = call(&mut h, "number_fields", json!({ "texts": ["-1.5", "1/4"] }));
    assert_eq!(read["values"], json!([-1.5, 0.25]));
}

/// Alle tallfelt leser et datatall slik cellene gjør: `2e-3` var 0.002 i tabellen, men `2·e − 3`
/// i sannsynlighetsfeltene.
#[test]
fn every_number_field_reads_data_numbers_alike() {
    let mut h = host();
    let read = call(&mut h, "number_fields", json!({ "texts": ["2e-3", "1.5E1"] }));
    assert_eq!(read["values"], json!([0.002, 15.0]));

    let mut settings = call(&mut h, "probability_settings", json!({}));
    settings["params"] = json!({ "binomial": { "n": "1e1", "p": "2e-1" } });
    let computed = call(&mut h, "probability_compute", json!({ "settings": settings }));
    assert!(computed["error"].is_null(), "{computed}");
    assert_eq!(computed["moments"]["mean"], "2", "{computed}");

    let test = |mu0: &str, data: &str| {
        json!({ "test": { "kind": "tMean", "alpha": "5e-2", "alternative": "two",
            "fields": { "mu0": mu0, "data": data } } })
    };
    let written = call(&mut h, "probability_test", test("2e-3", "1e-3 2e-3 4e-3"));
    let plain = call(&mut h, "probability_test", test("0.002", "0.001 0.002 0.004"));
    assert!(written["result"].is_object(), "{written}");
    assert_eq!(written["result"], plain["result"]);
}

/// Dokumentert begrensning (KJ-15): i uttrykk er `e` tallet e eller første bokstav i et navn, så
/// tierpotens skrives `2*10^3`. Bare datatall (celler, tabeller og tallfelt) leser `2e3` som
/// 2000. I en formel er `1E3` derfor én ganger cellen E3.
#[test]
fn expressions_do_not_read_exponent_notation() {
    let mut h = host();
    let cell = |h: &mut Host, at: &str, text: &str| {
        call(h, "sheet_set", json!({ "cell": at, "text": text }));
        call(h, "sheet_cell", json!({ "cell": at }))["text"].clone()
    };
    assert_eq!(cell(&mut h, "A1", "2e3"), "2000");
    assert_eq!(cell(&mut h, "A2", "=1E3"), "0");
    cell(&mut h, "E3", "5");
    assert_eq!(cell(&mut h, "A2", "=1E3"), "5");
    assert_eq!(calculated(&mut h, "2e3"), ["= 2*e3"]);
    assert_eq!(calculated(&mut h, "2*10^3"), ["= 2000"]);
}

#[test]
fn spreadsheet_cells_do_not_read_a_comma_as_decimal_separator() {
    let mut h = host();
    call(&mut h, "sheet_set", json!({ "cell": "A1", "text": "4" }));
    comma(&call(&mut h, "sheet_set", json!({ "cell": "A1", "text": "2,5" })), "2.5");
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "A1" }))["input"], "4");
    comma(&call(&mut h, "sheet_set", json!({ "cell": "B1", "text": "=A1*2,5" })), "2.5");
    let sum = call(&mut h, "sheet_set", json!({ "cell": "C1", "text": "=Sum(1,5)" }));
    assert!(sum["error"].is_null(), "{sum}");

    // Innliming beholder feltene som tekst og sier fra.
    let pasted = call(&mut h, "sheet_paste", json!({ "cell": "A3", "text": "1,5\t2\n3,25\t4" }));
    assert_eq!(pasted["error"]["code"], "decimalCommaCells", "{pasted}");
    assert_eq!(pasted["error"]["params"]["count"], "2", "{pasted}");
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "A3" }))["kind"], "text");
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "B3" }))["kind"], "number");
    // Brukeren kan be om punktum i stedet.
    call(&mut h, "sheet_use_points", json!({ "range": "A3:B4" }));
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "A3" }))["input"], "1.5");
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "A4" }))["kind"], "number");

    let csv = h.session.sheet_csv();
    assert!(csv.contains("1.5,2"), "{csv}");
}

#[test]
fn old_documents_with_decimal_commas_open_with_the_same_values() {
    let dir = std::env::temp_dir().join(format!("skolecas-numbers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("gammel.skcas");
    let mut document = skolecas_doc::Document::new("gammel");
    document.spreadsheet.insert("A1".to_owned(), "2,5".to_owned());
    document.spreadsheet.insert("B1".to_owned(), "=A1*2".to_owned());
    document.spreadsheet.insert("C1".to_owned(), "'1,5".to_owned());
    document.probability = Some(json!({
        "distribution": "binomial",
        "params": { "binomial": { "n": "10", "p": "0,5" } },
        "test": { "kind": "tMean", "alpha": "0,01", "fields": { "data": "1,5 2,5; 3" } },
    }));
    skolecas_doc::save(&document, &path).unwrap();

    let mut h = host();
    h.open(path).unwrap();
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "A1" }))["input"], "2.5");
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "B1" }))["text"], "5");
    assert_eq!(call(&mut h, "sheet_cell", json!({ "cell": "C1" }))["text"], "1,5");
    let settings = call(&mut h, "probability_settings", json!({}));
    assert_eq!(settings["params"]["binomial"]["p"], "0.5");
    assert_eq!(settings["test"]["alpha"], "0.01");
    assert_eq!(settings["test"]["fields"]["data"], "1.5 2.5; 3");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn spreadsheet_statistics_and_table_follow_the_documents_rounding() {
    let mut h = host();
    call(&mut h, "sheet_set", json!({ "cell": "A1", "text": "=1/3" }));
    call(&mut h, "sheet_set", json!({ "cell": "A2", "text": "=2.5*10^-12" }));
    let cell =
        |h: &mut Host, at: &str| call(h, "sheet_cell", json!({ "cell": at }))["text"].clone();
    assert_eq!(cell(&mut h, "A2"), "2.5·10^-12");
    let mut settings = call(&mut h, "view_state", json!({}))["settings"].clone();
    settings["rounding"] = json!({ "mode": "decimals", "digits": 2 });
    call(&mut h, "set_settings", json!({ "settings": settings }));
    assert_eq!(cell(&mut h, "A1"), "0.33");
    let view = call(&mut h, "sheet_view", json!({ "row": 0, "rows": 3, "col": 0, "cols": 1 }));
    assert_eq!(view["cells"][0]["text"], "0.33", "{view}");
    // Verdiene som kopieres, beholder presisjonen og kan leses tilbake.
    let copied = call(&mut h, "sheet_copy", json!({ "range": "A1:A2", "inputs": false }));
    assert_eq!(copied, "0.3333333333\n2.5e-12");
    let stats = call(&mut h, "stats_one", json!({ "range": "A1:A1" }));
    assert_eq!(stats["result"]["rows"][1]["value"], "0.33", "{stats}");
    object(&mut h, "f(x) = x/3");
    let id = call(&mut h, "table_functions", json!({}))[0]["id"].clone();
    let table =
        call(&mut h, "table_values", json!({ "ids": [id], "start": 1, "end": 1, "step": 1 }));
    assert_eq!(table["table"]["rows"][0]["values"][0], "0.33", "{table}");
}

#[test]
fn spoken_numbers_use_a_decimal_point() {
    let mut h = host();
    let said = call(&mut h, "a11y_speech", json!({ "texts": ["(1.5, 2)"], "language": "nb" }));
    let said = said[0].as_str().unwrap();
    assert!(said.contains("1.5") && !said.contains("1,5"), "{said}");
}

#[test]
fn an_unwieldy_exact_answer_also_gets_a_decimal_value() {
    let mut h = host();
    for (text, expected) in [
        ("1000*1.03^10", vec!["= 134391637934412192049/100000000000000000", "≈ 1343.916379"]),
        ("sin(30)", vec!["= sin(30)", "≈ -0.9880316241"]),
        // Overkommelige eksakte svar står alene.
        ("1/3", vec!["= 1/3"]),
        ("sqrt(2)", vec!["= sqrt(2)"]),
        ("2π", vec!["= 2*π"]),
        ("355/113", vec!["= 355/113"]),
        ("2+2", vec!["= 4"]),
    ] {
        assert_eq!(calculated(&mut h, text), expected, "{text}");
    }
    let factorial = calculated(&mut h, "25!");
    assert_eq!(factorial.len(), 2, "{factorial:?}");
    assert_eq!(factorial[1], "≈ 1.551121004·10^25");

    let a = object(&mut h, "a = 1000*1.03^10");
    assert_eq!(
        lines(&a["result"]),
        ["= 134391637934412192049/100000000000000000", "≈ 1343.916379"]
    );
    // Står det eksakte svaret alt i definisjonen, kommer desimalverdien under.
    let third = object(&mut h, "b = 1/3");
    assert_eq!(lines(&third["result"]), ["≈ 0.3333333333"]);
    let sine = object(&mut h, "c = sin(30)");
    assert_eq!(lines(&sine["result"]), ["≈ -0.9880316241"]);

    let row = cas(&mut h, 1, "1000*1.03^10");
    assert_eq!(
        lines(&row["row"]["result"]),
        ["= 134391637934412192049/100000000000000000", "≈ 1343.916379"]
    );
    // Løsninger og svar med ukjente står etter en pil, uten tillegg når de er overkommelige.
    let solved = cas(&mut h, 2, "Løs(x^2 = 2)");
    assert_eq!(lines(&solved["row"]["result"]).len(), 1, "{solved}");
    let derivative = cas(&mut h, 3, "Deriver(sin(x))");
    assert_eq!(lines(&derivative["row"]["result"]), ["= cos(x)"]);
}

#[test]
fn the_decimal_form_of_a_row_is_marked_by_rust() {
    let mut h = host();
    let third = object(&mut h, "a = 1/3");
    let id = third["id"].clone();
    let turned = call(&mut h, "update_object", json!({ "id": id, "patch": { "exact": false } }));
    assert_eq!(lines(&turned["object"]["result"]), ["≈ 0.3333333333"]);
    // En desimalverdi som er lik den eksakte, er ikke tilnærmet.
    let four = object(&mut h, "b = 2 + 2");
    let turned =
        call(&mut h, "update_object", json!({ "id": four["id"], "patch": { "exact": false } }));
    assert_eq!(lines(&turned["object"]["result"]), ["= 4"]);
    let reply = calculate(&mut h, "2+2");
    assert_eq!(lines(&reply["answer"]["decimalResult"]), ["= 4"]);
}

#[test]
fn one_angle_unit_applies_to_graph_cas_and_calculator() {
    let mut h = host();
    degrees(&mut h, "degrees");
    assert_eq!(calculated(&mut h, "sin(30)"), ["= 1/2"]);
    let p = object(&mut h, "p = sin(30)");
    assert_eq!(p["result"][0]["value"]["text"], "1/2", "{p}");
    assert_eq!(cas(&mut h, 1, "sin(30)")["row"]["output"]["text"], "1/2");
    // atan2 svarer i grader uten omregningsfaktorer i svaret.
    for text in [
        calculated(&mut h, "atan2(1, 1)").join(" "),
        cas(&mut h, 2, "atan2(1, 1)")["row"]["output"]["text"].as_str().unwrap().to_owned(),
    ] {
        assert!(!text.contains('π') && !text.contains("180"), "{text}");
    }
    degrees(&mut h, "standard");
    let sine = calculated(&mut h, "sin(30)");
    assert_eq!(sine[0], "= sin(30)");
}

/// Faktoren `180/π` strykes også når motoren har regnet videre på vinkelen.
#[test]
fn inverse_functions_leave_no_conversion_factors_in_degrees() {
    let mut h = host();
    degrees(&mut h, "degrees");
    for (row, (text, value)) in [
        ("2*atan2(1, 1)", "90"),
        ("atan2(1, 1)/2", "22.5"),
        ("atan2(1, 1) + 1", "46"),
        ("asin(0.3)*2", "34.91520625"),
        ("acos(1/3) + 1", "71.52877937"),
        ("{atan2(1, 2), 3}", "{26.56505118, 3}"),
        ("asin(sin(40))", "40"),
    ]
    .into_iter()
    .enumerate()
    {
        for shown in [calculated(&mut h, text), lines(&cas(&mut h, row + 1, text)["row"]["result"])]
        {
            assert!(!shown[0].contains('π') && !shown[0].contains("180/"), "{text}: {shown:?}");
            assert_eq!(shown.last().unwrap(), &format!("≈ {value}"), "{text}: {shown:?}");
        }
    }
    // I den deriverte hører 180/π med: d/dx atan(x) i grader. Verdien viser at den står rett.
    object(&mut h, "f(x) = Deriver(x*atan(x))");
    let slope = object(&mut h, "k = f(1)");
    assert_eq!(slope["decimalValue"]["text"], "73.64788976", "{slope}");
}

/// `ans` er svaret slik det ble vist, og betyr det samme når det regnes videre med.
#[test]
fn earlier_answers_keep_their_value_in_degrees() {
    let mut h = host();
    degrees(&mut h, "degrees");
    for (first, then, value) in [
        ("atan2(1, 1)", "ans*2", "90"),
        ("asin(1/3)", "sin(ans)", "0.3333333333"),
        ("30", "sin(ans)", "0.5"),
    ] {
        let reply = calculate(&mut h, first);
        let answer = reply["answer"]["reuse"].clone();
        let next = call(&mut h, "calculate", json!({ "text": then, "answers": [answer] }));
        assert_eq!(next["answer"]["decimal"]["text"], value, "{first} → {then}: {next}");
    }
}

/// Uten dokumentvalg regnes det i radianer i alle felt.
#[test]
fn solutions_follow_the_angle_unit_in_the_calculator() {
    let mut h = host();
    degrees(&mut h, "degrees");
    let solved = calculated(&mut h, "Løs(sin(x) = 1/2, x, 0°, 360°)");
    assert_eq!(solved[0], "→ x = 30° ∨ x = 150°");
    degrees(&mut h, "radians");
    let solved = calculated(&mut h, "Løs(sin(x) = 1/2, x, 0, 2π)");
    assert!(solved[0].contains("π/6"), "{solved:?}");
}

#[test]
fn extrema_say_whether_they_are_maxima_or_minima() {
    let mut h = host();
    object(&mut h, "f(x) = x^3 - 3x");
    let reply = input(&mut h, "Ekstremalpunkt(f)");
    assert_eq!(reply["status"], "ok", "{reply}");
    let kinds: Vec<Value> = call(&mut h, "objects", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "point")
        .map(|o| o["extremum"].clone())
        .collect();
    assert_eq!(kinds, [json!("max"), json!("min")]);
}

/// Lengste rekke med sifre i teksten.
fn longest_number(text: &str) -> usize {
    text.split(|c: char| !c.is_ascii_digit()).map(str::len).max().unwrap_or(0)
}

#[test]
fn a_regression_gives_an_object_with_the_coefficients_the_dialog_shows() {
    for model in [
        "linear",
        "polynomial2",
        "polynomial3",
        "polynomial4",
        "exponential",
        "power",
        "logarithmic",
        "logistic",
    ] {
        let mut h = host();
        let data = "1\t2.1\n2\t3.9\n3\t6.2\n4\t7.8\n5\t9.9\n6\t11.1";
        call(&mut h, "sheet_paste", json!({ "cell": "A1", "text": data }));
        let range = json!({ "range": "A1:B6", "model": model });
        let dialog = call(&mut h, "stats_regression", range.clone());
        if dialog["status"] != "ok" {
            continue;
        }
        let formula = dialog["result"]["formula"]["text"].as_str().unwrap().to_owned();
        let added = call(&mut h, "stats_to_graphics", range);
        assert_eq!(added["status"], "ok", "{model}: {added}");
        let id = added["result"][1].clone();
        let objects = call(&mut h, "objects", json!({}));
        let function = objects.as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
        let body = |text: &str| text.split_once(" = ").unwrap().1.to_owned();
        assert_eq!(body(function["text"].as_str().unwrap()), body(&formula), "{model}");
        for line in function["result"].as_array().unwrap() {
            let text = line["value"]["text"].as_str().unwrap();
            assert!(longest_number(text) <= 9, "{model}: {text}");
        }
        let protocol = call(&mut h, "protocol", json!({}));
        for step in protocol["steps"].as_array().unwrap() {
            let text = step["value"]["value"]["text"].as_str().unwrap_or("");
            assert!(step["id"] != id || longest_number(text) <= 9, "{model}: {text}");
        }
    }
}

#[test]
fn a_regression_on_years_is_not_ruined_by_rounding() {
    let mut h = host();
    let data = "2000\t10\n2005\t23\n2010\t41\n2015\t64\n2020\t92";
    call(&mut h, "sheet_paste", json!({ "cell": "A1", "text": data }));
    for model in ["linear", "polynomial2"] {
        let range = json!({ "range": "A1:B5", "model": model });
        let added = call(&mut h, "stats_to_graphics", range);
        assert_eq!(added["status"], "ok", "{model}: {added}");
        let objects = call(&mut h, "objects", json!({}));
        let name = objects.as_array().unwrap().last().unwrap()["name"].as_str().unwrap().to_owned();
        let at = object(&mut h, &format!("w_{} = {name}(2010)", model.len()));
        let value: f64 = at["result"].as_array().unwrap().last().unwrap()["value"]["text"]
            .as_str()
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| {
                let reply = calculate(&mut h, &format!("{name}(2010)"));
                reply["answer"]["decimal"]["text"].as_str().unwrap().parse().unwrap()
            });
        assert!((value - 43.0).abs() < 4.0, "{model}: {value}");
    }
}

/// Verktøyveiledningen spør om tallet; svaret leses etter samme regel som annen inntasting.
#[test]
fn a_decimal_comma_is_explained_when_a_tool_asks_for_a_number() {
    let mut h = host();
    let click = json!({ "click": { "app": "geometry", "tool": "circleRadius", "view": "graphics",
        "x": 0.0, "y": 0.0, "unitsPerPx": 0.02, "object": null } });
    assert_eq!(call(&mut h, "tool_click", click)["status"], "needsValue");
    let answer = call(&mut h, "tool_value", json!({ "text": "2,5" }));
    comma(&answer, "2.5");
    assert_eq!(call(&mut h, "tool_value", json!({ "text": "2.5" }))["status"], "created");
}

/// Raden til et grafpunkt viser kommandoen med argumentene. Bare søkeintervallet utelates, og bare
/// når punktet har et: søk på hele tallinja lagres uten.
#[test]
fn graph_points_keep_their_arguments_in_the_row() {
    let mut h = host();
    object(&mut h, "f(x) = x^2 - 4");
    object(&mut h, "g(x) = x - 2");
    for (text, shown) in [
        ("A = Nullpunkt(f, 1)", r"\left(f, 1\right)"),
        ("B = Nullpunkt(f, 2, 0, 20)", r"\left(f, 2\right)"),
        ("C = Ekstremalpunkt(f, 1)", r"\left(f, 1\right)"),
        ("D = Ekstremalpunkt(f, 1, -20, 20)", r"\left(f, 1\right)"),
        ("E = Skjæring(f, g, 1)", r"\left(f, g, 1\right)"),
        ("F = GrafSkjæring(f, g, 2, -20, 20)", r"\left(f, g, 2\right)"),
        ("G = Skjæring(x^2, x + 2)", r"\left(x^{2}, x + 2, 1\right)"),
        ("H = Nullpunkt(x^2 - 9, 2, -20, 20)", r"\left(x^{2} - 9, 2\right)"),
    ] {
        let latex = object(&mut h, text)["latex"].as_str().unwrap().to_owned();
        assert!(latex.ends_with(shown), "{text}: {latex}");
    }
}
