//! Gjennomgangene av avhengighetsgrafen: hva som bygger på hva, og i hvilken rekkefølge det må
//! regnes ut. Egne verktøy går i tillegg sin egen vei i `macros.rs`, som stanser ved inndataene.

use std::collections::{BTreeMap, BTreeSet};

use crate::ObjectId;
use crate::construction::State;

pub(crate) type Children = BTreeMap<ObjectId, Vec<ObjectId>>;

impl State {
    /// Objektene som bygger direkte på hvert objekt.
    pub(crate) fn children(&self) -> Children {
        let mut out = Children::new();
        for o in self.objects.values() {
            for p in &o.parents {
                out.entry(*p).or_default().push(o.id);
            }
        }
        out
    }

    /// `roots` og alt som avhenger av dem.
    pub(crate) fn closure(&self, roots: &[ObjectId]) -> BTreeSet<ObjectId> {
        reachable(&self.children(), roots)
    }

    /// Alle objekter med foreldre foran barn; ellers i opprettelsesrekkefølge.
    pub fn topological_order(&self) -> Vec<ObjectId> {
        self.sorted(&self.children(), &self.objects.keys().copied().collect())
    }

    /// Objektene i `set` i rekkefølgen fra [`State::topological_order`].
    pub(crate) fn ordered(&self, set: &BTreeSet<ObjectId>) -> Vec<ObjectId> {
        self.topological_order().into_iter().filter(|id| set.contains(id)).collect()
    }

    /// `roots` og alt som avhenger av dem, med foreldre foran barn. Ser bare på den delen av
    /// grafen som berøres, så et drag ikke sorterer hele konstruksjonen.
    pub(crate) fn affected(&self, roots: &[ObjectId]) -> Vec<ObjectId> {
        let children = self.children();
        let set = reachable(&children, roots);
        self.sorted(&children, &set)
    }

    /// Legg til `id` og det `id` bygger på i `out`, med foreldre foran barn og `id` sist. Det som
    /// står i `seen`, er tatt med før.
    pub(crate) fn lineage(
        &self,
        id: ObjectId,
        seen: &mut BTreeSet<ObjectId>,
        out: &mut Vec<ObjectId>,
    ) {
        // Egen stakk, så lange kjeder ikke gir dyp rekursjon.
        let mut stack = vec![(id, false)];
        while let Some((id, expanded)) = stack.pop() {
            if expanded {
                out.push(id);
                continue;
            }
            if !seen.insert(id) {
                continue;
            }
            stack.push((id, true));
            if let Some(object) = self.objects.get(&id) {
                stack.extend(object.parents().iter().rev().map(|p| (*p, false)));
            }
        }
    }

    /// Objektene i `set` med foreldre foran barn, ellers etter id. Foreldre utenfor `set` teller
    /// ikke.
    fn sorted(&self, children: &Children, set: &BTreeSet<ObjectId>) -> Vec<ObjectId> {
        let mut waiting: BTreeMap<ObjectId, usize> = set
            .iter()
            .map(|id| {
                let parents =
                    self.objects.get(id).map(|o| o.parents.as_slice()).unwrap_or_default();
                (*id, parents.iter().filter(|p| set.contains(p)).count())
            })
            .collect();
        let mut ready: BTreeSet<ObjectId> =
            waiting.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id).collect();
        let mut order = Vec::with_capacity(set.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            for child in children.get(&id).into_iter().flatten() {
                if let Some(n) = waiting.get_mut(child) {
                    *n -= 1;
                    if *n == 0 {
                        ready.insert(*child);
                    }
                }
            }
        }
        debug_assert_eq!(order.len(), set.len(), "avhengighetsgrafen har en sykel");
        order
    }
}

fn reachable(children: &Children, roots: &[ObjectId]) -> BTreeSet<ObjectId> {
    let mut seen = BTreeSet::new();
    let mut stack = roots.to_vec();
    while let Some(id) = stack.pop() {
        if seen.insert(id) {
            stack.extend(children.get(&id).into_iter().flatten());
        }
    }
    seen
}
