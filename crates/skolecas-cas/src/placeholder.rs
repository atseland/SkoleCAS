//! Midlertidige navn motoren bruker internt. De begynner med et kontrolltegn, så de ikke kan
//! kollidere med noe brukeren skriver, og står samlet her så de ikke kolliderer med hverandre.

/// Substitusjonsvariabelen i integrasjonen.
pub(crate) const SUBSTITUTE: &str = "\u{1}t";
/// `x − a` i et Taylorpolynom.
pub(crate) const SHIFTED: &str = "\u{2}u";
/// `y`, `y'` og `y''` i en omskrevet differensiallikning.
pub(crate) const Y: &str = "\u{2}y";
pub(crate) const P: &str = "\u{2}p";
pub(crate) const Q: &str = "\u{2}q";
/// Heltallsparameteren i en periodisk løsning før den får navn.
pub(crate) const PARAMETER: &str = "\u{4}n";

/// Verdi nummer `i` i en samtidig innsetting.
pub(crate) fn simultaneous(i: usize) -> String {
    format!("\u{1}s{i}")
}

/// Invers trigonometrisk funksjon nummer `i` mens et gradsvar forenkles.
pub(crate) fn inverse(i: usize) -> String {
    format!("\u{3}a{i}")
}

const POLYNOMIAL: &str = "\u{5}f";

/// Polynomdel nummer `i` i en funksjon som regnes ut numerisk.
pub(crate) fn polynomial(i: usize) -> String {
    format!("{POLYNOMIAL}{i}")
}

/// Nummeret når `name` er navnet på en polynomdel.
pub(crate) fn polynomial_index(name: &str) -> Option<usize> {
    name.strip_prefix(POLYNOMIAL)?.parse().ok()
}
