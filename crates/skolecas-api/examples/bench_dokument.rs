//! Oppstart, åpning av en stor fil, redigering i den og minnet angreloggen bruker:
//! `cargo run --release -p skolecas-api --example bench_dokument`. Se docs/ytelse.md.
//! Med `-- --skriv <mappe>` skrives bare testfilene til ytelsesmålingen i grensesnittet.

mod bench_felles;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use bench_felles::{Step, call, host, id_of, input, step, viewport};
use serde_json::{Value, json};
use skolecas_api::Host;
use skolecas_doc::{Document, ObjectRecord};

/// Teller levende byte på haugen.
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let now = LIVE.fetch_add(by, Ordering::Relaxed) + by;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

// Måleverktøy: teller bare, og sender alt videre til systemets allokator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        grew(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn mib(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

fn timed<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = f();
    println!("{label:<48} {:>10.2} ms", start.elapsed().as_secs_f64() * 1e3);
    out
}

/// Et dokument med 5000 objekter og 10 000 celler, bygget fra postene i filformatet.
fn large_document() -> Document {
    document_with(1000, false)
}

/// Som [`large_document`] med `groups` grupper à fem objekter. Med `points_only` er linjestykket,
/// sirkelen og midtpunktet frie punkter i stedet (ingen objekter som bygger på andre).
fn document_with(groups: u32, points_only: bool) -> Document {
    // Én prøve av hvert slag gir posten slik appen selv skriver den.
    let mut h = host();
    for text in [
        "A = (1, 2)",
        "B = (3, 1)",
        "s = Linjestykke(A, B)",
        "M = Midtpunkt(A, B)",
        "n = 2.5",
        "c = Sirkel(A, B)",
    ] {
        input(&mut h, text);
    }
    let sample = h.session.to_document().expect("dokument");
    let template = |name: &str| -> ObjectRecord {
        sample.tasks[0].plane.objects.iter().find(|o| o.name == name).expect("prøve").clone()
    };
    let [a, s, m, n, c] = ["A", "s", "M", "n", "c"].map(template);
    let mut objects: Vec<ObjectRecord> = Vec::with_capacity(5 * groups as usize);
    let mut push =
        |mut record: ObjectRecord, name: String, definition: String, args: Vec<String>| {
            let order = objects.len() as u64 + 1;
            record.name = name;
            record.definition = definition;
            let tool = record.tool_definition.as_mut().expect("verktøy");
            tool["order"] = json!(order);
            if !args.is_empty() {
                tool["args"] = json!(args);
            }
            objects.push(record);
        };
    for g in 0..groups {
        // 1000 grupper fyller 40 × 25 som før; færre ligger i et kvadrat rundt origo.
        let (x, y) = if groups >= 1000 {
            (f64::from(g % 40) * 0.5 - 10.0, f64::from(g / 40) * 0.5 - 6.0)
        } else {
            let side = f64::from(groups).sqrt().ceil() as u32;
            let half = f64::from(side) * 0.25;
            (f64::from(g % side) * 0.5 - half, f64::from(g / side) * 0.5 - half)
        };
        if points_only {
            for (name, dx) in [("P", 0.0), ("Q", 0.3), ("R", 0.1), ("S", 0.2)] {
                let (name, x) = (format!("{name}_{g}"), x + dx);
                let definition = format!("{name} = ({x}, {y})");
                push(a.clone(), name, definition, vec![x.to_string(), y.to_string()]);
            }
            push(n.clone(), format!("n_{g}"), format!("n_{g} = {g} + 0.5"), Vec::new());
            continue;
        }
        let (p, q) = (format!("P_{g}"), format!("Q_{g}"));
        for (name, x, y) in [(&p, x, y), (&q, x + 0.3, y + 0.2)] {
            push(
                a.clone(),
                name.clone(),
                format!("{name} = ({x}, {y})"),
                vec![x.to_string(), y.to_string()],
            );
        }
        let pair = vec![p.clone(), q.clone()];
        match g % 2 {
            0 => push(s.clone(), format!("s_{g}"), String::new(), pair.clone()),
            _ => push(c.clone(), format!("c_{g}"), String::new(), pair.clone()),
        }
        push(m.clone(), format!("M_{g}"), String::new(), pair);
        push(n.clone(), format!("n_{g}"), format!("n_{g} = {g} + 0.5"), Vec::new());
    }
    let mut document = sample.clone();
    document.tasks[0].plane.objects = objects;
    for r in 1..=1000 {
        document.tasks[0].spreadsheet.insert(format!("A{r}"), r.to_string());
        for (col, left) in ["B", "C", "D", "E", "F", "G", "H", "I", "J"]
            .iter()
            .zip(["A", "B", "C", "D", "E", "F", "G", "H", "I"])
        {
            document.tasks[0].spreadsheet.insert(format!("{col}{r}"), format!("={left}{r}+1"));
        }
    }
    document
}

