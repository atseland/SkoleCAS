//! Det klikkverktøyene har felles (verktøylinja, egne verktøy og 3D): valgene samles opp, nye
//! punkter opprettes først når verktøyet bygger, og samme valg tas ikke to ganger.

use std::ops::{Deref, DerefMut};

use crate::{Construction, GeoError, ObjectId};

/// Ett valg i en verktøyøkt: et objekt som finnes, eller et punkt som ikke er opprettet ennå.
pub(crate) trait Picked {
    /// Objektet valget peker på, når det finnes fra før.
    fn existing(&self) -> Option<ObjectId>;

    /// Gjelder valget fortsatt? Objekter kan være slettet eller angret siden klikket.
    fn alive(&self, c: &Construction) -> bool;

    /// Opprett det nye punktet.
    fn create(&self, c: &mut Construction) -> Result<ObjectId, GeoError>;

    /// Avstanden mellom to punkter som ikke er opprettet ennå.
    fn distance(&self, other: &Self) -> f64;

    /// Er det samme valg? To nye punkter er det når de ligger innenfor `tolerance`.
    fn same(&self, other: &Self, tolerance: f64) -> bool {
        match (self.existing(), other.existing()) {
            (Some(a), Some(b)) => a == b,
            (None, None) => self.distance(other) <= tolerance,
            _ => false,
        }
    }
}

/// Valgene så langt, i klikkrekkefølge.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Picks<P>(Vec<P>);

impl<P> Default for Picks<P> {
    fn default() -> Self {
        Picks(Vec::new())
    }
}

impl<P> Deref for Picks<P> {
    type Target = Vec<P>;

    fn deref(&self) -> &Vec<P> {
        &self.0
    }
}

impl<P> DerefMut for Picks<P> {
    fn deref_mut(&mut self) -> &mut Vec<P> {
        &mut self.0
    }
}

impl<P: Picked> Picks<P> {
    /// Eksisterende objekter som er valgt (til utheving).
    pub(crate) fn selected(&self) -> Vec<ObjectId> {
        self.iter().filter_map(P::existing).collect()
    }

    /// Er valget tatt før?
    pub(crate) fn repeats(&self, pick: &P, tolerance: f64) -> bool {
        self.iter().any(|p| p.same(pick, tolerance))
    }

    /// Start på nytt hvis noe av det valgte er borte. Gir da `true`.
    pub(crate) fn forget_deleted(&mut self, c: &Construction) -> bool {
        let stale = !self.iter().all(|p| p.alive(c));
        if stale {
            self.clear();
        }
        stale
    }

    /// Objektene valgene står for, med de nye punktene opprettet; disse legges også i `created`.
    pub(crate) fn create(
        &self,
        c: &mut Construction,
        created: &mut Vec<ObjectId>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        self.iter()
            .map(|pick| match pick.existing() {
                Some(id) => Ok(id),
                None => {
                    let id = pick.create(c)?;
                    created.push(id);
                    Ok(id)
                }
            })
            .collect()
    }
}
