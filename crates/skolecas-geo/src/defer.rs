//! Symbolske svar under draing og animasjon. Svarene huskes (se [`crate::memo`]), og under en
//! interaktiv bevegelse kan en utregning som ikke får plass i bildebudsjettet utsettes: objektet
//! beholder forrige svar, merkes som ventende og regnes ut når bevegelsen slippes, eller når
//! eieren ber om det underveis (en animasjon slippes ikke av seg selv).

use skolecas_expr::Message;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use skolecas_expr::Expr;

use crate::construction::{GeoObject, State};
use crate::symbolic::{self, StateLookup};
use crate::{Definition, ObjectId, memo};

/// Når symbolske utregninger utsettes under en bevegelse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeferPolicy {
    /// Tiden symbolske utregninger får bruke i ett steg.
    pub budget: Duration,
}

impl Default for DeferPolicy {
    fn default() -> Self {
        // Fire av bildets 16 ms; resten går til sampling, tegnelisten og grensesnittet.
        DeferPolicy { budget: Duration::from_millis(4) }
    }
}

/// Bokføringen. Den hører ikke til innholdet og sammenlignes ikke.
#[derive(Debug, Clone, Default)]
pub(crate) struct Deferral {
    /// Satt mens en interaktiv bevegelse pågår.
    pub active: Option<DeferPolicy>,
    /// Tiden symbolske utregninger har brukt i dette steget.
    pub spent: Duration,
    /// Hva svaret til hvert objekt sist kostet.
    costs: BTreeMap<ObjectId, Duration>,
    /// Objektene som viser et gammelt svar.
    pub pending: BTreeSet<ObjectId>,
}

impl Deferral {
    /// Bokføringen til en kladd: samme bevegelse og samme brukte tid, uten det som huskes om
    /// objektene.
    pub(crate) fn draft(&self) -> Deferral {
        Deferral { active: self.active, spent: self.spent, ..Deferral::default() }
    }
}

type Derived = Option<Result<Expr, Message>>;

/// Det nye svaret til objektet, eller `None` når det gamle skal stå til senere.
pub(crate) fn derive(state: &mut State, object: &GeoObject) -> Option<Derived> {
    let id = object.id;
    let Definition::Expression(expr) = &object.definition else { return Some(None) };
    let lookup = StateLookup(state);
    if !symbolic::contains(expr, &lookup) {
        return Some(None);
    }
    let key = memo::key(expr, &lookup, state.degrees);
    if let Some(known) = memo::get(&key) {
        state.deferred.pending.remove(&id);
        return Some(Some(known));
    }
    if let Some(policy) = state.deferred.active
        && object.derived.is_some()
        && let Some(cost) = state.deferred.costs.get(&id)
        && state.deferred.spent + *cost > policy.budget
    {
        state.deferred.pending.insert(id);
        return None;
    }
    let start = Instant::now();
    let derived = symbolic::derive(state, &object.definition);
    let cost = start.elapsed();
    if let Some(answer) = &derived {
        memo::put(key, answer, cost);
    }
    let book = &mut state.deferred;
    book.spent += cost;
    book.costs.insert(id, cost);
    book.pending.remove(&id);
    Some(derived)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::Construction;

    fn input(c: &mut Construction, text: &str) -> ObjectId {
        let expr = c.parse(text).expect("tolkes");
        c.input(expr).expect("legges inn")[0]
    }

    fn shown(c: &Construction, id: ObjectId) -> String {
        let o = c.get(id).expect("objektet");
        format!("{:?}", o.effective_expr())
    }

    /// Ingen budsjett: alt symbolsk utsettes etter første utregning.
    const NOTHING: DeferPolicy = DeferPolicy { budget: Duration::ZERO };

    #[test]
    fn deferred_answers_arrive_on_release() {
        let mut c = Construction::new();
        let a = input(&mut c, "a = 1");
        let g = input(&mut c, "g = Deriver(a*x^3 + 17*a*x; x)");
        let before = shown(&c, g);
        c.begin_gesture(Some(NOTHING));
        c.set_number(a, 2.0).expect("glider");
        assert!(c.is_pending(g));
        assert_eq!(shown(&c, g), before);
        c.end_group();
        assert!(!c.is_pending(g));
        let after = shown(&c, g);
        assert_ne!(after, before);
        assert!(c.undo());
        assert_eq!(shown(&c, g), before);
        assert!(c.redo());
        assert_eq!(shown(&c, g), after);
    }

    #[test]
    fn pending_answers_can_be_fetched_without_ending_the_gesture() {
        let mut c = Construction::new();
        let a = input(&mut c, "a = 1");
        let g = input(&mut c, "g = Deriver(a*x^3 + 29*a*x; x)");
        let before = shown(&c, g);
        c.begin_gesture(Some(NOTHING));
        c.set_number(a, 2.0).expect("glider");
        assert!(c.refresh_pending());
        assert!(!c.is_pending(g));
        let middle = shown(&c, g);
        assert_ne!(middle, before);
        // Bevegelsen pågår fortsatt, og neste steg utsettes igjen.
        c.set_number(a, 3.0).expect("glider");
        assert!(c.is_pending(g));
        c.end_group();
        assert_ne!(shown(&c, g), middle);
        assert!(c.undo());
        assert_eq!(shown(&c, g), before);
    }

    #[test]
    fn without_a_policy_answers_follow_every_step() {
        let mut c = Construction::new();
        let a = input(&mut c, "a = 1");
        let g = input(&mut c, "g = Deriver(a*x^3 + 19*a*x; x)");
        let before = shown(&c, g);
        c.begin_gesture(None);
        c.set_number(a, 2.0).expect("glider");
        assert!(!c.is_pending(g));
        assert_ne!(shown(&c, g), before);
        c.end_group();
    }

    #[test]
    fn undo_during_a_gesture_finishes_it_first() {
        let mut c = Construction::new();
        let a = input(&mut c, "a = 1");
        let g = input(&mut c, "g = Deriver(a*x^3 + 23*a*x; x)");
        let before = shown(&c, g);
        c.begin_gesture(Some(NOTHING));
        c.set_number(a, 3.0).expect("glider");
        assert!(c.undo());
        assert_eq!(shown(&c, g), before);
        assert!(c.redo());
        assert!(!c.is_pending(g));
        assert_ne!(shown(&c, g), before);
    }
}
