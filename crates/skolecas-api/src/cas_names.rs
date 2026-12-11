//! Navnene grafikken viser, står også i raden som lager objektet.
//!
//! Et objekt får et automatisk navn når en rad uten navn viser det (`(1, 2)` blir `A`, `x^2` blir
//! `f`, `Skjæring(c, l)` blir `C` og `D`). Eleven må se navnet i raden for å kunne bruke det i andre
//! rader, så raden svarer som en definisjon, `→ A = (1, 2)` (`c: x^2 + y^2 = 4` for en likning), og
//! `defines` sier navnet. Inndataen skrives ikke om. Navnet står uansett om navnelappen vises i
//! grafikken (brukerens valg 2026-12-10); mangekanter og sidene i dem er holdt utenfor.
//!
//! Punktene `Skjæring`, `Nullpunkt` og `Ekstremalpunkt` lager, får eksakt verdi fra `cas_points`
//! når motoren kan gi den (ellers ≈). Det gjelder også punktet raden har navnet på i inndataen.
//!
//! Navnene legges på **etter** at radene er husket ([`name_rows`], kalt av `Session::rows_of`), ikke
//! i utregningen: punktene en CAS-kommando tegner (`Nullpunkt(f)`) følger visningen, og den endrer
//! ikke revisjonen radene huskes på. Utregningen er den samme som før og husker bare det som er
//! sant for inndataen.

use skolecas_doc::AnswerForm;
use skolecas_expr::{Expr, to_latex, to_text};
use skolecas_geo::{Construction, GeoObject, ObjectId, ObjectKind};

use crate::cas_engine::SymbolicCas;
use crate::cas_points::Found;
use std::collections::HashMap;

use crate::cas_rows::{self, Groups, Locals, Row, follows_text};
use crate::{
    CasMode, CasRowDto, ResultLine, ResultSign, ValueDto, cas_points, labels, object, result,
};

/// Det [`name_rows`] regner ut av radene og konstruksjonen alene, ikke av verdiene, så det kan
/// huskes til de endres (`cas_rows::Memo`). Verdiene, og dermed hvilke objekter som vises, kan
/// endres med visningen uten at innholdet får nytt nummer; de regnes hver gang.
#[derive(Debug, Default, Clone)]
pub(crate) struct Names {
    /// Følgeobjektene hver rad selv lager ([`Claims::own_companions`]), for alle radene.
    companions: Option<Vec<Vec<ObjectId>>>,
    /// Følger objektet raden viser, teksten ([`follows_text`])? `None`: ikke regnet ut.
    follows: Vec<Option<bool>>,
}

impl Names {
    /// Det samme, bortsett fra for radene som er regnet ut på nytt (`redone`): de spørres igjen.
    /// En rad som ikke er regnet ut på nytt, leser ingenting som er endret, og har samme kilde i
    /// grafikken og samme objekt ([`cas_rows::Reuse`]).
    pub(crate) fn kept(self, redone: &[bool]) -> Names {
        let follows = match self.follows.len() == redone.len() {
            true => self.follows.into_iter().zip(redone).map(|(f, r)| f.filter(|_| !r)).collect(),
            false => Vec::new(),
        };
        Names { companions: None, follows }
    }
}

