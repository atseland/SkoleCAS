//! Objekttabellen i en tilstand, i to lag: konstruksjonens objekter, delt mellom en tilstand og
//! kopiene av den til en av dem skriver, og de midlertidige objektene i en kladd
//! ([`crate::inline`]) ved siden av. En kladd for skrevne argumenter koster dermed ikke mer jo
//! flere objekter konstruksjonen har.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::inline::is_temporary;
use crate::{GeoObject, ObjectId};

type Map = BTreeMap<ObjectId, Arc<GeoObject>>;

/// Objektene ordnet etter id. De midlertidige id-ene er større enn alle andre, så lagene leses
/// etter hverandre.
#[derive(Debug, Clone, Default)]
pub(crate) struct Objects {
    stored: Arc<Map>,
    temporary: Map,
}

impl Objects {
    fn layer(&self, id: ObjectId) -> &Map {
        if is_temporary(id) { &self.temporary } else { &self.stored }
    }

    /// Laget `id` hører til, til å skrive i. Det delte laget kopieres her når andre også holder det.
    fn layer_mut(&mut self, id: ObjectId) -> &mut Map {
        if is_temporary(id) { &mut self.temporary } else { Arc::make_mut(&mut self.stored) }
    }

    pub(crate) fn len(&self) -> usize {
        self.stored.len() + self.temporary.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn get(&self, id: &ObjectId) -> Option<&Arc<GeoObject>> {
        self.layer(*id).get(id)
    }

    pub(crate) fn get_mut(&mut self, id: &ObjectId) -> Option<&mut Arc<GeoObject>> {
        // Et oppslag som ikke finner noe, kopierer ingenting.
        if !self.contains_key(id) {
            return None;
        }
        self.layer_mut(*id).get_mut(id)
    }

    pub(crate) fn contains_key(&self, id: &ObjectId) -> bool {
        self.layer(*id).contains_key(id)
    }

    pub(crate) fn insert(&mut self, id: ObjectId, object: Arc<GeoObject>) {
        self.layer_mut(id).insert(id, object);
    }

    pub(crate) fn remove(&mut self, id: &ObjectId) -> Option<Arc<GeoObject>> {
        if !self.contains_key(id) {
            return None;
        }
        self.layer_mut(*id).remove(id)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&ObjectId, &Arc<GeoObject>)> {
        self.stored.iter().chain(&self.temporary)
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &ObjectId> {
        self.stored.keys().chain(self.temporary.keys())
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &Arc<GeoObject>> {
        self.stored.values().chain(self.temporary.values())
    }

    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut Arc<GeoObject>> {
        Arc::make_mut(&mut self.stored).values_mut().chain(self.temporary.values_mut())
    }

    /// De midlertidige objektene.
    pub(crate) fn temporaries(&self) -> impl Iterator<Item = (&ObjectId, &Arc<GeoObject>)> {
        self.temporary.iter()
    }

    /// Deler de to tabellen over konstruksjonens objekter?
    #[cfg(test)]
    pub(crate) fn shares_stored(&self, other: &Objects) -> bool {
        Arc::ptr_eq(&self.stored, &other.stored)
    }

    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        *self = Objects::default();
    }
}

impl FromIterator<(ObjectId, Arc<GeoObject>)> for Objects {
    fn from_iter<T: IntoIterator<Item = (ObjectId, Arc<GeoObject>)>>(items: T) -> Self {
        let (temporary, stored): (Map, Map) =
            items.into_iter().partition(|(id, _)| is_temporary(*id));
        Objects { stored: Arc::new(stored), temporary }
    }
}
