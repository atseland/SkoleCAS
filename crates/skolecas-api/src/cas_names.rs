//! Navnene grafikken viser, står også i raden som lager objektet.
//!
//! Et objekt får et automatisk navn når en rad uten navn viser det (`(1, 2)` blir `A`, `x^2` blir
//! `g`, `Skjæring(c, l)` blir `C` og `D`). Har objektet en synlig navnelapp i grafikken, må eleven
//! se navnet i raden for å kunne bruke det i andre rader. Raden svarer da som en definisjon,
//! `→ A = (1, 2)`, og `defines` sier navnet. Inndataen skrives ikke om.
//!
//! Objekter uten navnelapp (likninger av kjeglesnitt, linjer, vektorer, mangekanter, ulikheter)
//! trenger ingen endring. Navnelappen er `style.label_visible` på objektet, så hva som får navn i
//! raden, følger det grafikken faktisk viser.

use skolecas_expr::{Expr, to_latex, to_text};
use skolecas_geo::{Construction, GeoObject, ObjectKind};

use crate::cas_rows::{Row, companions};
use crate::{ResultLine, ResultSign, ValueDto, labels, result};

/// Hva raden skal svare med for å vise navnene.
pub(crate) struct Naming<'a> {
    /// Navnet raden definerer i inndataen (`A := (1, 2)`), hvis den gjør det.
    pub defined: Option<&'a str>,
    /// Svaret er verdien til objektet raden viser. Det er ikke svaret på `Nullpunkt(f)` og
    /// `Ekstremalpunkt(f)`: de svarer med løsningene, og punktene i grafikken kommer i tillegg.
    pub answers_object: bool,
}

/// Skriv navnene til objektene raden viser, inn i svaret. `lines` og `output` er svaret slik det
/// står; `Some(navn)` er navnet raden da definerer (`defines`), og `None` når raden ikke har noe
/// objekt med navnelapp som mangler i raden.
pub(crate) fn name_answer(
    c: &Construction,
    rows: &[Row],
    saved: &Row,
    naming: &Naming,
    lines: &mut Vec<ResultLine>,
    output: &mut Option<ValueDto>,
) -> Option<String> {
    let main = saved.object(c)?;
    let named: Vec<&GeoObject> = std::iter::once(main.id)
        .chain(companions(c, rows, main.id))
        .filter_map(|id| c.get(id))
        .filter(|o| o.style.visible && o.style.label_visible)
        .filter(|o| Some(o.name.as_str()) != naming.defined)
        .collect();
    if named.is_empty() {
        return None;
    }
    let main_named = named[0].id == main.id;
    let mut others = &named[..];
    if main_named && naming.answers_object {
        // Svaret er objektet: det står som `A = (1, 2)`, og tallformen under står som den er.
        others = &named[1..];
        let line = match lines.first_mut() {
            Some(first) => {
                first.value = prefixed(c, main, &first.value);
                if first.sign == ResultSign::Equals {
                    first.sign = ResultSign::Gives;
                }
                first.clone()
            }
            None => {
                let line = result::line(ResultSign::Gives, object_value(c, main));
                lines.push(line.clone());
                line
            }
        };
        *output = Some(line.value);
    }
    // Resten er svaret på noe annet (`Nullpunkt(f)`) eller en løsning til (`Skjæring(c, l)` har to
    // punkter): navnene og verdiene kommer som egne linjer.
    for o in others {
        lines.push(result::line(ResultSign::Gives, object_value(c, o)));
    }
    main_named.then(|| main.name.clone())
}

/// `value` med navnet foran, slik en definisjon står: `A = (1, 2)`, `g(x) = x^2` og for en likning
/// `p: x + y + z = 3`.
fn prefixed(c: &Construction, o: &GeoObject, value: &ValueDto) -> ValueDto {
    let (text, latex) = match o.kind {
        ObjectKind::Function => {
            let params = match c.definition_expr(o.id) {
                Ok(Expr::Assign { params: Some(params), .. }) => params,
                _ => vec!["x".to_owned()],
            };
            // En delt forskrift svarer med `(x) := …` uten navn: navnet settes foran.
            let unnamed = format!("({}) :=", params.join(", "));
            let call = Expr::call(o.name.clone(), params.into_iter().map(Expr::symbol).collect());
            if value.text.starts_with(&unnamed) {
                let name = to_latex(&Expr::symbol(o.name.clone()));
                (o.name.clone(), name)
            } else {
                (format!("{} = ", to_text(&call)), format!("{} = ", to_latex(&call)))
            }
        }
        ObjectKind::Plane | ObjectKind::Sphere | ObjectKind::Surface
            if value.text.contains('=') =>
        {
            let name = to_latex(&Expr::symbol(o.name.clone()));
            (format!("{}: ", o.name), format!("{name}: "))
        }
        _ => {
            let name = to_latex(&Expr::symbol(o.name.clone()));
            (format!("{} = ", o.name), format!("{name} = "))
        }
    };
    ValueDto { text: format!("{text}{}", value.text), latex: format!("{latex}{}", value.latex) }
}

/// Objektet slik navnelappen viser det: `A = (1, 2)`.
fn object_value(c: &Construction, o: &GeoObject) -> ValueDto {
    let text = labels::with_value(c, o);
    let latex = skolecas_expr::parse(&text).map_or_else(|_| text.clone(), |e| to_latex(&e));
    ValueDto { text, latex }
}