/// Skriv navnene til objektene hver rad viser, inn i svarene. `dtos` er radene slik utregningen
/// husket dem, én per rad i `rows`; `names` er det som er husket fra før for de samme radene.
pub(crate) fn name_rows(
    dtos: &mut [CasRowDto],
    rows: &[Row],
    c: &Construction,
    cas: &SymbolicCas,
    form: AnswerForm,
    names: &mut Names,
) {
    // Alt under regnes én gang for alle radene, ikke én gang per rad.
    let companions = names.companions.get_or_insert_with(|| {
        let claims = Claims::new(c, rows, &Groups::new(c, rows));
        (0..rows.len()).map(|index| claims.own_companions(index)).collect()
    });
    // Objektene hver rad viser, først for alle radene: grafikkilden regnes bare fram til den siste
    // raden som viser noe. Radene under kan bygge store uttrykk på hverandre (Codex F1).
    let shown: Vec<Option<(&GeoObject, Vec<&GeoObject>)>> = dtos
        .iter()
        .enumerate()
        .map(|(index, dto)| {
            if dto.error.is_some() {
                return None;
            }
            let main = rows.get(index).and_then(|r| r.object(c))?;
            let shown = shown_by(c, &companions[index], main);
            (!shown.is_empty()).then_some((main, shown))
        })
        .collect();
    names.follows.resize(rows.len(), None);
    let wanted = |(index, shown): (usize, &Option<_>)| shown.is_some().then_some(index);
    // Kildene regnes bare fram til den siste raden som viser noe og ikke er husket.
    let unknown = shown
        .iter()
        .enumerate()
        .filter_map(wanted)
        .filter(|i| names.follows[*i].is_none())
        .max();
    if let Some(index) = unknown {
        let groups = Groups::new(c, rows);
        let sources =
            cas_rows::graphics_sources(rows, index + 1, c, Locals::start_with(rows, c, &groups));
        for (i, source) in sources.iter().enumerate() {
            let known = &mut names.follows[i];
            if known.is_none() {
                *known = Some(follows_text(c, rows, i + 1, source));
            }
        }
    }
    #[cfg(debug_assertions)]
    if let Some(last) = shown.iter().enumerate().filter_map(wanted).max() {
        // Det huskede er det samme som en ny utregning gir.
        let sources = cas_rows::graphics_sources(rows, last + 1, c, Locals::start(rows, c));
        for (i, source) in sources.iter().enumerate() {
            if shown[i].is_some() {
                let now = follows_text(c, rows, i + 1, source);
                assert_eq!(names.follows[i], Some(now), "rad {} følger teksten", i + 1);
            }
        }
    }
    for ((index, dto), shown) in dtos.iter_mut().enumerate().zip(shown) {
        let Some((main, shown)) = shown else { continue };
        if names.follows[index] != Some(true) {
            continue;
        }
        let named: Vec<&GeoObject> = shown
            .iter()
            .copied()
            .filter(|o| Some(o.name.as_str()) != dto.defines.as_deref())
            .collect();
        // Raden regnet numerisk (Ctrl/Cmd+Enter), eller svarformen er desimal: da gjelder
        // desimalene også i punktlinjene.
        let decimal_first = rows[index].mode == CasMode::Numeric
            || (form == AnswerForm::Decimal) != rows[index].flipped;
        name_row(dto, c, cas, main, &shown, &named, decimal_first);
    }
}

/// Objektene rad `index` viser: hovedobjektet og følgeobjektene den selv lager. De som raden ikke
/// har navnet på fra før (`P := …` har det), får det satt på; alle kan få eksakte koordinater.
/// Tom når objektet står igjen etter en omskriving grafikken avviste.
fn shown_by<'c>(
    c: &'c Construction,
    companions: &[ObjectId],
    main: &'c GeoObject,
) -> Vec<&'c GeoObject> {
    std::iter::once(main.id)
        .chain(companions.iter().copied())
        .filter_map(|id| c.get(id))
        .filter(|o| o.style.visible && o.value.is_defined() && cas_rows::drawable(o))
        // Mangekanten har ingen verdi å vise, og sidene står i grafikken uten navn: raden sier
        // hjørnene, ikke dem (forslaget fra implementøren, godtatt av brukeren).
        .filter(|o| {
            !matches!(o.kind, ObjectKind::Polygon | ObjectKind::Segment) || {
                !matches!(main.kind, ObjectKind::Polygon) && o.kind != ObjectKind::Polygon
            }
        })
        .collect()
}

