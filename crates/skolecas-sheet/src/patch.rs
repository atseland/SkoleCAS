//! Forskjellen mellom to utgaver av et ark. Angreloggen i appen lagrer disse i stedet for hele ark:
//! bare cellene som er endret tas vare på, og for celler der bare verdien er ny, bare verdien.

use std::sync::Arc;

use skolecas_expr::ParseContext;

use crate::refs::CellRef;
use crate::sheet::{Cell, Content, Sheet, Value};

/// Det som må endres i et ark for å få et annet. Se [`Sheet::patch_to`] og [`Sheet::apply_patch`].
#[derive(Debug, Clone, Default)]
pub struct SheetPatch {
    /// Navnene formlene tolkes med, når de er ulike.
    context: Option<Arc<ParseContext>>,
    /// Celler med samme innhold og ny verdi.
    values: Vec<(CellRef, Value)>,
    /// Celler som får nytt innhold, eller fjernes (`None`).
    cells: Vec<(CellRef, Option<Box<Cell>>)>,
}

impl SheetPatch {
    pub fn is_empty(&self) -> bool {
        self.context.is_none() && self.values.is_empty() && self.cells.is_empty()
    }
}

/// Samme råtekst, format og tolkning; bare verdien kan være ulik.
fn same_source(a: &Cell, b: &Cell) -> bool {
    a.format == b.format
        && Arc::ptr_eq(&a.input, &b.input)
        && match (&a.content, &b.content) {
            (Content::Formula(x), Content::Formula(y)) => Arc::ptr_eq(x, y),
            (x, y) => x == y,
        }
}

impl Sheet {
    /// Lappen som gjør dette arket om til `target`.
    pub fn patch_to(&self, target: &Sheet) -> SheetPatch {
        let mut patch = SheetPatch::default();
        if !Arc::ptr_eq(&self.context, &target.context) {
            patch.context = Some(Arc::clone(&target.context));
        }
        // Begge er sortert etter celle.
        let mut from = self.cells.iter().peekable();
        let mut to = target.cells.iter().peekable();
        loop {
            match (from.peek(), to.peek()) {
                (None, None) => break,
                (Some((a, _)), other) if other.is_none_or(|(b, _)| *a < b) => {
                    patch.cells.push((**a, None));
                    from.next();
                }
                (other, Some((b, y))) if other.is_none_or(|(a, _)| *b < a) => {
                    patch.cells.push((**b, Some(Box::new((*y).clone()))));
                    to.next();
                }
                _ => {
                    let (Some((c, x)), Some((_, y))) = (from.next(), to.next()) else { break };
                    if !same_source(x, y) {
                        patch.cells.push((*c, Some(Box::new(y.clone()))));
                    } else if x.value != y.value {
                        patch.values.push((*c, y.value.clone()));
                    }
                }
            }
        }
        patch.values.shrink_to_fit();
        patch.cells.shrink_to_fit();
        patch
    }

    /// Bruk lappen. Verdiene settes slik de er lagret; ingenting regnes om. Gir lappen tilbake.
    pub fn apply_patch(&mut self, patch: SheetPatch) -> SheetPatch {
        let mut back = SheetPatch {
            context: patch.context.map(|c| std::mem::replace(&mut self.context, c)),
            values: Vec::with_capacity(patch.values.len()),
            cells: Vec::with_capacity(patch.cells.len()),
        };
        for (c, value) in patch.values {
            if let Some(cell) = self.cells.get_mut(&c) {
                back.values.push((c, std::mem::replace(&mut cell.value, value)));
            }
        }
        for (c, new) in patch.cells {
            self.unlink(c);
            let old = self.cells.remove(&c).map(Box::new);
            if let Some(new) = new {
                self.cells.insert(c, *new);
                self.link(c);
            }
            back.cells.push((c, old));
        }
        back
    }
}

#[cfg(test)]
mod tests {
    use skolecas_expr::EmptyEnv;

    use super::*;

    fn at(s: &str) -> CellRef {
        s.parse().expect("celle")
    }

    fn sheet() -> Sheet {
        let mut s = Sheet::new();
        for (c, text) in [("A1", "2"), ("B1", "=A1*3"), ("C1", "=Sum(A1:B1)"), ("D1", "hei")] {
            s.set(at(c), text, &EmptyEnv);
        }
        s
    }

    fn same(a: &Sheet, b: &Sheet) {
        assert!(a.same_content(b));
        for c in a.cells() {
            assert_eq!(a.value(c), b.value(c), "{c}");
        }
    }

    #[test]
    fn patches_go_back_and_forth() {
        let before = sheet();
        let mut after = before.clone();
        after.set(at("A1"), "5", &EmptyEnv);
        after.set(at("D1"), "", &EmptyEnv);
        after.set(at("E1"), "=C1+1", &EmptyEnv);
        after.set(at("B1"), "=A1*4", &EmptyEnv);
        let mut current = after.clone();
        let forward = current.apply_patch(after.patch_to(&before));
        same(&current, &before);
        // Grafen følger med: en endring regner om som i originalen.
        let mut check = current.clone();
        check.set(at("A1"), "10", &EmptyEnv);
        assert_eq!(check.value(at("C1")), &Value::Number(40.0));
        assert_eq!(check.value(at("E1")), &Value::Empty);
        current.apply_patch(forward);
        same(&current, &after);
        current.set(at("A1"), "1", &EmptyEnv);
        assert_eq!(current.value(at("E1")), &Value::Number(6.0));
    }

    #[test]
    fn only_new_values_are_stored_as_values() {
        let before = sheet();
        let mut after = before.clone();
        after.set(at("A1"), "7", &EmptyEnv);
        let patch = after.patch_to(&before);
        assert_eq!(patch.cells.len(), 1);
        assert_eq!(patch.values.len(), 2);
        assert!(after.patch_to(&after.clone()).is_empty());
    }
}