fn draw() -> Value {
    json!({ "view": "graphics", "viewport": viewport() })
}

fn first_screen(h: &mut Host) {
    for command in ["objects", "cas_rows", "document_state"] {
        call(h, command, json!({}));
    }
    call(h, "draw_list", draw());
}

/// Skriv filene ytelsesmålingen i grensesnittet åpner (`ui/e2e/ytelse-ui.mjs`) til `dir`:
/// - `middels.skcas`: 100 objekter (20 grupper) rundt origo og de 10 000 cellene;
/// - `ark.skcas`: de 10 000 cellene, glideren `a` i grafikkfeltet og `=A·a` i B1:B1000, så et
///   glidertrekk endrer 9000 celler, og ingen andre objekter;
/// - `stor.skcas`: den store fila ([`large_document`]: 5000 objekter og 10 000 celler).
///
/// Filene er de samme som før rettingen av `cas_rows` (11. desember 2026), så målingene i
/// grensesnittet kan sammenlignes før og etter. Glideren settes inn som post, slik den ble da å
/// lagre den store fila etter en innskriving tok over 10 minutter.
fn write_fixtures(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).expect("mappe");
    skolecas_doc::save(&document_with(20, false), dir.join("middels.skcas")).expect("lagring");
    let mut document = document_with(0, false);
    let mut h = host();
    let a = input(&mut h, "a = 1");
    let patch = json!({ "sliderStep": 0.0001, "sliderShown": true, "sliderAt": [-2.0, 1.0] });
    call(&mut h, "update_object", json!({ "ids": [a], "patch": patch }));
    let sample = h.session.to_document().expect("dokument");
    let slider =
        sample.tasks[0].plane.objects.iter().find(|o| o.name == "a").expect("glider").clone();
    document.tasks[0].plane.objects = vec![slider];
    for r in 1..=1000 {
        document.tasks[0].spreadsheet.insert(format!("B{r}"), format!("=A{r}*a"));
    }
    skolecas_doc::save(&document, dir.join("ark.skcas")).expect("lagring");
    skolecas_doc::save(&large_document(), dir.join("stor.skcas")).expect("lagring");
}

