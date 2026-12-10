//! Ytelse i økten: tegnecache for samplede objekter og slippet etter en interaktiv bevegelse.

use std::collections::HashMap;

use skolecas_expr::Expr;
use skolecas_geo::{Construction, DeferPolicy, ObjectId, SampleKey};

use crate::{Session, Viewport, draw, region};

type Lines = Vec<Vec<(f64, f64)>>;
type Rings = Vec<Vec<[f64; 2]>>;

struct Cached<T> {
    viewport: Viewport,
    key: SampleKey,
    points: T,
}

/// Punktene i grafene, kurvene og områdene slik de sist ble regnet ut, per visning og objekt.
/// En oppføring gjelder så lenge utsnittet og alt objektet leser, er det samme.
#[derive(Default)]
pub(crate) struct DrawCache {
    lines: HashMap<(u8, u64), Cached<Lines>>,
    rings: HashMap<(u8, u64), Cached<Rings>>,
}

fn lookup<'a, T>(
    map: &'a mut HashMap<(u8, u64), Cached<T>>,
    at: (u8, u64),
    viewport: &Viewport,
    key: SampleKey,
    compute: impl FnOnce() -> T,
) -> &'a T {
    let fresh = map.get(&at).is_none_or(|c| c.viewport != *viewport || c.key != key);
    if fresh {
        map.remove(&at);
    }
    let entry =
        map.entry(at).or_insert_with(|| Cached { viewport: *viewport, key, points: compute() });
    &entry.points
}

/// Cachen sett fra én visning.
pub(crate) struct ViewCache<'a> {
    cache: &'a mut DrawCache,
    view: u8,
}

impl ViewCache<'_> {
    pub fn curves(&mut self, c: &Construction, id: ObjectId, vp: &Viewport) -> &Lines {
        let compute = || c.curves(id, &draw::numeric(vp));
        // `sample_key` mangler bare for objekter som ikke finnes; de har ingen kurver.
        match c.sample_key(id) {
            Some(key) => lookup(&mut self.cache.lines, (self.view, id.0), vp, key, compute),
            None => &EMPTY_LINES,
        }
    }

    pub fn rings(&mut self, c: &Construction, id: ObjectId, expr: &Expr, vp: &Viewport) -> &Rings {
        let compute = || region::rings(expr, &c.env(), vp);
        match c.sample_key(id) {
            Some(key) => lookup(&mut self.cache.rings, (self.view, id.0), vp, key, compute),
            None => &EMPTY_RINGS,
        }
    }
}

static EMPTY_LINES: Lines = Vec::new();
static EMPTY_RINGS: Rings = Vec::new();

impl DrawCache {
    /// Cachen for visningen `view`, uten objekter som er borte.
    pub fn view(&mut self, c: &Construction, view: &str) -> ViewCache<'_> {
        let view = u8::from(view == "graphics2");
        self.lines.retain(|(_, id), _| c.get(ObjectId(*id)).is_some());
        self.rings.retain(|(_, id), _| c.get(ObjectId(*id)).is_some());
        ViewCache { cache: self, view }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.rings.clear();
    }
}

impl Session {
    /// Når symbolske utregninger utsettes under draing, glidere og animasjon. Uten regler følger
    /// alle svar med i hvert steg.
    pub fn set_defer_policy(&mut self, policy: Option<DeferPolicy>) {
        self.defer = policy;
    }

    /// Bevegelsen er sluppet: avslutt den, og regn ut det som er utsatt. Uten nummer avsluttes
    /// den som pågår. `true` hvis noe ble avsluttet.
    pub fn release_gesture(&mut self, gesture: Option<u64>) -> bool {
        let matches = self.gesture_number().is_some_and(|n| gesture.is_none_or(|g| g == n));
        if matches {
            self.end_gesture();
        }
        matches
    }
}

impl Session {
    /// Regn ut det som er utsatt mens bevegelsen fortsetter. Til animasjoner, som ikke slippes
    /// før de stoppes. `true` hvis noe ventet.
    pub fn refresh_pending(&mut self) -> bool {
        // Uten `construction_mut`, som ville avsluttet bevegelsen.
        self.surface.construction.refresh_pending()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::InputResult;

    fn input(s: &mut Session, text: &str) -> u64 {
        match s.eval_input(text) {
            InputResult::Ok { object } => object.id,
            other => panic!("{text}: {other:?}"),
        }
    }

    const VIEW: Viewport = Viewport {
        xmin: -6.0,
        xmax: 6.0,
        ymin: -4.0,
        ymax: 4.0,
        width_px: 600.0,
        height_px: 400.0,
    };

    /// Tegnelisten med cache må være lik den en fersk økt med samme innhold lager.
    fn same_as_fresh(s: &Session) {
        let mut fresh = Session::new();
        fresh.load_document(&s.to_document().expect("dokument")).expect("lasting");
        let cached = s.draw_list("graphics", &VIEW);
        let again = s.draw_list("graphics", &VIEW);
        assert_eq!(cached, again);
        assert_eq!(cached.items.len(), fresh.draw_list("graphics", &VIEW).items.len());
        assert_eq!(
            serde_json::to_string(&cached.items).expect("json"),
            serde_json::to_string(&fresh.draw_list("graphics", &VIEW).items).expect("json"),
        );
    }

    #[test]
    fn cached_curves_follow_their_inputs() {
        let mut s = Session::new();
        let a = input(&mut s, "a = 1");
        input(&mut s, "f(x) = a*x^2 - 1");
        input(&mut s, "g(x) = f(x) + 1");
        input(&mut s, "x^2 + y^2 = A1 + a");
        input(&mut s, "y < a*x");
        s.sheet_set("A1", "3").expect("celle");
        same_as_fresh(&s);
        assert!(s.set_slider(a, 2.0, None));
        same_as_fresh(&s);
        s.sheet_set("A1", "8").expect("celle");
        same_as_fresh(&s);
        assert!(s.undo());
        same_as_fresh(&s);
        assert!(s.undo());
        same_as_fresh(&s);
    }

    #[test]
    fn release_ends_only_the_named_gesture() {
        let mut s = Session::new();
        s.set_defer_policy(Some(DeferPolicy { budget: Duration::ZERO }));
        let a = input(&mut s, "a = 1");
        let g = input(&mut s, "g = Deriver(a*x^3 + 31*a*x; x)");
        let before = s.object(g).expect("objekt");
        assert!(s.set_slider(a, 2.0, Some(7)));
        let held = s.object(g).expect("objekt");
        assert!(held.pending);
        assert_eq!(held.exact_value, before.exact_value);
        assert!(!s.release_gesture(Some(8)));
        assert!(s.release_gesture(Some(7)));
        let after = s.object(g).expect("objekt");
        assert!(!after.pending);
        assert_ne!(after.exact_value, before.exact_value);
        assert!(s.undo());
        assert_eq!(s.object(g).expect("objekt"), before);
    }
}
