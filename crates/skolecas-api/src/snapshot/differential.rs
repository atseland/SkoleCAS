//! Differensialtest for objektene og radene som endringer i `ui_snapshot`: et grensesnitt som
//! fletter inn svarene (`apply_objects`, `apply_rows`, som `ui/src/listChanges.ts`), skal etter
//! hvert steg ha nøyaktig de samme listene som motoren gir nå, sammenlignet som JSON. Stegene er
//! tilfeldige endringer med faste frø; kjør også i release:
//! `cargo nextest run --release -p skolecas-api snapshot`. Flere frø med `SNAPSHOT_DIFF_SEEDS`.

use serde_json::{Value, json};

use super::{Known, ObjectList, RowList, apply_objects, apply_rows};
use crate::session::tests::cas_differential::Dice;
use crate::{CasRowDto, Host, ObjectDto, Subtasks};

/// Det grensesnittet har: merkene og listene slik de er flettet inn.
#[derive(Default)]
struct Client {
    known: Known,
    objects: Vec<ObjectDto>,
    rows: Vec<CasRowDto>,
    subtasks: Option<Subtasks>,
}

/// Hvor mye testen faktisk prøver endringene.
#[derive(Default, Debug)]
struct Tally {
    fetches: usize,
    /// Henting med endringer i objektene (ikke hele lista, ikke tom).
    object_changes: usize,
    removed: usize,
    reordered: usize,
    /// Henting med endrede rader.
    row_changes: usize,
    /// Hentinger der radlisten ble kortere eller lengre.
    resized: usize,
    full_objects: usize,
    /// Hentinger der ingenting i objektene var endret.
    idle: usize,
}

fn rpc(host: &mut Host, command: &str, args: Value) -> Option<Value> {
    crate::rpc::call(host, command, args).ok()
}

fn as_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("JSON")
}

/// Hent øyeblikksbildet som grensesnittet, flett det inn, og sjekk mot listene motoren har nå.
fn fetch(host: &mut Host, client: &mut Client, tally: &mut Tally, log: &[String]) {
    let snapshot = host.snapshot(&client.known).expect("ui_snapshot");
    tally.fetches += 1;
    match &snapshot.objects {
        ObjectList::All { .. } => tally.full_objects += 1,
        ObjectList::Changes { changed, removed, order } => {
            if changed.is_empty() && removed.is_empty() && order.is_none() {
                tally.idle += 1;
            } else {
                tally.object_changes += 1;
            }
            tally.removed += usize::from(!removed.is_empty());
            tally.reordered += usize::from(order.is_some());
        }
    }
    if let RowList::Changes { len, changed } = &snapshot.cas_rows {
        tally.row_changes += usize::from(!changed.is_empty());
        tally.resized += usize::from(*len != client.rows.len());
    }
    client.objects = apply_objects(&client.objects, &snapshot.objects)
        .unwrap_or_else(|| panic!("objektene passer ikke etter {log:?}"));
    client.rows = apply_rows(&client.rows, &snapshot.cas_rows)
        .unwrap_or_else(|| panic!("radene passer ikke etter {log:?}"));
    if let Some(subtasks) = snapshot.subtasks {
        client.subtasks = Some(subtasks);
    }
    client.known = Known {
        objects: snapshot.objects_stamp,
        cas_rows: snapshot.cas_stamp,
        subtasks: snapshot.subtasks_stamp,
        tools: snapshot.tools_stamp,
    };
    let objects = host.session.objects();
    assert_eq!(as_json(&client.objects), as_json(&objects), "objektene etter {log:?}");
    assert_eq!(as_json(&client.rows), as_json(&host.session.cas_rows()), "radene etter {log:?}");
    let subtasks = client.subtasks.as_ref().map(as_json);
    assert_eq!(subtasks, Some(as_json(&host.session.subtasks())), "deloppgavene etter {log:?}");
}

/// Objektene og radene hvert dokument starter med.
fn setup(host: &mut Host) {
    for text in
        ["P = (1, 2)", "Q = (3, 1)", "k = 2", "s = Linjestykke(P, Q)", "M = Midtpunkt(P, Q)"]
    {
        rpc(host, "eval_input", json!({ "text": text }));
    }
    rpc(host, "sheet_set", json!({ "cell": "A1", "text": "2" }));
    for (row, text) in [(1, "a := k + 1"), (2, "b)"), (3, "x(P) + a"), (4, "f(x) := k x")] {
        rpc(host, "cas_eval", json!({ "row": row, "text": text, "mode": "exact" }));
    }
}

/// Inntastinger i algebrafeltet: nye objekter, nye definisjoner (også en som flytter `P` bak
/// `Q` i rekkefølgen) og objekter i rommet.
const INPUTS: &[&str] = &[
    "P = (%, 1)",
    "P = Q + (1, 0)",
    "P = (1, 2)",
    "Q = (%, 3)",
    "k = %",
    "R = (%, %)",
    "g(x) = A1 x + k",
    "c = Sirkel(P, Q)",
    "T = (1, %, 2)",
    "n = % + k",
];

