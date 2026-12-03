//! Koblingspunktet mot den symbolske motoren (`skolecas-cas`).

use std::collections::BTreeMap;

use skolecas_expr::Expr;

use crate::CasMode;

/// En brukerdefinisjon: parametre (for funksjoner) og høyreside.
#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub params: Option<Vec<String>>,
    pub value: Expr,
}

/// Definisjonene i dokumentet, etter navn.
pub type Definitions = BTreeMap<String, Definition>;

/// Symbolsk motor (`skolecas-cas`).
pub trait Cas: Send {
    /// Eksakt forenklet form, eller `None` når motoren ikke kan forenkle uttrykket.
    fn simplify(&self, expr: &Expr) -> Option<Expr>;

    /// Utfør operasjonen til en CAS-rad. `None` betyr at operasjonen ikke støttes; `Err` er en
    /// feilmelding til brukeren. `Numeric` regnes ut av `Session` selv og kommer aldri hit.
    fn eval_command(
        &self,
        mode: CasMode,
        expr: &Expr,
        definitions: &Definitions,
    ) -> Option<Result<Expr, String>>;
}

/// Ingen symbolsk motor.
pub struct NoCas;

impl Cas for NoCas {
    fn simplify(&self, _expr: &Expr) -> Option<Expr> {
        None
    }

    fn eval_command(
        &self,
        _mode: CasMode,
        _expr: &Expr,
        _definitions: &Definitions,
    ) -> Option<Result<Expr, String>> {
        None
    }
}

/// Motorene en økt får utenfra.
pub struct Engines {
    pub cas: Box<dyn Cas>,
}

impl Default for Engines {
    fn default() -> Self {
        Engines { cas: Box::new(NoCas) }
    }
}
