//! Symbolsk motor: eksakt regning, forenkling, løsning, derivasjon og integrasjon.
//!
//! Foreløpig bare et skall; [`simplify`] gir uttrykket uendret tilbake.

use skolecas_expr::Expr;

/// Feil fra den symbolske motoren.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CasError {
    #[error("Operasjonen er ikke støttet ennå.")]
    Unsupported,
}

/// Forenkle et uttrykk. Ikke implementert ennå.
pub fn simplify(expr: &Expr) -> Expr {
    expr.clone()
}

/// Deriver `expr` med hensyn på `var`. Ikke implementert ennå.
pub fn differentiate(_expr: &Expr, _var: &str) -> Result<Expr, CasError> {
    Err(CasError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplify_is_identity_for_now() {
        let e = skolecas_expr::parse("x + x").unwrap();
        assert_eq!(simplify(&e), e);
    }

    #[test]
    fn differentiate_is_unsupported_for_now() {
        let e = skolecas_expr::parse("x^2").unwrap();
        assert_eq!(differentiate(&e, "x"), Err(CasError::Unsupported));
    }
}