/// Hvordan åpning og første skjerm vokser med antall objekter: `-- --skala [grupper ...]`
/// (fem objekter per gruppe). «punkter» er de samme mengdene med bare frie punkter og tall;
/// `--skala punkter …` eller `--skala blandet …` måler bare den ene.
fn scale(groups: &[u32], kinds: &[bool]) {
    let dir = std::env::temp_dir().join(format!("skolecas-skala-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mappe");
    println!(
        "{:<22} {:>10} {:>10} {:>10} {:>10} {:>10} {:>9}",
        "objekter", "åpne", "cas_rows", "ui_snapsh", "objects", "draw_list", "kB snap"
    );
    for &points_only in kinds {
        for &g in groups {
            let path = dir.join(format!("{g}-{points_only}.skcas"));
            skolecas_doc::save(&document_with(g, points_only), &path).expect("lagring");
            let mut h = host();
            let start = Instant::now();
            h.open(path).expect("åpning");
            let open = start.elapsed().as_secs_f64() * 1e3;
            let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
            let (rows, _, _) = call(&mut h, "cas_rows", json!({}));
            let (snap, bytes, _) = call(&mut h, "ui_snapshot", json!({}));
            let (objects, _, _) = call(&mut h, "objects", json!({}));
            let (drawn, _, _) = call(&mut h, "draw_list", draw());
            let kind = if points_only { "punkter" } else { "blandet" };
            println!(
                "{:<22} {open:>10.1} {:>10.1} {:>10.1} {:>10.1} {:>10.1} {:>9}",
                format!("{} {kind}", g * 5),
                ms(rows),
                ms(snap),
                ms(objects),
                ms(drawn),
                bytes / 1024
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Legg byte i `value` (serialisert) til `path` og stiene under, med listeindekser slått sammen
/// til `[]` og tegneelementene skilt etter `type`.
fn tally(value: &Value, path: &str, out: &mut std::collections::BTreeMap<String, (usize, usize)>) {
    let size = serde_json::to_string(value).expect("JSON").len();
    let entry = out.entry(path.to_string()).or_default();
    entry.0 += size;
    entry.1 += 1;
    match value {
        Value::Array(items) => items.iter().for_each(|v| tally(v, &format!("{path}[]"), out)),
        Value::Object(map) => {
            let kind = map.get("type").and_then(Value::as_str).map(|t| format!("<{t}>"));
            let base = format!("{path}{}", kind.unwrap_or_default());
            for (key, v) in map {
                tally(v, &format!("{base}.{key}"), out);
            }
        }
        _ => {}
    }
}

/// Hva svarene grensesnittet henter består av: `-- --bytes <fil.skcas> [dybde]`.
fn bytes(path: &str, depth: usize) {
    let mut path = std::path::PathBuf::from(path);
    if path.as_os_str() == "stor" {
        path = std::env::temp_dir().join(format!("skolecas-bytes-{}.skcas", std::process::id()));
        skolecas_doc::save(&large_document(), &path).expect("lagring");
    }
    let mut h = host();
    h.open(path).expect("åpning");
    let mut before = Value::Null;
    for (command, args) in [("ui_snapshot", json!({})), ("draw_list", draw())] {
        let (_, total, reply) = call(&mut h, command, args);
        if command == "ui_snapshot" {
            before = reply.clone();
        }
        let mut out = std::collections::BTreeMap::new();
        tally(&reply, "", &mut out);
        println!("\n# {command}: {} kB", total / 1024);
        for (key, (size, count)) in out {
            if key.matches('.').count() <= depth && size * 200 >= total {
                println!(
                    "{:>9.1} kB {:>5.1} % {count:>7}  {key}",
                    size as f64 / 1024.0,
                    size as f64 * 100.0 / total as f64
                );
            }
        }
        if command == "draw_list" {
            polylines(&reply);
        }
    }
    // Hvor mye av øyeblikksbildet som er nytt etter at ett fritt punkt er flyttet, slik
    // grensesnittet henter det under draing (med merket på CAS-radene det har).
    let Some(point) = h.session.construction().find("P_0").map(|id| id.0) else { return };
    let args = json!({ "id": point, "x": 0.5, "y": 0.5, "unitsPerPx": 0.02, "gesture": 1 });
    call(&mut h, "move_point", args);
    let known = json!({ "known": { "casRows": before["casStamp"] } });
    let (took, total, after) = call(&mut h, "ui_snapshot", known.clone());
    println!(
        "\n# ui_snapshot etter at P_0 er flyttet: {} kB, {:.1} ms",
        total / 1024,
        took.as_secs_f64() * 1e3
    );
    // Det samme kallet uten endring imellom, og bare objektene, for å skille utregning og
    // serialisering.
    let (again, ..) = call(&mut h, "ui_snapshot", known);
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
    print!("samme ui_snapshot igjen {:.1} ms; rett etter en ny flytting:", ms(again));
    for (i, command) in ["objects", "cas_rows", "document_state"].into_iter().enumerate() {
        let x = 0.6 + 0.1 * i as f64;
        let args = json!({ "id": point, "x": x, "y": 0.5, "unitsPerPx": 0.02, "gesture": 1 });
        call(&mut h, "move_point", args);
        let (took, ..) = call(&mut h, command, json!({}));
        print!(" {command} {:.1} ms", ms(took));
    }
    println!();
    for list in ["objects", "casRows", "subtasks"] {
        let size = |v: &Value| serde_json::to_string(v).expect("JSON").len();
        let (old, new) = (&before[list], &after[list]);
        let changed = match (old.as_array(), new.as_array()) {
            (Some(old), Some(new)) => {
                let differ: Vec<&Value> = new
                    .iter()
                    .enumerate()
                    .filter(|(i, v)| old.get(*i) != Some(*v))
                    .map(|(_, v)| v)
                    .collect();
                format!(
                    "{} av {} endret ({} kB)",
                    differ.len(),
                    new.len(),
                    differ.iter().map(|v| size(v)).sum::<usize>() / 1024
                )
            }
            _ if old == new => "uendret".to_owned(),
            _ if new.is_null() => "ikke sendt".to_owned(),
            _ => "endret".to_owned(),
        };
        println!("{list}: {} kB, {changed}", size(new) / 1024);
    }
}

/// Flytte ett punkt som grensesnittet gjør det: endringen, `ui_snapshot` med merkene fra forrige
/// svar, og tegnelisten. Merkene som ikke finnes i en eldre utgave, ignoreres der, så målingen
/// kan kjøres før og etter en endring i kontrakten.
fn snapshot_rounds(h: &mut Host, point: u64) {
    let stamps = |reply: &Value| {
        let stamp = |key: &str| reply.get(key).cloned().unwrap_or_else(|| json!(""));
        json!({ "known": {
            "objects": stamp("objectsStamp"),
            "casRows": stamp("casStamp"),
            "subtasks": stamp("subtasksStamp"),
            "tools": stamp("toolsStamp"),
        } })
    };
    let (_, _, first) = call(h, "ui_snapshot", json!({}));
    let mut known = stamps(&first);
    let (mut snapshot, mut round) =
        (bench_felles::Samples::default(), bench_felles::Samples::default());
    let mut sizes = Vec::new();
    for i in 0..40u32 {
        let args = json!({ "id": point, "x": -7.0 + f64::from(i) * 0.01, "y": 2.5,
                           "unitsPerPx": 0.01, "gesture": 2000 });
        let (changed, ..) = call(h, "move_point", args);
        let (took, bytes, reply) = call(h, "ui_snapshot", known);
        known = stamps(&reply);
        let (drawn, ..) = call(h, "draw_list", draw());
        snapshot.add(took);
        round.add(changed + took + drawn);
        sizes.push(bytes);
    }
    sizes.sort_unstable();
    println!("\n## flytte ett punkt med ui_snapshot (merkene fra forrige svar)");
    println!("{:<28} {:>9} {:>9} {:>9}", "ms", "median", "p95", "maks");
    println!("{:<28} {}", "ui_snapshot", snapshot.report());
    println!("{:<28} {}", "hel UI-runde (ui_snapshot)", round.report());
    println!("ui_snapshot: median {} kB", sizes[sizes.len() / 2] / 1024);
}

/// Punktene i kurvene: hvor mange det er, hvor mange som ligger i utsnittet (`draw`), og
/// avstanden mellom nabopunkter der.
fn polylines(reply: &Value) {
    let (kx, ky) = (1200.0 / 24.0, 800.0 / 16.0);
    let inside = |p: &[f64; 2]| p[0].abs() <= 12.0 && p[1].abs() <= 8.0;
    let (mut total, mut shown) = (0, 0);
    let mut gaps = Vec::new();
    for item in reply["items"].as_array().into_iter().flatten() {
        let Some(points) = item["points"].as_array() else { continue };
        let points: Vec<[f64; 2]> = points
            .iter()
            .map(|p| [p[0].as_f64().unwrap_or(f64::NAN), p[1].as_f64().unwrap_or(f64::NAN)])
            .collect();
        total += points.len();
        shown += points.iter().filter(|p| inside(p)).count();
        for pair in points.windows(2).filter(|pair| pair.iter().all(inside)) {
            gaps.push(((pair[1][0] - pair[0][0]) * kx).hypot((pair[1][1] - pair[0][1]) * ky));
        }
    }
    gaps.sort_by(f64::total_cmp);
    let at = |q: f64| gaps.get(((gaps.len().max(1) - 1) as f64 * q) as usize).copied();
    println!(
        "kurvepunkter: {total}, i utsnittet {shown}; avstand der i px: 10 % {:.1?}, median {:.1?}, \
         90 % {:.1?}",
        at(0.1),
        at(0.5),
        at(0.9)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|a| a == "--bytes") {
        let depth = args.get(at + 2).and_then(|d| d.parse().ok()).unwrap_or(4);
        bytes(args.get(at + 1).expect("--bytes <fil>"), depth);
        return;
    }
    if let Some(at) = args.iter().position(|a| a == "--skala") {
        let groups: Vec<u32> = args[at + 1..].iter().filter_map(|a| a.parse().ok()).collect();
        let kinds: &[bool] = match args.get(at + 1).map(String::as_str) {
            Some("punkter") => &[true],
            Some("blandet") => &[false],
            _ => &[false, true],
        };
        scale(if groups.is_empty() { &[50, 100, 200, 400] } else { &groups }, kinds);
        return;
    }
    if let Some(at) = args.iter().position(|a| a == "--skriv") {
        let dir = args.get(at + 1).expect("--skriv <mappe>");
        write_fixtures(std::path::Path::new(dir));
        return;
    }
    let dir = std::env::temp_dir().join(format!("skolecas-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mappe");

    println!("# Oppstart");
    let mut empty = timed("Host::new (tom datamappe)", || Host::new(Some(dir.clone())));
    timed("første skjerm av et tomt dokument", || first_screen(&mut empty));

    println!("\n# Stor fil: 5000 objekter og 10 000 celler");
    let path = dir.join("stor.skcas");
    skolecas_doc::save(&large_document(), &path).expect("lagring");
    println!("filstørrelse: {} KiB", std::fs::metadata(&path).expect("fil").len() / 1024);
    let before = live();
    let mut h = host();
    timed("lese og pakke ut filen", || skolecas_doc::load(&path).expect("lesing"));
    timed("åpne (lese, tolke, bygge, regne)", || h.open(path.clone()).expect("åpning"));
    assert_eq!(h.session.construction().len(), 5_000);
    assert_eq!(h.session.construction().export_sheet().len(), 10_000);
    timed("første skjerm", || first_screen(&mut h));
    println!(
        "minne etter åpning: {:.1} MiB (topp {:.1} MiB)",
        mib(live() - before),
        mib(PEAK.load(Ordering::Relaxed))
    );
    timed("lagre", || h.save_to(dir.join("ut.skcas")).expect("lagring"));
    timed("skrive én CAS-rad (z = 5)", || {
        let rows = h.session.cas_rows().len();
        call(&mut h, "cas_eval", json!({ "row": rows + 1, "text": "z = 5", "mode": "exact" }));
    });
    timed("lagre etter innskrivingen", || h.save_to(dir.join("ut2.skcas")).expect("lagring"));
    timed("skrive i inntastingsfeltet (w = 7)", || input(&mut h, "w = 7"));
    timed("lagre etter innskrivingen", || h.save_to(dir.join("ut3.skcas")).expect("lagring"));

    println!("\n# Angreloggen: 200 steg (annenhver punktflytting og celleendring)");
    let opened = live();
    let point = id_of(&h, "P_0");
    let mut moves = Step::default();
    let mut cells = Step::default();
    for i in 0..100u32 {
        let args = json!({ "id": point, "x": -9.0 + f64::from(i) * 0.01, "y": 1.0,
                           "unitsPerPx": 0.01, "gesture": i + 1 });
        step(&mut h, &mut moves, ("move_point", args), ("draw_list", draw()));
        let mut text = String::new();
        let _ = write!(text, "{}", i + 5);
        let args = json!({ "cell": format!("A{}", i + 1), "text": text });
        step(
            &mut h,
            &mut cells,
            ("sheet_set", args),
            ("sheet_view", json!({ "row": 0, "rows": 40, "col": 0, "cols": 12 })),
        );
    }
    println!("angreloggen bruker {:.1} MiB", mib(live().saturating_sub(opened)));
    moves.print("flytte ett punkt (eget angresteg)");
    cells.print("skrive én celle (eget angresteg)");

    let mut drag = Step::default();
    for i in 0..60u32 {
        let args = json!({ "id": point, "x": -8.0 + f64::from(i) * 0.01, "y": 2.0,
                           "unitsPerPx": 0.01, "gesture": 1000 });
        step(&mut h, &mut drag, ("move_point", args), ("draw_list", draw()));
    }
    drag.print("draing av ett punkt i den store filen");
    snapshot_rounds(&mut h, point);

    println!();
    timed("angre 200 steg", || {
        for _ in 0..200 {
            assert!(h.session.undo());
        }
    });
    timed("gjøre om 200 steg", || {
        for _ in 0..200 {
            assert!(h.session.redo());
        }
    });

    println!("\n# Angreloggen, verste fall: 100 glidertrekk der 9000 celler endrer verdi");
    h.open(path.clone()).expect("åpning");
    let a = input(&mut h, "a = 1");
    call(&mut h, "update_object", json!({ "ids": [a], "patch": { "sliderStep": 0.0001 } }));
    let formulas: Vec<String> = (1..=1000).map(|r| format!("=A{r}*a")).collect();
    h.session.sheet_paste("B1", &formulas.join("\n")).expect("innliming");
    let pasted = live();
    let mut slides = Step::default();
    for i in 0..100u32 {
        let args = json!({ "id": a, "value": 1.0 + f64::from(i + 1) * 0.04, "gesture": 5000 + i });
        step(
            &mut h,
            &mut slides,
            ("set_slider", args),
            ("sheet_view", json!({ "row": 0, "rows": 40, "col": 0, "cols": 12 })),
        );
    }
    println!("angreloggen bruker {:.1} MiB", mib(live().saturating_sub(pasted)));
    slides.print("glidertrekk i den store filen (eget angresteg hver gang)");

    println!();
    timed("angre 100 steg", || {
        for _ in 0..100 {
            assert!(h.session.undo());
        }
    });
    timed("gjøre om 100 steg", || {
        for _ in 0..100 {
            assert!(h.session.redo());
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}
