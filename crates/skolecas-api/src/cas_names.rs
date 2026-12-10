//! Navnene grafikken viser, står også i raden som lager objektet.
//!
//! Et objekt får et automatisk navn når en rad uten navn viser det (`(1, 2)` blir `A`, `x^2` blir
//! `f`, `Skjæring(c, l)` blir `C` og `D`). Har objektet en synlig navnelapp i grafikken, må eleven
//! se navnet i raden for å kunne bruke det i andre rader. Raden svarer da som en definisjon,
//! `→ A = (1, 2)`, og `defines` sier navnet. Inndataen skrives ikke om.
//!
//! Objekter uten navnelapp (likninger av kjeglesnitt, linjer, vektorer, mangekanter, ulikheter)
//! trenger ingen endring. Navnelappen er `style.label_visible` på objektet, så hva som får navn i
//! raden, følger det grafikken faktisk viser.
//!
//! Navnene legges på **etter** at radene er husket ([`name_rows`], kalt av `Session::rows_of`), ikke
//! i utregningen: punktene en CAS-kommando tegner (`Nullpunkt(f)`) følger visningen, og den endrer
//! ikke revisjonen radene huskes på. Utregningen er den samme som før og husker bare det som er
//! sant for inndataen.

use skolecas_doc::AnswerForm;
use skolecas_expr::{BinaryOp, Expr, to_latex, to_text};
use skolecas_geo::{Construction, GeoObject, ObjectId, ObjectKind};

use crate::cas_engine::SymbolicCas;
use crate::cas_rows::{Row, companions, follows_text};
use crate::{CasRowDto, ResultLine, ResultSign, ValueDto, labels, object, result};

/// Skriv navnene til objektene hver rad viser, inn i svarene. `dtos` er radene slik utregningen
/// husket dem, én per rad i `rows`.
pub(crate) fn name_rows(
    dtos: &mut [CasRowDto],
    rows: &[Row],
    c: &Construction,
    cas: &SymbolicCas,
    form: AnswerForm,
) {
    for (index, dto) in dtos.iter_mut().enumerate() {
        if dto.error.is_some() {
            continue;
        }
        let Some(main) = rows.get(index).and_then(|r| r.object(c)) else { continue };
        let named: Vec<&GeoObject> = std::iter::once(main.id)
            .chain(own_companions(c, rows, index))
            .filter_map(|id| c.get(id))
            .filter(|o| o.style.visible && o.style.label_visible && o.value.is_defined())
            .filter(|o| Some(o.name.as_str()) != dto.defines.as_deref())
            .collect();
        // Står objektet igjen etter en omskriving grafikken avviste, sier ikke raden noe om det.
        if named.is_empty() || !follows_text(c, rows, index + 1) {
            continue;
        }
        let decimal_first = (form == AnswerForm::Decimal) != rows[index].flipped;
        name_row(dto, c, cas, main, &named, decimal_first);
    }
}

fn name_row(
    dto: &mut CasRowDto,
    c: &Construction,
    cas: &SymbolicCas,
    main: &GeoObject,
    named: &[&GeoObject],
    decimal_first: bool,
) {
    let mut others = named;
    // Løsningene svaret sier eksakt (`x = -sqrt(2) ∨ x = sqrt(2)`): punktene på aksen får dem.
    let roots = dto.result.first().map(|l| exact_roots(&l.value.text)).unwrap_or_default();
    // Svaret er objektet når det har formen til objektet: `(1, 2)` for et punkt, en funksjon for
    // en funksjon. `Nullpunkt(f)` svarer med løsningene av likningen, så punktene står under.
    let answers = named[0].id == main.id
        && match dto.result.first() {
            Some(first) => answers_value(main, &first.value.text),
            None => true,
        };
    if answers {
        others = &named[1..];
        let line = match dto.result.first_mut() {
            Some(first) => {
                first.value = prefixed(c, main, &first.value);
                if first.sign == ResultSign::Equals {
                    first.sign = ResultSign::Gives;
                }
                first.clone()
            }
            None => {
                let line = result::line(ResultSign::Gives, object_value(c, main));
                dto.result.push(line.clone());
                line
            }
        };
        dto.output = Some(line.value);
    }
    // Resten er svaret på noe annet, eller en løsning til (`Skjæring(c, l)` har to punkter): navnet
    // og verdien kommer som egne linjer, eksakt når det finnes og ellers med ≈ som andre svar.
    for o in others {
        let exact = (!decimal_first).then(|| exact_point(o, &roots)).flatten();
        let mut lines = object_lines(c, cas, o, decimal_first);
        if let Some(value) = exact {
            let text = prefixed(c, o, &value);
            // Er den eksakte formen den samme som den avrundede, står bare den.
            lines.retain(|l| l.value.text != text.text);
            lines.insert(0, result::line(ResultSign::Gives, text));
        }
        dto.result.extend(lines);
    }
    dto.defines = dto.defines.take().or_else(|| Some(named[0].name.clone()));
}

/// Høyresidene i `x = r1 ∨ x = r2 ∨ …`; tomt for alt annet.
fn exact_roots(text: &str) -> Vec<Expr> {
    fn collect(e: &Expr, out: &mut Vec<Expr>) -> bool {
        match e {
            Expr::Binary { op: BinaryOp::Or, lhs, rhs } => collect(lhs, out) && collect(rhs, out),
            Expr::Equation { lhs, rhs } if matches!(&**lhs, Expr::Symbol(n) if n == "x") => {
                out.push((**rhs).clone());
                true
            }
            _ => false,
        }
    }
    let mut out = Vec::new();
    match skolecas_expr::parse(text) {
        Ok(e) if collect(&e, &mut out) => out,
        _ => Vec::new(),
    }
}