/// Radtekstene i CAS.
const ROWS: &[&str] =
    &["a := %", "x(P) + a", "b)", "f(%)", "1 / (k - 2)", "(%, 1)", "Løs(x^2 = k, x)", "A1 + k"];

fn text(dice: &mut Dice, template: &str) -> String {
    let mut out = template.to_owned();
    while out.contains('%') {
        out = out.replacen('%', &dice.small().to_string(), 1);
    }
    out
}

fn run(seed: u64, steps: usize, tally: &mut Tally, dir: &std::path::Path) {
    let mut dice = Dice(seed);
    let mut host = Host::new(None);
    setup(&mut host);
    let mut client = Client::default();
    let mut log = vec![format!("frø {seed}")];
    fetch(&mut host, &mut client, tally, &log);
    let mut gesture = 1;
    for _ in 0..steps {
        let objects = host.session.objects();
        let rows = host.session.cas_rows().len();
        let any = |dice: &mut Dice| objects.get(dice.below(objects.len().max(1))).map(|o| o.id);
        let point =
            |name: &str| objects.iter().find(|o| o.name.as_deref() == Some(name)).map(|o| o.id);
        let roll = dice.below(100);
        let step = match roll {
            0..25 => {
                let name = if dice.below(3) == 0 { "Q" } else { "P" };
                let Some(id) = point(name) else { continue };
                let (x, y) = (dice.small(), dice.small());
                // Halvparten av gangene i samme bevegelse som forrige flytting.
                if dice.below(2) == 0 {
                    gesture += 1;
                }
                let args =
                    json!({ "id": id, "x": x, "y": y, "unitsPerPx": 0.01, "gesture": gesture });
                rpc(&mut host, "move_point", args);
                format!("flytt {name} til ({x}, {y}), gest {gesture}")
            }
            25..35 => {
                let Some(id) = point("k") else { continue };
                let v = dice.small();
                rpc(&mut host, "set_slider", json!({ "id": id, "value": v, "gesture": null }));
                format!("k = {v}")
            }
            35..40 => {
                let v = dice.small();
                rpc(&mut host, "sheet_set", json!({ "cell": "A1", "text": v.to_string() }));
                format!("A1 = {v}")
            }
            40..50 => {
                let template = dice.pick(INPUTS);
                let input = text(&mut dice, template);
                rpc(&mut host, "eval_input", json!({ "text": input }));
                format!("algebrafeltet: {input}")
            }
            50..55 => {
                let Some(id) = any(&mut dice) else { continue };
                rpc(&mut host, "delete_object", json!({ "id": id }));
                format!("slett objekt {id}")
            }
            55..60 => {
                let Some(id) = any(&mut dice) else { continue };
                let patch = if dice.below(2) == 0 {
                    json!({ "visible": dice.below(2) == 0 })
                } else {
                    json!({ "name": format!("N{}", dice.below(5)) })
                };
                rpc(&mut host, "update_object", json!({ "ids": [id], "patch": patch }));
                format!("endre objekt {id}: {patch}")
            }
            60..70 => {
                let row = 1 + dice.below(rows + 1);
                let template = dice.pick(ROWS);
                let input = text(&mut dice, template);
                rpc(&mut host, "cas_eval", json!({ "row": row, "text": input, "mode": "exact" }));
                format!("rad {row}: {input}")
            }
            70..74 if rows > 0 => {
                let row = 1 + dice.below(rows);
                rpc(&mut host, "cas_delete", json!({ "row": row }));
                format!("slett rad {row}")
            }
            74..77 if rows > 0 => {
                let row = 1 + dice.below(rows);
                let shown = dice.below(2) == 0;
                rpc(&mut host, "cas_show", json!({ "row": row, "shown": shown }));
                format!("vis rad {row}: {shown}")
            }
            77..82 => {
                rpc(&mut host, "undo", json!({}));
                "angre".to_owned()
            }
            82..85 => {
                rpc(&mut host, "redo", json!({}));
                "gjør om".to_owned()
            }
            85..89 => {
                let surface = if dice.below(2) == 0 { "plane" } else { "space" };
                rpc(&mut host, "set_surface", json!({ "surface": surface }));
                format!("flate {surface}")
            }
            89..93 => {
                let tasks = host.task_list();
                if tasks.tasks.len() < 3 && dice.below(2) == 0 {
                    rpc(&mut host, "task_add", json!({ "name": null }));
                    setup(&mut host);
                    "ny oppgave".to_owned()
                } else if tasks.tasks.len() > 1 && dice.below(3) == 0 {
                    // Den gitte tilbake blir valgt, med samme innhold som før slettingen.
                    let id = tasks.tasks[dice.below(tasks.tasks.len())].id;
                    rpc(&mut host, "task_delete", json!({ "id": id }));
                    rpc(&mut host, "task_restore", json!({}));
                    format!("slett og gi tilbake oppgave {id}")
                } else {
                    let id = tasks.tasks[dice.below(tasks.tasks.len())].id;
                    rpc(&mut host, "task_select", json!({ "id": id }));
                    format!("velg oppgave {id}")
                }
            }
            93..95 => {
                if dice.below(2) == 0 {
                    rpc(&mut host, "new_document", json!({}));
                    setup(&mut host);
                    "nytt dokument".to_owned()
                } else {
                    let path = dir.join(format!("{seed}.skcas"));
                    host.save_to(path.clone()).expect("lagring");
                    host.open(path).expect("åpning");
                    "lagre og åpne".to_owned()
                }
            }
            95..97 => {
                // Svaret kommer aldri fram: grensesnittet beholder merkene og listene.
                let _ = host.snapshot(&client.known);
                "svaret gikk tapt".to_owned()
            }
            97..98 => {
                // En annen spør uten merker (som selvtesten).
                let _ = host.snapshot(&Known::default());
                "henting uten merker".to_owned()
            }
            _ => {
                rpc(&mut host, "end_gesture", json!({ "gesture": gesture }));
                format!("slipp gest {gesture}")
            }
        };
        log.push(step);
        // En tredjedel av gangene hentes ikke bildet, så neste henting ser to endringer.
        if dice.below(3) == 0 {
            continue;
        }
        fetch(&mut host, &mut client, tally, &log);
    }
}

