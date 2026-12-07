//! Rekursive følger i CAS-radene: hvilke rader som definerer en følge, og hvordan definisjonen
//! samles fra flere rader. Skrivemåtene står i `skolecas_expr::sequence`; leddene regnes ut av
//! `skolecas_geo::symbolic`.

use skolecas_expr::sequence::{self, SequenceParts};
use skolecas_expr::{Expr, Piece};
use skolecas_geo::symbolic::Sequence;

use crate::CasMode;
use crate::cas_engine::{self, Definition, Definitions};

/// Hva en rad gjør med en følge.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Row {
    /// `a(n) := formel`, med eller uten startverdier og `n >= k` etter komma.
    Formula {
        name: String,
        param: String,
        formula: Expr,
        /// Skrevet med komma: radens startverdier erstatter alle tidligere.
        listed: bool,
        starts: Vec<(i64, Expr)>,
        from: Option<i64>,
    },
    /// `a(1) := 2`.
    Start { name: String, index: i64, value: Expr },
}

impl Row {
    pub(crate) fn name(&self) -> &str {
        match self {
            Row::Formula { name, .. } | Row::Start { name, .. } => name,
        }
    }

    /// Raden slik den vises og gis videre til senere rader: formelen alene, eller startverdien.
    pub(crate) fn echo(&self) -> Expr {
        match self {
            Row::Formula { name, param, formula, .. } => {
                Expr::assign(name.clone(), Some(vec![param.clone()]), formula.clone())
            }
            Row::Start { name, index, value } => {
                Expr::equation(Expr::call(name.clone(), vec![Expr::int(*index)]), value.clone())
            }
        }
    }
}

fn calls(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Call { name: n, .. } if n == name)
        || expr.children().into_iter().any(|c| calls(c, name))
}

/// Er raden en del av en følgedefinisjon? Knappene som utfører en kommando definerer ingenting.
pub(crate) fn classify(text: &str, mode: CasMode, expr: &Expr) -> Option<Row> {
    if cas_engine::command_of(mode).is_some() {
        return None;
    }
    if let Some(parts) = sequence::parts(expr) {
        let SequenceParts { name, param, formula, .. } = parts;
        let (starts, from) = sequence::tail(&parts);
        return Some(Row::Formula {
            name: name.to_owned(),
            param: param.to_owned(),
            formula: formula.clone(),
            listed: true,
            starts: starts.into_iter().map(|(i, v)| (i, v.clone())).collect(),
            from: from.first().copied(),
        });
    }
    match expr {
        Expr::Assign { name, params: Some(params), pieces } if matches!(pieces.as_slice(), [Piece { value, condition: None }] if calls(value, name)) =>
        {
            let [param] = params.as_slice() else { return None };
            let formula = pieces[0].value.clone();
            Some(Row::Formula {
                name: name.clone(),
                param: param.clone(),
                formula,
                listed: false,
                starts: Vec::new(),
                from: None,
            })
        }
        other if text.contains(":=") => {
            let (name, index, value) = sequence::start_value(other)?;
            Some(Row::Start { name: name.to_owned(), index, value: value.clone() })
        }
        _ => None,
    }
}

/// Legg raden til definisjonen av følgen. Feilen er hva eleven får se på raden.
pub(crate) fn define(
    row: &Row,
    definitions: &mut Definitions,
) -> Result<(), skolecas_expr::Message> {
    let name = row.name();
    let existing = definitions.remove(name).and_then(|d| d.sequence);
    let mut sequence = existing.unwrap_or_default();
    match row {
        Row::Formula { param, formula, listed, starts, from, .. } => {
            if *listed {
                sequence = Sequence::default();
            }
            sequence.starts.extend(starts.iter().cloned());
            sequence.from = *from;
            sequence.formula = Some((param.clone(), formula.clone()));
            if *listed {
                // Alt står i raden, så mangler og feil kan sies med en gang.
                sequence.check(name)?;
            }
        }
        Row::Start { index, value, .. } => {
            sequence.starts.insert(*index, value.clone());
        }
    }
    definitions.insert(name.to_owned(), Definition::sequence(sequence));
    Ok(())
}
