//! Dokumenter fra før kommandonavnene ble reservert: objekter med et slikt navn får nytt navn, og
//! alt i dokumentet som viser til dem, skrives om før det leses. Se [`skolecas_geo::NameRepairs`].

use std::borrow::Cow;

use serde_json::Value;
use skolecas_doc::{Document, SurfaceContent};
use skolecas_geo::{NameRepairs, ObjectKind};

fn plan(surface: &SurfaceContent) -> NameRepairs {
    NameRepairs::plan(surface.objects.iter().map(|o| {
        let kind = serde_json::from_value(Value::String(o.kind.clone()));
        (o.name.as_str(), kind.unwrap_or(ObjectKind::Number), o.definition.as_str())
    }))
}

fn texts(list: Option<&mut Value>, repairs: &NameRepairs) {
    for item in list.and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(text) = item.as_str() {
            *item = Value::String(repairs.text(text));
        }
    }
}

/// Navnene på en flate skrives om etter reglene til flaten selv.
fn repair_surface(surface: &mut SurfaceContent, repairs: &NameRepairs) {
    for object in &mut surface.objects {
        object.name = repairs.name(&object.name);
        object.definition = repairs.text(&object.definition);
        if let Some(condition) = &mut object.style.condition {
            *condition = repairs.text(condition);
        }
        if let Some(tool) = &mut object.tool_definition {
            texts(tool.get_mut("args"), repairs);
            texts(tool.get_mut("color_rule"), repairs);
        }
    }
    for row in &mut surface.cas_rows {
        row.input = repairs.text(&row.input);
        if let Some(name) = &mut row.graphics {
            *name = repairs.name(name);
        }
    }
}

/// Dokumentet slik det skal leses. Regnearket og sporene hører til planet.
pub(crate) fn repaired(document: &Document) -> Cow<'_, Document> {
    let (repairs, space_repairs) = (plan(&document.plane), plan(&document.space));
    if repairs.is_empty() && space_repairs.is_empty() {
        return Cow::Borrowed(document);
    }
    let mut out = document.clone();
    repair_surface(&mut out.plane, &repairs);
    repair_surface(&mut out.space, &space_repairs);
    for input in out.spreadsheet.values_mut() {
        // Bare formler viser til objekter.
        if input.starts_with('=') {
            *input = repairs.formula(input);
        }
    }
    // Beholdte spor står etter objektnavn.
    let traces = out.dynamics.as_mut().and_then(|d| d.get_mut("traces"));
    for trace in traces.and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(name) = trace.get_mut(0)
            && let Some(old) = name.as_str()
        {
            *name = Value::String(repairs.name(old));
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use crate::{CasMode, CasResult, InputResult, Session};

    /// Et dokument med de nye navnene `qa` og `qb` skrevet om til kommandonavn, slik en eldre
    /// versjon kunne lagre det.
    #[test]
    fn an_old_document_with_command_named_objects_opens() {
        let mut s = Session::new();
        for input in ["l = {1, 5, 9}", "qa := 3", "m = Snitt(l)", "P = (qa, 1)"] {
            let made = s.with_rows(|s| s.eval_input(input));
            assert!(matches!(made, InputResult::Ok { .. }), "{input}");
        }
        let result = s.cas_eval(100, "qa + Snitt(l)", CasMode::Exact);
        assert!(matches!(result, CasResult::Ok { .. }), "{result:?}");
        s.sheet_set("A1", "=2*qa").unwrap();
        let mut document = s.to_document().unwrap();
        let p = document.plane.objects.iter_mut().find(|o| o.name == "P").unwrap();
        p.style.condition = Some("qa > 0".to_owned());
        let old = |text: &str| text.replace("qa", "Snitt");
        for object in &mut document.plane.objects {
            object.name = old(&object.name);
            object.definition = old(&object.definition);
            object.style.condition = object.style.condition.as_deref().map(old);
            if let Some(args) = object.tool_definition.as_mut().and_then(|t| t.get_mut("args")) {
                *args = serde_json::from_str(&old(&args.to_string())).unwrap();
            }
        }
        for row in &mut document.plane.cas_rows {
            row.input = old(&row.input);
        }
        for input in document.spreadsheet.values_mut() {
            *input = old(input);
        }

        let mut s = Session::new();
        s.load_document(&document).expect("gamle filer kan åpnes");
        let objects = s.objects();
        let named = |name: &str| {
            objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap_or_else(|| {
                panic!("{name} mangler: {:?}", objects.iter().map(|o| &o.name).collect::<Vec<_>>())
            })
        };
        assert_eq!(named("m").decimal_value.as_ref().map(|v| v.text.as_str()), Some("5"));
        assert!(named("P").visible);
        assert_eq!(named("Snitt_1").error, None);
        let rows = s.cas_rows();
        let last = rows.iter().find(|r| r.input == "Snitt_1 + Snitt(l)").expect("raden finnes");
        assert_eq!(last.output.as_ref().map(|v| v.text.as_str()), Some("8"), "{last:?}");
        let cell = serde_json::to_value(s.sheet_cell("A1").unwrap()).unwrap();
        assert_eq!(cell["input"], "=2*Snitt_1", "{cell}");
        assert_eq!(cell["text"], "6", "{cell}");
    }

    /// Et objekt med navnet `R2` får nytt navn, men celleformlene leser cellen R2 og skal stå.
    #[test]
    fn an_old_document_with_an_object_named_r2_keeps_the_cells() {
        let mut s = Session::new();
        for input in ["qa := 3", "n = 2 qa"] {
            assert!(matches!(s.eval_input(input), InputResult::Ok { .. }), "{input}");
        }
        for (cell, input) in [("R1", "1"), ("R2", "5"), ("A1", "=R2*2"), ("A2", "=sum(R1:R2)")] {
            s.sheet_set(cell, input).unwrap();
        }
        let mut document = s.to_document().unwrap();
        for object in &mut document.plane.objects {
            object.name = object.name.replace("qa", "R2");
            object.definition = object.definition.replace("qa", "R2");
        }

        let mut s = Session::new();
        s.load_document(&document).expect("gamle filer kan åpnes");
        let objects = s.objects();
        let value = |name: &str| {
            let found = objects.iter().find(|o| o.name.as_deref() == Some(name));
            found.unwrap_or_else(|| panic!("{name} mangler")).decimal_value.clone()
        };
        assert!(objects.iter().all(|o| o.name.as_deref() != Some("R2")));
        assert!(objects.iter().any(|o| o.name.as_deref() == Some("R2_1")));
        assert_eq!(value("n").map(|v| v.text), Some("6".to_owned()));
        for (cell, input, text) in [("A1", "=R2*2", "10"), ("A2", "=sum(R1:R2)", "6")] {
            let found = serde_json::to_value(s.sheet_cell(cell).unwrap()).unwrap();
            assert_eq!(
                (found["input"].as_str(), found["text"].as_str()),
                (Some(input), Some(text))
            );
        }
    }
}
