//! Hva en tegnet graf, kurve eller flate leser. Objektene deles bak `Arc`, så en uendret peker
//! betyr et uendret objekt; da trenger den som tegner ikke regne punktene ut på nytt.

use std::collections::BTreeSet;
use std::sync::Arc;

use skolecas_expr::Expr;
use skolecas_sheet::Sheet;

use crate::construction::GeoObject;
use crate::{Construction, ObjectId, ObjectKind};

/// Alt punktene til et samplet objekt bygger på. Like nøkler gir like punkter i samme utsnitt.
#[derive(Debug, Clone)]
pub struct SampleKey {
    objects: Vec<Arc<GeoObject>>,
    /// Arket, når noe leser en celle.
    sheet: Option<Arc<Sheet>>,
    degrees: bool,
}

impl PartialEq for SampleKey {
    fn eq(&self, other: &Self) -> bool {
        self.degrees == other.degrees
            && self.objects.len() == other.objects.len()
            && self.objects.iter().zip(&other.objects).all(|(a, b)| Arc::ptr_eq(a, b))
            && match (&self.sheet, &other.sheet) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
    }
}

fn symbols<'a>(expr: &'a Expr, out: &mut Vec<&'a str>) {
    match expr {
        Expr::Symbol(s) => out.push(s),
        Expr::Call { name, .. } => out.push(name),
        _ => {}
    }
    for child in expr.children() {
        symbols(child, out);
    }
}

impl Construction {
    /// Nøkkelen til punktene i et samplet objekt (graf, likning, ulikhet eller kurve).
    pub fn sample_key(&self, id: ObjectId) -> Option<SampleKey> {
        let state = &self.state;
        let mut key = SampleKey { objects: Vec::new(), sheet: None, degrees: state.degrees };
        let mut seen = BTreeSet::new();
        let mut stack = vec![id];
        state.objects.get(&id)?;
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(object) = state.objects.get(&id) else { continue };
            key.objects.push(Arc::clone(object));
            let mut names = Vec::new();
            if let Some(e) = object.effective_expr() {
                symbols(e, &mut names);
            }
            // Randen til en ulikhet tegnes ut fra definisjonen.
            if object.kind == ObjectKind::Inequality
                && let Some(e) = object.definition.expr()
            {
                symbols(e, &mut names);
            }
            for name in names {
                let found = state.names.get(name).or_else(|| {
                    let base = name.trim_end_matches('\'');
                    state.names.get(base)
                });
                match found {
                    Some(id) => stack.push(*id),
                    None if crate::sheet::cell_name(name).is_some() => {
                        key.sheet = Some(state.sheet.shared());
                    }
                    None => {}
                }
            }
        }
        Some(key)
    }
}