/// Punktet `(r, 0)` på aksen der `r` er løsningen som er punktets x-verdi.
fn exact_point(o: &GeoObject, roots: &[Expr]) -> Option<ValueDto> {
    let p = o.value.as_point()?;
    if o.kind != ObjectKind::Point || p.y.abs() > 1e-9 {
        return None;
    }
    let root = roots.iter().find(|r| {
        skolecas_expr::eval_f64(r, &skolecas_expr::EmptyEnv)
            .is_ok_and(|v| (v - p.x).abs() <= 1e-9 * (1.0 + p.x.abs()))
    })?;
    let point = Expr::Tuple(vec![root.clone(), Expr::int(0)]);
    Some(ValueDto { text: to_text(&point), latex: to_latex(&point) })
}

/// Objektene raden selv lager i tillegg til hovedobjektet. Lager to rader samme kall
/// (`Nullpunkt(f)` to ganger), regner `companions` begge settene med til begge radene; punktet
/// hører til raden med det siste hovedobjektet foran seg.
fn own_companions(c: &Construction, rows: &[Row], index: usize) -> Vec<ObjectId> {
    let Some(main) = rows[index].graphics.filter(|id| c.get(*id).is_some()) else {
        return Vec::new();
    };
    let mine = companions(c, rows, main);
    if mine.is_empty() {
        return mine;
    }
    let others: Vec<(ObjectId, Vec<ObjectId>)> = rows
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .filter_map(|(_, r)| r.graphics.filter(|id| c.get(*id).is_some()))
        .map(|other| (other, companions(c, rows, other)))
        .collect();
    mine.into_iter()
        .filter(|o| {
            let claimed_by: Vec<ObjectId> =
                others.iter().filter(|(_, theirs)| theirs.contains(o)).map(|(m, _)| *m).collect();
            claimed_by.is_empty()
                || (main < *o && claimed_by.iter().all(|m| !(main < *m && *m < *o)))
        })
        .collect()
}

/// Har svaret `text` formen til verdien av `o`? `x = 0` er ikke verdien til et punkt, og en
/// likning er ikke verdien til en funksjon.
fn answers_value(o: &GeoObject, text: &str) -> bool {
    if o.kind == ObjectKind::Function && text.starts_with('(') && text.contains(") :=") {
        return true;
    }
    let Ok(expr) = skolecas_expr::parse(text) else { return false };
    let statement = matches!(expr, Expr::Equation { .. } | Expr::Relation { .. });
    match o.kind {
        ObjectKind::Point | ObjectKind::Point3 | ObjectKind::Vector | ObjectKind::Vector3 => {
            matches!(expr, Expr::Tuple(_))
        }
        ObjectKind::Plane
        | ObjectKind::Sphere
        | ObjectKind::Surface
        | ObjectKind::Conic
        | ObjectKind::Circle
        | ObjectKind::Line => statement,
        _ => !statement && !matches!(expr, Expr::Tuple(_) | Expr::List(_)),
    }
}

/// `value` med navnet foran, slik en definisjon står: `A = (1, 2)`, `g(x) = x^2`, og for en
/// likning `c: x^2 + y^2 = 4`, som en definisjon av likningen skrives.
fn prefixed(c: &Construction, o: &GeoObject, value: &ValueDto) -> ValueDto {
    let name = to_latex(&Expr::symbol(o.name.clone()));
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
                (o.name.clone(), name)
            } else {
                (format!("{} = ", to_text(&call)), format!("{} = ", to_latex(&call)))
            }
        }
        _ if is_equation(&value.text) => (format!("{}: ", o.name), format!("{name}: ")),
        _ => (format!("{} = ", o.name), format!("{name} = ")),
    };
    ValueDto { text: format!("{text}{}", value.text), latex: format!("{latex}{}", value.latex) }
}

fn is_equation(text: &str) -> bool {
    skolecas_expr::parse(text)
        .is_ok_and(|e| matches!(e, Expr::Equation { .. } | Expr::Relation { .. }))
}

/// Linjene for et objekt som står ved siden av svaret: navnet foran verdien, og desimalverdien
/// under når den eksakte formen ikke er den samme.
fn object_lines(
    c: &Construction,
    cas: &SymbolicCas,
    o: &GeoObject,
    decimal_first: bool,
) -> Vec<ResultLine> {
    let mut lines = object::dto(c, o, cas).result;
    if decimal_first && let Some(at) = lines.iter().position(|l| l.sign == ResultSign::Approx) {
        lines = vec![lines.swap_remove(at)];
    }
    match lines.first_mut() {
        Some(first) => {
            first.value = prefixed(c, o, &first.value);
            if first.sign == ResultSign::Equals {
                first.sign = ResultSign::Gives;
            }
            lines
        }
        None => vec![result::line(ResultSign::Gives, object_value(c, o))],
    }
}

/// Objektet slik navnelappen viser det: `A = (1, 2)`.
fn object_value(c: &Construction, o: &GeoObject) -> ValueDto {
    let text = labels::with_value(c, o);
    let latex = skolecas_expr::parse(&text).map_or_else(|_| text.clone(), |e| to_latex(&e));
    ValueDto { text, latex }
}
