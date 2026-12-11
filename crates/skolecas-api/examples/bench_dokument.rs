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
    let mut objects: Vec<ObjectRecord> = Vec::with_capacity(5_000);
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
    for g in 0..1000 {
        let (x, y) = (f64::from(g % 40) * 0.5 - 10.0, f64::from(g / 40) * 0.5 - 6.0);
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
/// `stor.skcas` er dokumentet over, `stor-glider.skcas` det samme med glideren `a` i
/// grafikkfeltet og `=A·a` i B1:B1000, så et glidertrekk endrer 9000 celler.
///
/// Glideren settes inn som post, ikke gjennom en åpnet stor fil: å lagre den store fila etter
/// en innskriving tok over 10 minutter (`cas_rows::companions`, målt 2026-12-11, docs/ytelse.md).
fn write_fixtures(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).expect("mappe");
    let mut document = large_document();
    skolecas_doc::save(&document, &dir.join("stor.skcas")).expect("lagring");
    let mut h = host();
    let a = input(&mut h, "a = 1");
    let patch = json!({ "sliderStep": 0.0001, "sliderShown": true, "sliderAt": [-2.0, 1.0] });
    call(&mut h, "update_object", json!({ "ids": [a], "patch": patch }));
    let sample = h.session.to_document().expect("dokument");
    let mut slider =
        sample.tasks[0].plane.objects.iter().find(|o| o.name == "a").expect("glider").clone();
    let objects = &mut document.tasks[0].plane.objects;
    if let Some(tool) = slider.tool_definition.as_mut() {
        tool["order"] = json!(objects.len() as u64 + 1);
    }
    objects.push(slider);
    for r in 1..=1000 {
        document.tasks[0].spreadsheet.insert(format!("B{r}"), format!("=A{r}*a"));
    }
    skolecas_doc::save(&document, &dir.join("stor-glider.skcas")).expect("lagring");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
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

    println!();
    timed("angre 200 steg", || {
        for _ in 0..200 {
            assert!(h.session.undo())
        }
    });
    timed("gjøre om 200 steg", || {
        for _ in 0..200 {
            assert!(h.session.redo())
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
            assert!(h.session.undo())
        }
    });
    timed("gjøre om 100 steg", || {
        for _ in 0..100 {
            assert!(h.session.redo())
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}
