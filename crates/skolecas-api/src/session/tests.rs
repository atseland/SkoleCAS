use super::*;
use crate::CalcResult;
use crate::{CasStatus, DrawItem, ObjectKind, ObjectPatch};

fn ok(session: &mut Session, input: &str) -> ObjectDto {
    match session.eval_input(input) {
        InputResult::Ok { object } => *object,
        error => panic!("{input}: {error:?}"),
    }
}

/// Som `ok`, men navn som ikke er definert, blir glidere.
fn ok_sliders(session: &mut Session, input: &str) -> ObjectDto {
    match session.eval_input_with(input, Sliders::Create) {
        InputResult::Ok { object } => *object,
        error => panic!("{input}: {error:?}"),
    }
}

/// Navnene en avvist inntasting sier ikke er definert.
fn undefined_names(result: &InputResult) -> Vec<String> {
    let InputResult::Error { error, .. } = result else { panic!("ikke avvist: {result:?}") };
    assert!(error.code.starts_with("geo.undefinedName"), "{error:?}");
    let Some(skolecas_expr::Param::List(names)) = error.params.get("names") else {
        panic!("{error:?}")
    };
    names
        .iter()
        .map(|n| match n {
            skolecas_expr::Param::Text(text) => text.clone(),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn named(session: &Session, name: &str) -> ObjectDto {
    session
        .objects()
        .into_iter()
        .find(|o| o.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("mangler {name}"))
}

fn value(session: &Session, name: &str) -> String {
    named(session, name).decimal_value.expect("har verdi").text
}

fn texts(session: &Session) -> Vec<String> {
    session.objects().into_iter().map(|o| o.text).collect()
}

fn viewport() -> Viewport {
    Viewport { xmin: -5.0, xmax: 5.0, ymin: -5.0, ymax: 5.0, width_px: 500.0, height_px: 500.0 }
}

fn drawn(session: &Session, id: u64) -> Vec<DrawItem> {
    session
        .draw_list("graphics", &viewport())
        .items
        .into_iter()
        .filter(|i| {
            matches!(i, DrawItem::Polyline { object, .. } | DrawItem::Point { object, .. }
                if *object == Some(id))
        })
        .collect()
}

fn height_at_end(session: &Session, id: u64) -> f64 {
    match drawn(session, id).last() {
        Some(DrawItem::Polyline { points, .. }) => points.last().unwrap()[1],
        other => panic!("{other:?}"),
    }
}

#[test]
fn eval_gives_canonical_text_and_latex() {
    let mut s = Session::new();
    let o = ok(&mut s, "f(x)=2x^2");
    assert_eq!(o.name.as_deref(), Some("f"));
    assert_eq!(o.text, "f(x) = 2*x^2");
    assert_eq!(o.latex, r"f(x) = 2 x^{2}");
    assert_eq!(s.objects(), vec![o]);
}

#[test]
fn redefinition_replaces_and_defines_names() {
    let mut s = Session::new();
    let first = ok(&mut s, "areal := 5");
    assert_eq!(ok(&mut s, "2areal").text, "a = 2*areal");
    let second = ok(&mut s, "areal = 7");
    assert_eq!(second.id, first.id);
    assert_eq!(s.objects().len(), 2);
    ok(&mut s, "a(x) = x");
    assert_eq!(ok(&mut s, "a(2)").text, "b = a(2)");
}

#[test]
fn error_positions_are_utf16() {
    let mut s = Session::new();
    let result = s.eval_input("π·# ");
    assert!(matches!(result, InputResult::Error { start: 2, end: 3, .. }), "{result:?}");
    assert!(s.objects().is_empty());
    assert!(!s.document_state().dirty);
}

#[test]
fn json_shape_matches_the_frontend() {
    let mut s = Session::new();
    let json = serde_json::to_value(s.eval_input("a = 1")).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["object"]["text"], "a = 1");
    assert_eq!(json["object"]["kind"], "number");
    assert_eq!(json["object"]["slider"]["max"], 5.0);
    assert!(json["object"]["lineWidth"].is_number());
    let vp: Viewport = serde_json::from_str(
        r#"{"xmin":-1,"xmax":1,"ymin":-1,"ymax":1,"widthPx":100,"heightPx":100}"#,
    )
    .unwrap();
    let list = serde_json::to_value(s.draw_list("graphics", &vp)).unwrap();
    assert_eq!(list["items"][0]["type"], "polyline");
    assert!(list["items"][0]["style"]["fillOpacity"].is_number());
    assert!(s.draw_list("cas", &vp).items.is_empty());
    let patch: ObjectPatch = serde_json::from_str(r#"{"sliderMax":9}"#).unwrap();
    assert_eq!(patch.slider_max, Some(9.0));
}

#[test]
fn undefined_parameters_become_sliders_only_when_asked() {
    let mut s = Session::new();
    let refused = s.eval_input("f(x)=a x^2+b");
    assert_eq!(undefined_names(&refused), ["a", "b"]);
    assert!(s.objects().is_empty());
    assert!(!s.undo());
    // Den samme inntastingen med valget lager funksjonen og gliderne.
    let f = ok_sliders(&mut s, "f(x)=a x^2+b");
    assert!(f.error.is_none());
    assert_eq!(texts(&s), ["f(x) = a*x^2 + b", "a = 1", "b = 1"]);
    let a = named(&s, "a").slider.unwrap();
    assert_eq!((a.value, a.min, a.max, a.step), (1.0, -5.0, 5.0, 0.1));
    // Ett angresteg fjerner funksjonen og gliderne den laget.
    assert!(s.undo());
    assert!(s.objects().is_empty());
    assert!(s.redo());
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn a_redefinition_needing_sliders_leaves_the_row_until_asked() {
    let mut s = Session::new();
    ok(&mut s, "f(x) = x^2");
    let refused = s.eval_input("f(x) = a x^2");
    assert_eq!(undefined_names(&refused), ["a"]);
    assert_eq!(texts(&s), ["f(x) = x^2"]);
    let redefined = ok_sliders(&mut s, "f(x) = a x^2");
    assert_eq!(redefined.text, "f(x) = a*x^2");
    assert_eq!(texts(&s), ["f(x) = a*x^2", "a = 1"]);
    // Ett angresteg tar tilbake både definisjonen og glideren.
    assert!(s.undo());
    assert_eq!(texts(&s), ["f(x) = x^2"]);
}

#[test]
fn solve_unknowns_and_coordinates_are_not_offered_as_sliders() {
    let mut s = Session::new();
    ok(&mut s, "y = 2x + 1");
    ok(&mut s, "Løs(p x^2 + q = 0; x)");
    assert!(s.objects().iter().all(|o| o.name.as_deref() != Some("p")));
    // `a = 3` er en glider brukeren ber om selv.
    assert!(ok(&mut s, "a = 3").slider.is_some());
    // Ukjente funksjonsnavn gir den vanlige feilen, ikke et tilbud.
    let refused = s.eval_input("g(x) = h(x) + c");
    assert!(
        matches!(refused, InputResult::Error { ref error, .. } if error.code == "unknownFunction")
    );
}

#[test]
fn coordinates_and_defined_names_get_no_sliders() {
    let mut s = Session::new();
    ok(&mut s, "k = 2");
    ok(&mut s, "y = k x + 1");
    assert_eq!(s.objects().len(), 2);
    ok(&mut s, "g(t) = t^2");
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn defined_names_are_read_as_whole_words() {
    let mut s = Session::new();
    ok(&mut s, "xy := 3");
    assert_eq!(ok(&mut s, "2xy").text, "a = 2*xy");
    let mut fresh = Session::new();
    // Udefinert leses `xy` som `x*y`, og `y` er en koordinat uten verdi her.
    let split = fresh.eval_input("b = 2xy");
    assert!(
        matches!(split, InputResult::Error { ref error, .. } if error.text_param("name") == Some("y"))
    );
}

#[test]
fn dependents_follow_sliders() {
    let mut s = Session::new();
    let f = ok_sliders(&mut s, "f(x) = a x");
    ok(&mut s, "c = f(2) + 1");
    ok(&mut s, "P = (a, f(a))");
    assert_eq!(value(&s, "c"), "3");
    assert_eq!(height_at_end(&s, f.id), 5.0);
    let a = named(&s, "a");
    assert!(s.set_slider(a.id, 0.5, None));
    assert_eq!(value(&s, "c"), "2");
    assert_eq!(value(&s, "P"), "(0.5, 0.25)");
    assert_eq!(height_at_end(&s, f.id), 2.5);
    // Verdien holder seg på steget og i intervallet.
    s.set_slider(a.id, 0.30000000000000004, None);
    assert_eq!(named(&s, "a").text, "a = 0.3");
    s.set_slider(a.id, 100.0, None);
    assert_eq!(named(&s, "a").text, "a = 5");
}

#[test]
fn the_pointer_is_read_to_the_resolution_of_the_view() {
    let frame = |width: f64, units: f64| {
        let vp = Viewport {
            xmin: -units / 2.0,
            xmax: units / 2.0,
            ymin: -1.0,
            ymax: 1.0,
            width_px: width,
            height_px: 100.0,
        };
        crate::GraphicsFrame::new(crate::DrawList::default(), &vp).pointer_decimals
    };
    // Piksler per enhet: 60, 100, 101, 1000, 0.5 og 1e15.
    for (width, units, expected) in
        [(600.0, 10.0, 2), (700.0, 7.0, 2), (707.0, 7.0, 3), (3000.0, 3.0, 3), (50.0, 100.0, 0)]
    {
        assert_eq!(frame(width, units), expected, "{width} piksler for {units}");
    }
    assert_eq!(frame(1000.0, 1e-12), 12);
}

#[test]
fn a_dragged_knob_follows_the_track() {
    let mut s = Session::new();
    let a = ok(&mut s, "a = 1");
    let track = crate::contract::SLIDER_PX;
    for (offset, expected) in
        [(0.0, "a = -5"), (track / 2.0, "a = 0"), (track * 0.73, "a = 2.3"), (-40.0, "a = -5")]
    {
        assert!(s.drag_slider(a.id, offset, 3), "{offset}");
        assert_eq!(named(&s, "a").text, expected, "{offset}");
    }
    assert!(s.drag_slider(a.id, 10.0 * track, 3));
    assert_eq!(named(&s, "a").text, "a = 5");
    assert!(!s.drag_slider(a.id, f64::NAN, 3));
    let p = ok(&mut s, "P = (1, 2)");
    assert!(!s.drag_slider(p.id, 0.0, 4));
    // Hele drabevegelsen er ett angresteg.
    assert!(s.undo());
    assert!(s.undo());
    assert_eq!(named(&s, "a").text, "a = 1");
}

#[test]
fn an_animated_slider_sweeps_and_turns_at_the_ends() {
    use crate::SweepPhase;
    let mut s = Session::new();
    let a = ok(&mut s, "a = 2");
    // Hele veien tar fem sekunder: to enheter i sekundet fra -5 til 5.
    let phase = s.sweep_slider(a.id, None, &[0.0], 9).expect("glider");
    assert_eq!(phase, SweepPhase { value: 2.0, falling: false });
    let phase = s.sweep_slider(a.id, Some(phase), &[1.0], 9).expect("glider");
    assert_eq!((phase.value, phase.falling, named(&s, "a").text.as_str()), (4.0, false, "a = 4"));
    // Enden nås underveis: glideren stopper der og snur, og neste bilde går nedover.
    let phase = s.sweep_slider(a.id, Some(phase), &[1.0], 9).expect("glider");
    assert_eq!(phase, SweepPhase { value: 5.0, falling: true });
    // Flere bilder i ett kall gir det samme som ett kall for hvert.
    let phase = s.sweep_slider(a.id, Some(phase), &[1.0; 6], 9).expect("glider");
    assert_eq!(phase, SweepPhase { value: -3.0, falling: false });
    // Steget runder verdien som vises, men ikke fasen, så korte bilder kommer videre.
    let phase = s.sweep_slider(a.id, Some(phase), &[0.02], 9).expect("glider");
    assert!((phase.value + 2.96).abs() < 1e-12, "{phase:?}");
    assert_eq!(named(&s, "a").text, "a = -3");
    let phase = s.sweep_slider(a.id, Some(phase), &[0.02], 9).expect("glider");
    assert!((phase.value + 2.92).abs() < 1e-12, "{phase:?}");
    assert_eq!(named(&s, "a").text, "a = -2.9");
    assert!(s.undo());
    assert_eq!(named(&s, "a").text, "a = 2");
    let p = ok(&mut s, "P = (1, 2)");
    assert_eq!(s.sweep_slider(p.id, None, &[1.0], 10), None);
}

#[test]
fn a_gesture_is_one_undo_step() {
    let mut s = Session::new();
    let a = ok(&mut s, "a = 1");
    for i in 0..50 {
        s.set_slider(a.id, f64::from(i) / 20.0, Some(7));
    }
    s.set_slider(a.id, -2.0, Some(8));
    assert!(s.undo());
    assert_eq!(named(&s, "a").text, "a = 2.5");
    assert!(s.undo());
    assert_eq!(named(&s, "a").text, "a = 1");
}

#[test]
fn undo_tracks_unsaved_changes() {
    let mut s = Session::new();
    assert!(!s.document_state().dirty && !s.document_state().can_undo);
    ok(&mut s, "a = 1");
    assert!(s.document_state().dirty);
    s.undo();
    assert!(!s.document_state().dirty && s.document_state().can_redo);
    ok(&mut s, "b = 1");
    assert!(!s.document_state().can_redo);
    // En feilet lagring lar dokumentet stå ulagret.
    let mut host = crate::Host::new(None);
    host.session = s;
    assert!(host.save_to("/finnes/ikke/x.skcas".into()).is_err());
    assert!(host.document_state().dirty && host.path().is_none());
}

#[test]
fn circular_definitions_are_rejected() {
    let mut s = Session::new();
    assert!(matches!(s.eval_input("f(x) = f(x)"), InputResult::Error { .. }));
    assert!(matches!(s.eval_input("a = a + 1"), InputResult::Error { .. }));
    ok_sliders(&mut s, "a = b");
    let result = s.eval_input("b = a");
    assert!(matches!(result, InputResult::Error { ref error, .. } if error.code == "circular"));
    assert_eq!(value(&s, "a"), "1");
}

/// `a_0(x) = x` og `a_i(x) = a_{i-1}(x) + a_{i-1}(x)` til og med `a_top`. `a_i` trenger
/// 2^(i+1) − 1 kall per verdi, så fra `a_14` går den over kalltaket. Gir objektene i rekkefølge.
/// `a_i(x) = a_{i-1}(x) + a_{i-1}(x)`: samme kall to ganger, som motoren regner ut én gang.
fn doubling_chain(s: &mut Session, top: u32) -> Vec<ObjectDto> {
    let mut chain = vec![ok(s, "a_0(x) = x")];
    for i in 1..=top {
        chain.push(ok(s, &format!("a_{i}(x) = a_{}(x) + a_{}(x)", i - 1, i - 1)));
    }
    chain
}

/// `a_i(x) = a_{i-1}(x) + a_{i-1}(x + 2^-i)`: hvert kall har egne argumenter, så kjeden trenger
/// 2^(i+1) - 1 kall, og fra `a_14` når den kalltaket.
fn exploding_chain(s: &mut Session, top: i32) -> Vec<ObjectDto> {
    let mut chain = vec![ok(s, "a_0(x) = x")];
    for i in 1..=top {
        let step = 0.5f64.powi(i);
        chain.push(ok(s, &format!("a_{i}(x) = a_{p}(x) + a_{p}(x + {step})", p = i - 1)));
    }
    chain
}

/// Taket over kall skal ikke bare finnes, men gjøre at kjeden svarer raskt. Grensen er romslig
/// (målt til under 0,1 s i debug, mot 7–8 s før utregningen stoppet ved taket), så den holder
/// også når maskinen er travel.
const QUICK: std::time::Duration = std::time::Duration::from_secs(2);

#[test]
fn deep_chains_do_not_hang() {
    let start = std::time::Instant::now();
    let mut s = Session::new();
    exploding_chain(&mut s, 16);
    assert_eq!(ok(&mut s, "a_16(1)").decimal_value.unwrap().text, "?");
    assert!(start.elapsed() < QUICK, "{:?}", start.elapsed());
}

/// Like kall regnes ut én gang, så doblingskjeden gir riktig tall, også langt over der den
/// ellers ville nådd kalltaket (`a_14`).
#[test]
fn a_doubling_chain_gets_its_value_quickly() {
    let start = std::time::Instant::now();
    let mut s = Session::new();
    let chain = doubling_chain(&mut s, 40);
    assert_eq!(ok(&mut s, "a_16(1)").decimal_value.unwrap().text, "65536");
    assert!(chain.iter().all(|f| !f.no_values && !f.too_heavy));
    assert!(start.elapsed() < QUICK, "{:?}", start.elapsed());
    let hidden = ObjectPatch { visible: Some(false), ..Default::default() };
    let below: Vec<u64> = chain[..40].iter().map(|f| f.id).collect();
    s.update_objects(&below, &hidden);
    assert!(!drawn(&s, chain[40].id).is_empty());
}

#[test]
fn a_function_over_the_call_limit_is_not_called_without_values() {
    let mut s = Session::new();
    let chain = exploding_chain(&mut s, 16);
    // Under taket finnes verdiene; over taket vet vi ikke, og da er svaret «for tung» (`too_heavy`), ikke «ingen verdier».
    assert!(chain.iter().all(|f| !f.no_values));
}

#[test]
fn drawing_a_function_over_the_call_limit_is_quick() {
    let mut s = Session::new();
    let chain = exploding_chain(&mut s, 16);
    let hidden = ObjectPatch { visible: Some(false), ..Default::default() };
    let below: Vec<u64> = chain[..16].iter().map(|f| f.id).collect();
    s.update_objects(&below, &hidden);
    let start = std::time::Instant::now();
    // Grafen kan ikke regnes ut, så den tegnes ikke.
    assert!(drawn(&s, chain[16].id).is_empty());
    assert!(start.elapsed() < QUICK, "{:?}", start.elapsed());
}

#[test]
fn references_must_exist_and_deletion_cascades() {
    let mut s = Session::new();
    let result = s.eval_input("g(x) = h(x) + 1");
    assert!(
        matches!(result, InputResult::Error { ref error, .. } if error.code == "unknownFunction")
    );
    assert!(s.objects().is_empty());
    ok_sliders(&mut s, "h(x) = k x");
    ok(&mut s, "g(x) = h(x) + 1");
    let k = named(&s, "k");
    assert!(s.delete_object(k.id));
    assert!(s.objects().is_empty());
    assert!(s.undo());
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn unnamed_input_gets_names() {
    let mut s = Session::new();
    assert_eq!(ok(&mut s, "x^2").text, "f(x) = x^2");
    assert_eq!(ok(&mut s, "x + 1").text, "g(x) = x + 1");
    assert_eq!(ok(&mut s, "(1, 2)").text, "A = (1, 2)");
    let sum = ok(&mut s, "2 + 3");
    assert_eq!((sum.name.as_deref(), sum.decimal_value.unwrap().text.as_str()), (Some("a"), "5"));
}

#[test]
fn editing_keeps_identity() {
    let mut s = Session::new();
    let f = ok(&mut s, "x^2");
    ok(&mut s, "g(x) = x");
    let patch =
        |text: &str| ObjectPatch { definition: Some(text.to_owned()), ..Default::default() };
    // Uten valget avvises navnet `m`, og objektet står som det var.
    let refused = s.update_objects(&[f.id], &patch("m x^3"));
    assert_eq!(undefined_names(&refused), ["m"]);
    assert_eq!(named(&s, "f").text, "f(x) = x^2");
    let wanted = ObjectPatch { create_sliders: true, ..patch("m x^3") };
    match s.update_objects(&[f.id], &wanted) {
        InputResult::Ok { object } => assert_eq!(object.text, "f(x) = m*x^3"),
        other => panic!("{other:?}"),
    }
    assert_eq!(named(&s, "m").slider.unwrap().value, 1.0);
    let taken = s.update_objects(&[f.id], &patch("g(x) = 1"));
    assert!(matches!(taken, InputResult::Error { ref error, .. } if error.code == "nameTaken"));
    assert_eq!(named(&s, "f").text, "f(x) = m*x^3");
}

#[test]
fn visibility_range_and_duplicate() {
    let mut s = Session::new();
    let f = ok(&mut s, "f(x) = x");
    s.update_objects(&[f.id], &ObjectPatch { visible: Some(false), ..Default::default() });
    assert!(drawn(&s, f.id).is_empty());
    let a = ok(&mut s, "a = 4");
    s.update_objects(&[a.id], &ObjectPatch { slider_max: Some(2.0), ..Default::default() });
    assert_eq!(named(&s, "a").slider.unwrap().value, 2.0);
    let bad = ObjectPatch { slider_step: Some(0.0), ..Default::default() };
    assert!(matches!(s.update_objects(&[a.id], &bad), InputResult::Error { .. }));
    match s.duplicate_object(f.id) {
        InputResult::Ok { object } => assert_eq!(object.text, "g(x) = x"),
        other => panic!("{other:?}"),
    }
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn free_points_can_be_dragged() {
    let mut s = Session::new();
    let a = ok(&mut s, "A = (1, 2)");
    ok(&mut s, "B = (2*1, 0)");
    assert!(s.move_point(a.id, -1.2345, 3.0, 0.02, Some(1)));
    assert!(s.move_point(a.id, -1.5, 3.456, 0.02, Some(1)));
    assert_eq!(named(&s, "A").text, "A = (-1.5, 3.46)");
    let b = named(&s, "B");
    assert!(!s.move_point(b.id, 0.0, 0.0, 0.02, None));
    assert!(matches!(drawn(&s, b.id)[0], DrawItem::Point { draggable: false, .. }));
    s.undo();
    assert_eq!(named(&s, "A").text, "A = (1, 2)");
}

#[test]
fn lists_vertical_lines_and_text() {
    let mut s = Session::new();
    let l = ok(&mut s, "L = {(1, 1), (2, 4)}");
    assert_eq!(drawn(&s, l.id).len(), 2);
    let v = ok(&mut s, "x = 2");
    assert_eq!(v.kind, ObjectKind::Equation);
    assert!(drawn(&s, v.id).iter().any(|i| matches!(i, DrawItem::Polyline { .. })));
    assert_eq!(ok(&mut s, "\"hei\"").kind, ObjectKind::Text);
    let numbers = ok(&mut s, "M = {1, 1/4}");
    assert_eq!(numbers.decimal_value.unwrap().text, "{1, 0.25}");
}

#[test]
fn suggestions_create_points_that_follow_sliders() {
    let mut s = Session::new();
    let f = ok_sliders(&mut s, "f(x) = x^2 - c_1");
    let a = ok(&mut s, "c_1 = 4");
    let keys: Vec<_> = s.suggestions(f.id).into_iter().map(|s| s.key).collect();
    assert_eq!(keys, ["roots", "extrema", "yIntercept"]);
    assert!(s.suggestions(a.id).is_empty());
    assert_eq!(s.apply_suggestion(f.id, "roots").unwrap().created, 2);
    assert_eq!(value(&s, "A"), "(-2, 0)");
    assert_eq!(value(&s, "B"), "(2, 0)");
    s.set_slider(a.id, 1.0, None);
    assert_eq!(value(&s, "B"), "(1, 0)");
    ok(&mut s, "y = x");
    assert!(s.suggestions(f.id).iter().any(|k| k.key == "intersections"));
    assert_eq!(s.apply_suggestion(f.id, "intersections").unwrap().created, 2);
    assert!(s.undo());
    assert_eq!(s.objects().len(), 5);
    assert!(s.apply_suggestion(f.id, "noe").is_err());
}

#[test]
fn a_suggestion_finds_what_the_command_finds_and_tells_when_the_search_is_limited() {
    let mut s = Session::new();
    let f = ok(&mut s, "f(x) = (x - 20)(x - 30)");
    let result = s.apply_suggestion(f.id, "roots").unwrap();
    assert_eq!((result.created, result.found, result.searched), (2, 2, None));
    assert_eq!(value(&s, "B"), "(30, 0)");
    // Igjen: punktene finnes fra før.
    let again = s.apply_suggestion(f.id, "roots").unwrap();
    assert_eq!((again.created, again.found), (0, 2));
    // En generell løsning gir eksakte punkter; utsnittet velger bare hvilke som vises.
    let g = ok(&mut s, "g(x) = sin(x)");
    let general = s.apply_suggestion(g.id, "roots").unwrap();
    assert_eq!((general.created, general.searched), (7, None));
    assert!(s.objects().into_iter().all(|o| o.searched.is_none() && !o.approximate));
    let g = ok(&mut s, "k(x) = sin(x) + x/1000");
    let limited = s.apply_suggestion(g.id, "roots").unwrap();
    // Uten domene og uten eksakt svar er det det synlige utsnittet som avgrenser søket.
    assert_eq!((limited.created, limited.searched), (7, Some((-10.0, 10.0))));
    let points: Vec<_> = s.objects().into_iter().filter(|o| o.searched.is_some()).collect();
    assert_eq!(points.len(), 7);
    let h = ok(&mut s, "h(x) = floor(x) + 0.5");
    let none = s.apply_suggestion(h.id, "roots").unwrap();
    assert_eq!((none.found, none.searched), (0, Some((-10.0, 10.0))));
}

#[test]
fn a_search_that_cannot_see_everything_says_so() {
    let mut s = Session::new();
    ok(&mut s, "f(x) := sin(1/x), -1 <= x <= 1");
    assert!(ok(&mut s, "A = Nullpunkt(f, 1)").incomplete);
    let g = ok(&mut s, "g(x) = x^2 - 1");
    assert!(!ok(&mut s, "B = Nullpunkt(g, 1)").incomplete);
    assert!(!s.apply_suggestion(g.id, "roots").unwrap().incomplete);
}

#[test]
fn functions_of_points_follow_dragging() {
    let mut s = Session::new();
    let a = ok(&mut s, "A = (2, 0)");
    let f = ok(&mut s, "f(x) = x(A)*x");
    assert_eq!(f.text, "f(x) = x(A)*x");
    assert_eq!(height_at_end(&s, f.id), 10.0);
    assert!(s.move_point(a.id, -1.0, 0.0, 0.01, Some(1)));
    assert_eq!(height_at_end(&s, f.id), -5.0);
    assert_eq!(ok(&mut s, "f(4)").decimal_value.unwrap().text, "-4");
}

#[test]
fn objects_are_dragged_as_a_whole() {
    let mut s = Session::new();
    ok(&mut s, "A = (0, 0)");
    ok(&mut s, "B = (4, 0)");
    let segment = ok(&mut s, "s_1 = Linjestykke(A, B)");
    let hit = s.pick(2.0, 0.01, 0.01).unwrap();
    assert_eq!((hit.id, hit.point, hit.draggable), (segment.id, false, true));
    // Forskyvningen regnes fra starten av bevegelsen.
    for (dx, dy) in [(1.0, 1.0), (2.0, 3.0)] {
        assert!(s.drag_object(segment.id, dx, dy, 5));
    }
    assert_eq!(named(&s, "B").text, "B = (6, 3)");
    assert!(s.undo());
    assert_eq!(named(&s, "B").text, "B = (4, 0)");
    assert!(s.pick(100.0, 100.0, 0.01).is_none());
}

fn click(s: &mut Session, tool: &str, x: f64, y: f64) -> ToolResult {
    s.tool_click(&ToolClick {
        app: "geometry".to_owned(),
        tool: tool.to_owned(),
        view: "graphics".to_owned(),
        x,
        y,
        units_per_px: 0.01,
        object: None,
        x_range: Some([-10.0, 10.0]),
    })
}

#[test]
fn tool_reports_selected_names_and_next_step() {
    let mut s = Session::new();
    // Første klikk i tomrommet: valget er et nytt punkt uten navn, neste er et punkt.
    let first = click(&mut s, "line", 0.0, 0.0);
    assert_eq!(first.status, ToolStatus::Pending);
    assert!(first.selected_names.is_empty());
    assert_eq!(first.next, Some(NextPickDto::Point));
    s.tool_cancel();
    // Et eksisterende punkt oppgis med navn.
    let made = click(&mut s, "point", 2.0, 1.0);
    assert_eq!(made.status, ToolStatus::Created);
    let name = s
        .objects()
        .into_iter()
        .find(|o| o.id == made.created[0])
        .and_then(|o| o.name)
        .expect("punktet har navn");
    let picked = click(&mut s, "line", 2.0, 1.0);
    assert_eq!(picked.selected_names, vec![name]);
    assert_eq!(picked.next, Some(NextPickDto::Point));
    // Punkt og linje: etter punktet venter verktøyet på en linje.
    s.tool_cancel();
    let perp = click(&mut s, "perpendicular", 2.0, 1.0);
    assert_eq!(perp.next, Some(NextPickDto::Object));
    // Ferdig verktøy har ikke noe neste steg.
    s.tool_cancel();
    click(&mut s, "line", 2.0, 1.0);
    let done = click(&mut s, "line", 5.0, 5.0);
    assert_eq!((done.status, done.next), (ToolStatus::Created, None));
}

#[test]
fn tools_build_a_triangle() {
    let mut s = Session::new();
    for (n, (x, y)) in [(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)].into_iter().enumerate() {
        let reply = click(&mut s, "polygon", x, y);
        // Punktene lages først når mangekanten lukkes, men valgene telles.
        assert_eq!(
            (reply.status, reply.picks, reply.selected.len()),
            (ToolStatus::Pending, n + 1, 0)
        );
    }
    let preview = s.tool_preview("polygon", &viewport(), 0.0, 0.0);
    assert!(preview.items.iter().any(|i| matches!(i, DrawItem::Polygon { .. })));
    let done = click(&mut s, "polygon", 0.0, 0.0);
    assert_eq!((done.status, done.created.len()), (ToolStatus::Created, 7));
    assert_eq!(named(&s, "trekant1").decimal_value.unwrap().text, "6");
    assert!(s.undo());
    assert!(s.objects().is_empty());

    assert_eq!(click(&mut s, "circleRadius", 1.0, 1.0).status, ToolStatus::NeedsValue);
    let bad = s.tool_value("(");
    assert_eq!(bad.status, ToolStatus::Error);
    assert_eq!(s.tool_value("2").status, ToolStatus::Created);
    assert_eq!(click(&mut s, "segment", 5.0, 5.0).status, ToolStatus::Pending);
    assert!(s.tool_cancel());
    assert!(!s.tool_cancel());
    assert_eq!(click(&mut s, "nonsense", 0.0, 0.0).status, ToolStatus::Ignored);
}

#[test]
fn typed_input_never_takes_over_constructed_objects() {
    let mut s = Session::new();
    click(&mut s, "line", 0.0, 0.0);
    click(&mut s, "line", 2.0, 1.0);
    // Linjen heter `f`, og etiketten er skjult.
    assert_eq!(named(&s, "f").kind, ObjectKind::Line);
    let result = s.eval_input("f(x) = x^2");
    assert!(matches!(result, InputResult::Error { ref error, .. } if error.code == "nameTaken"));
    assert_eq!(named(&s, "f").text, "f = Linje(A, B)");
    assert_eq!(ok(&mut s, "x^2").name.as_deref(), Some("g"));
}

#[test]
fn parameters_named_like_polygon_sides_refer_to_them() {
    let mut s = Session::new();
    for (x, y) in [(0.0, 0.0), (4.0, 0.0), (0.0, 3.0), (0.0, 0.0)] {
        click(&mut s, "polygon", x, y);
    }
    // Sidene heter `a`, `b` og `c`, så de blir lengder og ikke nye glidere.
    let f = ok(&mut s, "f(x) = a x^2 + b");
    assert!(s.objects().iter().all(|o| o.slider.is_none()));
    assert_eq!(ok(&mut s, "f(1)").decimal_value.unwrap().text, "9");
    assert!(f.error.is_none());
}

#[test]
fn editing_the_definition_keeps_the_chosen_colour() {
    let mut s = Session::new();
    let f = ok(&mut s, "f(x) = x");
    let colour = ObjectPatch { color: Some("--obj-6".to_owned()), ..Default::default() };
    s.update_objects(&[f.id], &colour);
    let text = ObjectPatch { definition: Some("f(x) = 2x".to_owned()), ..Default::default() };
    s.update_objects(&[f.id], &text);
    assert_eq!(named(&s, "f").color, "--obj-6");
    ok(&mut s, "f(x) = 3x");
    assert_eq!(named(&s, "f").color, "--obj-6");
}

fn row(result: CasResult) -> CasRowDto {
    match result {
        CasResult::Ok { row } => *row,
        other => panic!("{other:?}"),
    }
}

#[test]
fn cas_rows_reference_each_other() {
    let mut s = Session::new();
    ok(&mut s, "a = 3");
    let first = row(s.cas_eval(1, "a + 1", CasMode::Numeric));
    assert_eq!(first.output.unwrap().text, "4");
    let second = row(s.cas_eval(2, "2$1", CasMode::Numeric));
    assert_eq!(second.output.unwrap().text, "8");
    assert!(second.input_latex.contains(r"\$ 1"), "{}", second.input_latex);
    // Svaret fra en tidligere rad settes inn før likningen løses.
    let third = row(s.cas_eval(3, "x^2 = $2", CasMode::Solve));
    assert_eq!(third.status, CasStatus::Ok);
    // Radene regnes på nytt når dokumentet endres.
    let a = named(&s, "a");
    s.set_slider(a.id, 4.0, None);
    assert_eq!(s.cas_rows()[1].output.as_ref().unwrap().text, "10");
    assert!(matches!(s.cas_eval(1, "$1", CasMode::Exact), CasResult::Error { .. }));
    assert!(matches!(s.cas_eval(9, "(", CasMode::Exact), CasResult::Error { .. }));
    assert!(s.cas_delete(1));
    assert_eq!(s.cas_rows()[0].status, CasStatus::Error);
    // Radene følger den felles angreloggen.
    assert!(s.undo());
    assert_eq!(s.cas_rows().len(), 3);
}

#[test]
fn calculator_changes_nothing() {
    let s = Session::new();
    let CalcResult::Ok { answer } = s.calculate("sqrt(16) + 1", &[]) else { panic!() };
    assert_eq!(answer.decimal.text, "5");
    assert!(!s.document_state().dirty);
}

mod cas;
pub(crate) mod cas_differential;
mod settings;

#[test]
fn a_waiting_tool_says_what_it_asks_for() {
    use crate::ValueKind::{Angle, Corners, Factor, Height, Length, Text};
    let asked = |reply: &ToolResult| reply.asks.as_ref().map(|q| (q.kind, q.initial.clone()));
    type Case<'a> = (&'a str, &'a [(f64, f64)], crate::ValueKind, &'a str);
    let planes: [Case; 6] = [
        ("segmentFixed", &[(0.0, 0.0)], Length, "3"),
        ("circleRadius", &[(0.0, 0.0)], Length, "3"),
        ("regularPolygon", &[(0.0, 0.0), (2.0, 0.0)], Corners, "5"),
        ("rotate", &[(1.0, 1.0), (0.0, 0.0)], Angle, "45°"),
        ("dilate", &[(1.0, 1.0), (0.0, 0.0)], Factor, "2"),
        ("text", &[(1.0, 1.0)], Text, ""),
    ];
    for (tool, clicks, kind, initial) in planes {
        let mut s = Session::new();
        ok(&mut s, "P = (1, 1)");
        let mut reply = None;
        for (x, y) in clicks {
            let next = click(&mut s, tool, *x, *y);
            assert_eq!(asked(&next).is_some(), next.status == ToolStatus::NeedsValue, "{tool}");
            reply = Some(next);
        }
        let reply = reply.expect("klikk");
        assert_eq!(asked(&reply), Some((kind, initial.to_owned())), "{tool}: {reply:?}");
        if kind != Text {
            // Avvises svaret, står spørsmålet i dialogen; motoren sender det ikke på nytt.
            let bad = s.tool_value("(");
            assert_eq!((bad.status, asked(&bad)), (ToolStatus::Error, None), "{tool}");
            assert_eq!(s.tool_value(initial).status, ToolStatus::Created, "{tool}");
        }
    }

    for tool in ["prism", "pyramid"] {
        let mut s = Session::new();
        s.set_surface(crate::SurfaceKind::Space);
        let mut reply = None;
        for ground in [[0.0, 0.0], [2.0, 0.0], [0.0, 2.0], [0.0, 0.0]] {
            reply = Some(s.space_tool_click(&crate::SpaceToolClick {
                tool: tool.to_owned(),
                object: None,
                ground: Some(ground),
                units_per_px: 0.01,
            }));
        }
        let reply = reply.expect("klikk");
        assert_eq!(asked(&reply), Some((Height, "3".to_owned())), "{tool}: {reply:?}");
        assert_eq!(s.tool_value("3").status, ToolStatus::Created, "{tool}");
    }
}