/// Mange korte løp med faste frø. Flere frø: `SNAPSHOT_DIFF_SEEDS=2000` (fra `SNAPSHOT_DIFF_FROM`).
#[test]
fn merged_changes_match_the_full_lists() {
    let number = |name: &str, default: u64| {
        std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let dir = std::env::temp_dir().join(format!("skolecas-snapshot-diff-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mappe");
    let from = number("SNAPSHOT_DIFF_FROM", 0);
    let mut tally = Tally::default();
    for seed in from..from + number("SNAPSHOT_DIFF_SEEDS", 30) {
        run(seed, 30, &mut tally, &dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("{tally:?}");
    // Testen må faktisk prøve endringene, med borte objekter og rader. Motoren holder objektene
    // ordnet etter id, så en ny rekkefølge kommer bare med hele lista (angre, åpne); den prøves i
    // `a_new_order_is_sent_and_followed` under.
    assert!(tally.object_changes * 3 > tally.fetches, "{tally:?}");
    assert!(tally.removed * 30 > tally.fetches, "{tally:?}");
    assert!(tally.row_changes * 5 > tally.fetches && tally.resized > 0, "{tally:?}");
    assert!(tally.full_objects * 20 > tally.fetches, "{tally:?}");
}

/// Rekkefølgen sendes når den ikke følger av reglene, og grensesnittet følger den.
#[test]
fn a_new_order_is_sent_and_followed() {
    let mut host = Host::new(None);
    for text in ["A = (1, 2)", "B = (3, 1)", "c = 4", "d = 5", "E = (0, 0)"] {
        rpc(&mut host, "eval_input", json!({ "text": text }));
    }
    let all = host.session.objects();
    let scope = host.scope();
    let (first, base) = super::objects_since(None, "", scope, all.clone()).expect("liste");
    let shown = apply_objects(&[], &first).expect("hel liste");
    let ids = |list: &[ObjectDto]| list.iter().map(|o| o.id).collect::<Vec<_>>();
    // Byttet om, ett tatt bort og ett nytt foran de gamle.
    let mut changed_c = all[2].clone();
    changed_c.text = "c = 6".into();
    let mut added = all[3].clone();
    added.id = 100;
    let [a, b, c, d, e] = [0, 1, 2, 3, 4].map(|i| all[i].clone());
    for (next, sends_order) in [
        (vec![b.clone(), a.clone(), changed_c.clone(), d.clone(), e.clone()], true),
        (vec![e.clone(), a.clone(), b.clone(), d.clone()], true),
        (vec![a.clone(), b.clone(), d.clone(), e.clone(), changed_c], true),
        (vec![added.clone(), a.clone(), b.clone(), c.clone(), d.clone(), e.clone()], true),
        (vec![a.clone(), c.clone(), e.clone(), added], false),
        (vec![a, c, e], false),
    ] {
        let (list, _) =
            super::objects_since(Some(&base), &base.stamp, scope, next.clone()).expect("endringer");
        let ObjectList::Changes { order, .. } = &list else { panic!("hel liste: {list:?}") };
        assert_eq!(order.is_some(), sends_order, "{:?}", ids(&next));
        let merged = apply_objects(&shown, &list).expect("passer");
        assert_eq!(as_json(&merged), as_json(&next));
    }
    // Endringer som ikke passer med det som vises, avvises.
    let gone = ObjectList::Changes { changed: vec![], removed: vec![999], order: None };
    assert!(apply_objects(&shown, &gone).is_none());
    let short = ObjectList::Changes { changed: vec![], removed: vec![], order: Some(vec![1]) };
    assert!(apply_objects(&shown, &short).is_none());
    let rows = RowList::Changes { len: 2, changed: vec![] };
    assert!(apply_rows(&[], &rows).is_none());
}