fn name_row(
    dto: &mut CasRowDto,
    c: &Construction,
    cas: &SymbolicCas,
    main: &GeoObject,
    shown: &[&GeoObject],
    named: &[&GeoObject],
    decimal_first: bool,
) {
    // Punktene motoren kan gi eksakt (`Skjæring`, `Nullpunkt`, `Ekstremalpunkt`); ellers står de
    // numeriske med ≈. Vises svaret med desimaler, er det desimalene som gjelder.
    let exact =
        if decimal_first { Found::default() } else { cas_points::solutions(c, main, shown) };
    let lines_of = |o: &GeoObject| point_lines(c, cas, o, decimal_first, &exact);
    // Hovedpunktet har navnet i inndataen (`P := Skjæring(c, l, 1)`): svaret står der fra før, men
    // får de eksakte koordinatene.
    if named.iter().all(|o| o.id != main.id)
        && exact.at(main).is_some()
        && dto.result.first().is_some_and(|first| answers_value(main, &first.value.text))
    {
        let lines = lines_of(main);
        dto.output = lines.first().map(|l| l.value.clone());
        dto.result.splice(0..1, lines);
    }
    if named.is_empty() {
        return;
    }
    let mut others = named;
    // Svaret er objektet når det har formen til objektet: `(1, 2)` for et punkt, en funksjon for
    // en funksjon. `Nullpunkt(f)` svarer med løsningene av likningen, så punktene står under.
    let answers = named[0].id == main.id
        && match dto.result.first() {
            Some(first) => answers_value(main, &first.value.text),
            None => true,
        };
    // `Skjæring(f, g)` og `Vektor(A, B)` svarer med kallet selv når motoren ikke har regnet det ut;
    // da er objektene svaret.
    if !answers && named[0].id == main.id && echoes_command(c, main, dto) {
        dto.result.remove(0);
        let mut lines = lines_of(main);
        dto.output = lines.first().map(|l| l.value.clone());
        lines.extend(named[1..].iter().flat_map(|o| lines_of(o)));
        dto.result.splice(0..0, lines);
        dto.defines = dto.defines.take().or_else(|| Some(named[0].name.clone()));
        return;
    }
    if answers {
        others = &named[1..];
        let line = match dto.result.first_mut() {
            // Punktet har en eksakt verdi: den står først, og ≈-linjen under når den er annerledes.
            Some(_) if exact.at(main).is_some() => {
                let mut lines = lines_of(main);
                let first = lines.remove(0);
                dto.result = std::iter::once(first.clone()).chain(lines).collect();
                first
            }
            // Svaret er husket fra før visningen ble flyttet: punktet (en av løsningene av
            // `Skjæring(f, l)`) står nå et annet sted, og linjen skrives på nytt fra objektet.
            Some(first) if is_stale_point(c, main, &first.value.text) => {
                *first = object_lines(c, cas, main, decimal_first).swap_remove(0);
                first.clone()
            }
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
    // Punkter motoren ikke har noen eksakt verdi for (løsninger av en likning), står med ≈.
    for o in others {
        dto.result.extend(lines_of(o));
    }
    dto.defines = dto.defines.take().or_else(|| Some(named[0].name.clone()));
}

/// Svarlinjene for et objekt ved siden av svaret. Har motoren en eksakt verdi for punktet, står den
/// først (`A = (-sqrt(2), 0)`), og ≈-linjen under når den er en annen enn den eksakte.
fn point_lines(
    c: &Construction,
    cas: &SymbolicCas,
    o: &GeoObject,
    decimal_first: bool,
    exact: &Found,
) -> Vec<ResultLine> {
    let mut lines = object_lines(c, cas, o, decimal_first);
    if let Some(found) = exact.at(o) {
        let value = ValueDto { text: to_text(&found.value), latex: to_latex(&found.value) };
        let line = result::line(ResultSign::Gives, prefixed(c, o, &value));
        // Objektets egne linjer er tall som er rundet av; bare ≈-linjene står ved siden av den
        // eksakte verdien. En avrundet verdi med `=` (`(1, 2)` for `1 + 10^-13`) er ikke lik den.
        lines.retain(|l| l.sign == ResultSign::Approx && l.value.text != line.value.text);
        lines.insert(0, line);
    }
    lines
}

/// Står det første svaret bare som kallet raden består av (`Skjæring(x^2, x + 2)`)?
fn echoes_command(c: &Construction, main: &GeoObject, dto: &CasRowDto) -> bool {
    let Some(first) = dto.result.first() else { return false };
    let called =
        c.definition_expr(main.id).ok().and_then(|e| match cas_rows::value_of(&e, &main.name)? {
            Expr::Call { name, .. } => Some(name.clone()),
            _ => None,
        });
    matches!(
        (skolecas_expr::parse(&first.value.text), called),
        (Ok(Expr::Call { name, .. }), Some(called)) if cas_rows::same_command(&name, &called)
    )
}

/// Sier svaret `text` et annet punkt enn objektet står på nå? Bare for punkter en kommando lager
/// (`Skjæring(f, l)`), der løsningen følger visningen. Tallene som kan leses, sammenlignes med
/// avrundingen svaret er skrevet med; står det noe annet (`(a, 2)`), er svaret ikke gammelt av det.
fn is_stale_point(c: &Construction, o: &GeoObject, text: &str) -> bool {
    let by_command = c
        .definition_expr(o.id)
        .is_ok_and(|e| matches!(e.assigned_value().unwrap_or(&e), Expr::Call { .. }));
    let (Some(p), Ok(Expr::Tuple(parts)), true) =
        (o.value.as_point(), skolecas_expr::parse(text), by_command)
    else {
        return false;
    };
    parts.iter().zip([p.x, p.y]).any(|(part, now)| {
        let Ok(v) = skolecas_expr::eval_f64(part, &skolecas_expr::EmptyEnv) else { return false };
        let written = to_text(part);
        let decimals = written
            .split_once('.')
            .map_or(0, |(_, rest)| rest.chars().take_while(char::is_ascii_digit).count());
        let tolerance = 0.5 * 10f64.powi(-i32::try_from(decimals).unwrap_or(9)) + 1e-9;
        (v - now).abs() > tolerance * (1.0 + now.abs())
    })
}

/// Hvilke rader hvert objekt er følgeobjekt for ([`cas_rows::companions`]), regnet én gang.
struct Claims {
    /// Hovedobjektet og følgeobjektene til hver rad (`graphics`, også et merkes), etter radindeks.
    rows: Vec<Option<(ObjectId, Vec<ObjectId>)>>,
    /// Radene (indeks og hovedobjekt) som regner objektet som sitt følgeobjekt.
    by_object: HashMap<ObjectId, Vec<(usize, ObjectId)>>,
}

impl Claims {
    fn new(c: &Construction, rows: &[Row], groups: &Groups) -> Claims {
        let rows: Vec<Option<(ObjectId, Vec<ObjectId>)>> = rows
            .iter()
            .map(|r| r.graphics.filter(|id| c.get(*id).is_some()).map(|id| (id, groups.of(id))))
            .collect();
        let mut by_object: HashMap<ObjectId, Vec<(usize, ObjectId)>> = HashMap::new();
        for (index, (main, theirs)) in
            rows.iter().enumerate().filter_map(|(i, r)| Some((i, r.as_ref()?)))
        {
            for o in theirs {
                by_object.entry(*o).or_default().push((index, *main));
            }
        }
        Claims { rows, by_object }
    }

    /// Objektene raden selv lager i tillegg til hovedobjektet. Lager to rader samme kall
    /// (`Nullpunkt(f)` to ganger), regner `companions` begge settene med til begge radene; punktet
    /// hører til raden med det siste hovedobjektet foran seg.
    fn own_companions(&self, index: usize) -> Vec<ObjectId> {
        let Some((main, mine)) = &self.rows[index] else { return Vec::new() };
        let main = *main;
        mine.iter()
            .copied()
            .filter(|o| {
                let claimed_by: Vec<ObjectId> = self
                    .by_object
                    .get(o)
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .filter(|(i, _)| *i != index)
                    .map(|(_, m)| *m)
                    .collect();
                claimed_by.is_empty()
                    || (main < *o && claimed_by.iter().all(|m| !(main < *m && *m < *o)))
            })
            .collect()
    }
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
        | ObjectKind::Equation
        | ObjectKind::Inequality
        | ObjectKind::Line => statement,
        ObjectKind::List => matches!(expr, Expr::List(_)),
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

/// Objektet slik navnelappen viser det: `A = (1, 2)`, og `c: x^2 + y^2 = 4` for en likning.
fn object_value(c: &Construction, o: &GeoObject) -> ValueDto {
    let latex_of =
        |text: &str| skolecas_expr::parse(text).map_or_else(|_| text.to_owned(), |e| to_latex(&e));
    // En liste eller kurve er definert med `navn := verdi`; verdien står etter navnet.
    let defined = c.definition_expr(o.id).ok().and_then(|e| {
        let value = cas_rows::value_of(&e, &o.name)?;
        Some(to_text(value))
    });
    let written = labels::value_text(c, o).filter(|_| !o.kind.is_sampled());
    match if o.kind == ObjectKind::List { defined.or(written) } else { written.or(defined) } {
        Some(text) => prefixed(c, o, &ValueDto { latex: latex_of(&text), text }),
        None => {
            let text = labels::with_value(c, o);
            ValueDto { latex: latex_of(&text), text }
        }
    }
}
