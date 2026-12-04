//! Tilstandsmaskinen klikkverktøyene deler (verktøylinja, egne verktøy og 3D): valgene samles
//! opp, samme valg tas ikke to ganger, nye punkter opprettes først når verktøyet bygger, og alt
//! det lager blir ett angresteg. En [`Session`] er et verktøy i bruk; hvert verktøy svarer gjennom
//! [`Rules`], og verktøyene i planet deler dessuten klikkgangen ([`crate::tools::PlaneRules`]).

use std::ops::{Deref, DerefMut};

use skolecas_expr::Expr;

use crate::{Construction, GeoError, ObjectId, ToolOutcome};

/// Ett valg i en verktøyøkt: et objekt som finnes, eller et punkt som ikke er opprettet ennå.
pub trait Picked {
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
pub struct Picks<P>(Vec<P>);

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

/// Det et klikkverktøy selv bestemmer.
pub trait Rules {
    type Pick: Picked;
    /// Det byggingen trenger fra det siste klikket.
    type At: Copy;

    /// Kan verktøyet ta flere valg etter disse?
    fn wants_more(&self, picks: &[Self::Pick]) -> bool;

    /// Trenger verktøyet en verdi når valgene er gjort?
    fn needs_value(&self) -> bool {
        false
    }

    /// Kan verdien brukes? Spørres før en oppgitt verdi tas imot.
    fn check_value(&self, _c: &Construction, _value: &Expr) -> Result<(), GeoError> {
        Ok(())
    }

    /// Det byggingen trenger når det siste som kom, var verdien.
    fn at_value(&self, picks: &[Self::Pick]) -> Self::At;

    /// Opprett det verktøyet lager. Kalles som ett angresteg.
    fn build(
        &self,
        c: &mut Construction,
        clicks: &Clicks<Self::Pick>,
        at: Self::At,
    ) -> Result<Vec<ObjectId>, GeoError>;
}

/// En pågående verktøybruk: valgene og verdien så langt.
#[derive(Debug, Clone, PartialEq)]
pub struct Clicks<P> {
    pub(crate) picks: Picks<P>,
    pub(crate) value: Option<Expr>,
    /// Er rekken av valg avsluttet selv om verktøyet kunne tatt flere?
    closed: bool,
}

impl<P> Default for Clicks<P> {
    fn default() -> Self {
        Clicks { picks: Picks::default(), value: None, closed: false }
    }
}

impl<P: Picked> Clicks<P> {
    /// Start på nytt.
    pub(crate) fn reset(&mut self) {
        *self = Clicks::default();
    }

    /// Glem valgene hvis noe av det valgte er borte. En oppgitt verdi beholdes.
    pub(crate) fn forget_deleted(&mut self, c: &Construction) {
        if self.picks.forget_deleted(c) {
            self.closed = false;
        }
    }

    fn open(&self, rules: &impl Rules<Pick = P>) -> bool {
        !self.closed && rules.wants_more(&self.picks)
    }

    /// Er valgene gjort, så bare verdien mangler?
    pub(crate) fn awaiting_value(&self, rules: &impl Rules<Pick = P>) -> bool {
        rules.needs_value() && !self.picks.is_empty() && !self.open(rules)
    }

    /// Ta imot et valg. Nye punkter regnes som samme valg innenfor `tolerance`.
    pub(crate) fn accept<R: Rules<Pick = P>>(
        &mut self,
        c: &mut Construction,
        rules: &R,
        pick: P,
        tolerance: f64,
        at: R::At,
    ) -> Result<ToolOutcome, GeoError> {
        if self.picks.repeats(&pick, tolerance) {
            return Ok(ToolOutcome::Ignored);
        }
        self.picks.push(pick);
        if self.open(rules) {
            return Ok(ToolOutcome::Pending);
        }
        self.complete(c, rules, at)
    }

    /// Avslutt rekken av valg (et klikk på det første hjørnet).
    pub(crate) fn close<R: Rules<Pick = P>>(
        &mut self,
        c: &mut Construction,
        rules: &R,
        at: R::At,
    ) -> Result<ToolOutcome, GeoError> {
        self.closed = true;
        self.complete(c, rules, at)
    }

    fn complete<R: Rules<Pick = P>>(
        &mut self,
        c: &mut Construction,
        rules: &R,
        at: R::At,
    ) -> Result<ToolOutcome, GeoError> {
        if rules.needs_value() && self.value.is_none() {
            return Ok(ToolOutcome::NeedsValue);
        }
        self.finish(c, rules, at)
    }

    /// Bygg resultatet. Går det galt, kan et verktøy med verdi få en ny; ellers startes det på
    /// nytt.
    pub(crate) fn finish<R: Rules<Pick = P>>(
        &mut self,
        c: &mut Construction,
        rules: &R,
        at: R::At,
    ) -> Result<ToolOutcome, GeoError> {
        let result = c.transaction(|c| rules.build(c, self, at));
        if result.is_err() && rules.needs_value() {
            self.value = None;
        } else {
            self.reset();
        }
        result.map(ToolOutcome::Created)
    }
}

/// Et klikkverktøy i bruk: reglene og klikkene så langt.
#[derive(Debug, Clone, PartialEq)]
pub struct Session<R: Rules> {
    pub(crate) rules: R,
    pub(crate) clicks: Clicks<R::Pick>,
}

impl<R: Rules> Session<R> {
    pub(crate) fn start(rules: R) -> Self {
        Session { rules, clicks: Clicks::default() }
    }

    /// Antall registrerte valg.
    pub fn pick_count(&self) -> usize {
        self.clicks.picks.len()
    }

    /// Eksisterende objekter som er valgt så langt (til utheving).
    pub fn selected(&self) -> Vec<ObjectId> {
        self.clicks.picks.selected()
    }

    /// Avbryt og start verktøyet på nytt.
    pub fn reset(&mut self) {
        self.clicks.reset();
    }

    /// Venter verktøyet på [`Self::provide_value`]?
    pub fn awaiting_value(&self) -> bool {
        self.clicks.awaiting_value(&self.rules)
    }

    /// Fullfør et verktøy som har svart [`ToolOutcome::NeedsValue`]. Ved feil beholdes klikkene.
    pub fn provide_value(
        &mut self,
        c: &mut Construction,
        value: Expr,
    ) -> Result<ToolOutcome, GeoError> {
        self.clicks.forget_deleted(c);
        if !self.awaiting_value() {
            return Err(GeoError::NoPendingValue);
        }
        self.rules.check_value(c, &value)?;
        let at = self.rules.at_value(&self.clicks.picks);
        self.clicks.value = Some(value);
        self.clicks.finish(c, &self.rules, at)
    }
}
