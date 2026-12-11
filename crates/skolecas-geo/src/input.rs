//! Inntasting: fra et tolket uttrykk til objekter, med automatiske glidere, forslag på grafer og
//! redigering av eksisterende objekter.

use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_expr::{Expr, UnaryOp, to_text};

use crate::command::{self, Kind as GraphKind};
use crate::compute;
use crate::construction::{image_source, literal_value};
use crate::expression;
use crate::graph::{self, GraphFeatures};
use crate::lists;
use crate::naming::{auto_name, is_valid_name, typed_number_name};
use crate::search::WHOLE_LINE;
use crate::style::PALETTE;
use crate::symbolic::{self, StateLookup};
use crate::{Construction, Dash, Definition, GeoError, ObjectId, ObjectKind, SliderSpec};

/// Flest punkter ett forslag lager.
const MAX_SUGGESTED: usize = 50;

/// Noe man kan finne på en graf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suggestion {
    /// Nullpunkter.
    Roots,
    /// Ekstremalpunkter.
    Extrema,
    /// Skjæringen med y-aksen.
    YIntercept,
    /// Skjæringspunktene med de andre grafene.
    Intersections,
}

/// Hva en inntasting gjør med navn som ikke er definert (`a` i `f(x) = a x^2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sliders {
    /// Inntastingen avvises med feilen [`GeoError::UndefinedNames`], som navngir dem.
    #[default]
    Reject,
    /// Hvert navn blir en glider med verdien 1, i samme angresteg som objektet.
    Create,
}

/// Hva en definisjon på øverste nivå er.
enum Intent {
    /// `Farge`, `Vis`, `Skjul` og `SettVerdi`.
    Action,
    /// En grafkommando uten løsningsnummer: ett punkt per løsning.
    Graph(GraphKind, Vec<ObjectId>),
    /// En konstruksjonskommando, med definisjonen til hver løsning.
    Commands(Vec<Definition>),
    /// En romkommando som deles i ett uttrykk per løsning.
    Split(Vec<Expr>),
    /// Et vanlig uttrykk.
    Value,
}

/// Navnet en løsning uten navn får: `L`, `L_1`, …
#[expect(
    clippy::expect_used,
    reason = "søket går gjennom uendelig mange navn, og bare endelig mange er tatt"
)]
fn solution_name(taken: impl Fn(&str) -> bool) -> String {
    std::iter::once("L".to_owned())
        .chain((1..).map(|n| format!("L_{n}")))
        .find(|name| !taken(name))
        .expect("uendelig mange navn")
}

fn no_points() -> GeoError {
    GeoError::InvalidDefinition(msg!("geo.noPoints"))
}

/// Meldingen når et numerisk søk i det synlige utsnittet ikke fant noe.
fn none_in_range(kind: GraphKind, incomplete: bool) -> GeoError {
    let nothing = match kind {
        GraphKind::Roots => msg!("geo.noRoots"),
        GraphKind::Extrema => msg!("geo.noExtrema"),
        GraphKind::Intersections => msg!("geo.noGraphIntersections"),
    };
    // Søket kunne kanskje ikke se alt.
    GeoError::InvalidDefinition(match incomplete {
        false => nothing,
        true => msg!("geo.incompleteSearch", result = nothing),
    })
}

/// Feilen når en redigering må si hvilken løsning den mener, med et eksempel.
fn several_solutions(expr: &Expr, count: usize) -> GeoError {
    let value = match expr {
        Expr::Assign { params: None, pieces, .. } => &pieces[0].value,
        other => other,
    };
    GeoError::InvalidExpression(match value {
        Expr::Call { name, args } => {
            let args = args.iter().cloned().chain([Expr::int(1)]).collect();
            let example = to_text(&Expr::call(name.clone(), args));
            msg!("geo.severalSolutionsExample", count = count, example = example)
        }
        _ => msg!("geo.severalSolutions", count = count),
    })
}

/// Feilen når en inntasting ville laget glidere og det ikke er bedt om.
fn undefined_unless_created(sliders: Sliders, made: Vec<String>) -> Result<(), GeoError> {
    match (sliders, made.is_empty()) {
        (Sliders::Reject, false) => Err(GeoError::UndefinedNames(made)),
        _ => Ok(()),
    }
}

/// En inntasting delt i navn og definisjon.
struct Parsed {
    name: Option<String>,
    expr: Expr,
}

/// Verdien av et uttrykk som er et tall skrevet rett ut (`3`, `-0.5`, `30°`).
fn written_number(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Unary { op: UnaryOp::Degree, expr } => literal_value(expr).map(f64::to_radians),
        other => literal_value(other),
    }
}

impl Construction {
    fn taken_names(&self) -> BTreeSet<String> {
        self.objects().map(|o| o.name.clone()).chain(self.reserved_names().cloned()).collect()
    }

    /// Gi uttrykk uten funksjonshode den formen de lagres i: `x^2` blir `f(x) = x^2`.
    fn shape_input(&self, expr: Expr, keep: Option<&str>) -> Parsed {
        let (name, value) = match expr {
            Expr::Assign { name, params: Some(params), pieces } => {
                let expr = Expr::Assign { name: name.clone(), params: Some(params), pieces };
                return Parsed { name: Some(name), expr };
            }
            Expr::Assign { name, params: None, mut pieces } => (Some(name), pieces.remove(0).value),
            other => (None, other),
        };
        let structural = crate::space::is_space_value(&self.state, &value)
            || expression::is_region(&value)
            || expression::curve_parts(&value).is_some()
            || crate::ode::is_call(&value)
            || expression::text_parts(&value).is_some()
            || matches!(value, Expr::List(_) | Expr::Text(_) | Expr::Tuple(_));
        // `x` i vilkåret til `Filtrer` gjør ikke uttrykket til en funksjon.
        if structural || !lists::uses_x(&value) {
            return Parsed { name, expr: value };
        }
        let name = name.or_else(|| keep.map(str::to_owned)).unwrap_or_else(|| {
            let mut taken = self.taken_names();
            taken.extend(value.free_symbols());
            auto_name(ObjectKind::Function, |n| taken.contains(n))
        });
        let expr = Expr::assign(name.clone(), Some(vec!["x".to_owned()]), value);
        Parsed { name: Some(name), expr }
    }

    /// Som [`Self::shape_input`], men et uttrykk med CAS-kommandoer får form etter svaret.
    fn shape(&self, expr: Expr, keep: Option<&str>) -> Result<Parsed, GeoError> {
        if !symbolic::contains(&expr, &StateLookup(&self.state)) {
            return Ok(self.shape_input(expr, keep));
        }
        let (name, value) = match expr {
            Expr::Assign { name, params: Some(params), pieces } => {
                let expr = Expr::Assign { name: name.clone(), params: Some(params), pieces };
                return Ok(Parsed { name: Some(name), expr });
            }
            Expr::Assign { name, params: None, mut pieces } => (Some(name), pieces.remove(0).value),
            other => (None, other),
        };
        let found = symbolic::scan(&self.state, &value);
        if let Some(e) = found.unknown {
            return Err(e);
        }
        let Some(param) = symbolic::result_parameter(&self.state, &value, &found.missing)? else {
            return Ok(Parsed { name, expr: value });
        };
        let name = name.or_else(|| keep.map(str::to_owned)).unwrap_or_else(|| {
            let mut taken = self.taken_names();
            taken.extend(value.free_symbols());
            symbolic::derivative_name(&value)
                .filter(|n| is_valid_name(n) && !taken.contains(n))
                .unwrap_or_else(|| auto_name(ObjectKind::Function, |n| taken.contains(n)))
        });
        let expr = Expr::assign(name.clone(), Some(vec![param]), value);
        Ok(Parsed { name: Some(name), expr })
    }

    /// En kommando som ikke ga noe svar, avvises når den skrives inn.
    fn require_result(&self, id: ObjectId) -> Result<(), GeoError> {
        match self.get(id).and_then(crate::GeoObject::symbolic_result) {
            Some(Err(message)) => Err(GeoError::Symbolic(message.clone())),
            // `Verdi(sted, x)` som ikke har noen verdi, sier hvorfor.
            _ => match self.get(id).and_then(|o| o.definition.expr()) {
                Some(expr) => match crate::paths::undefined_reason(&self.state, expr) {
                    Some(message) => Err(GeoError::InvalidExpression(message)),
                    None => Ok(()),
                },
                None => Ok(()),
            },
        }
    }

    /// Lag en glider med verdien 1 for hvert navn i uttrykket som ikke er definert.
    fn add_missing_sliders(
        &mut self,
        expr: &Expr,
        own: Option<&str>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        // Kommandoargumenter og målefunksjoner viser til objekter som må finnes.
        if matches!(expr, Expr::Call { name, args } if expression::is_hook(name)
            // Kommandoene viser til objekter som må finnes.
            || crate::space::claims(&self.state, name, args))
        {
            return Ok(Vec::new());
        }
        let mut called = BTreeSet::new();
        let names = if symbolic::contains(expr, &StateLookup(&self.state)) {
            symbolic::scan(&self.state, expr).missing
        } else {
            expression::called_names(expr, &mut called);
            expression::free_names(expr)
        };
        let mut reserved = BTreeSet::new();
        lists::never_sliders(expr, &mut reserved);
        crate::paths::never_sliders(expr, &mut reserved);
        if own.is_some_and(|n| names.contains(n) || called.contains(n)) {
            return Err(GeoError::Cycle);
        }
        let missing: Vec<String> = names
            .into_iter()
            .filter(|n| self.find(n).is_none() && is_valid_name(n))
            .filter(|n| !reserved.contains(n))
            // Cellereferanser leser fra regnearket og blir aldri glidere.
            .filter(|n| crate::sheet::cell_name(n).is_none())
            .collect();
        missing
            .into_iter()
            .map(|name| {
                let id = self.insert(Some(name), Definition::Expression(Expr::int(1)))?;
                self.dress(id, true)?;
                Ok(id)
            })
            .collect()
    }

    /// Utseendet et inntastet objekt får: glider på frie tall og, for nye objekter, farge etter
    /// tur.
    fn dress(&mut self, id: ObjectId, new: bool) -> Result<(), GeoError> {
        let own = self.get(id).is_some_and(is_curve);
        let (colored, dash) = if own {
            self.next_curve_style(id)
        } else {
            let used =
                self.objects().filter(|o| o.id < id && takes_palette(o) && !is_curve(o)).count();
            (PALETTE[used % PALETTE.len()], Dash::Auto)
        };
        self.edit(|state| {
            let object = state.get_mut(id)?;
            if new && takes_palette(object) {
                object.style.color = colored.to_owned();
                if own {
                    object.style.look.dash = dash;
                }
            }
            // Navnet ville stått midt i retningsfeltet.
            if new && object.definition.expr().is_some_and(crate::ode::is_field) {
                object.style.label_visible = false;
            }
            let free = object.parents().is_empty()
                && matches!(object.kind, ObjectKind::Number | ObjectKind::Angle);
            let written = object.definition.expr().and_then(written_number);
            match (free, written) {
                (true, Some(value)) => {
                    let angle = object.kind == ObjectKind::Angle;
                    let mut spec = object.slider.unwrap_or(if angle {
                        SliderSpec {
                            min: 0.0,
                            max: std::f64::consts::TAU,
                            step: std::f64::consts::PI / 180.0,
                            position: None,
                        }
                    } else {
                        SliderSpec::default()
                    });
                    spec.include(value);
                    object.slider = Some(spec);
                }
                _ => object.slider = None,
            }
            Ok(())
        })
    }

    /// Legg til en definisjon med det den lager i tillegg, likt for skrevet og verktøy: en
    /// mangekant får sidene som ikke er tegnet fra før, en regulær mangekant hjørnene utover de to
    /// første punktene, og bildet av en mangekant hjørnene sine. Det første id-et er objektet selv.
    pub(crate) fn add_with_companions(
        &mut self,
        name: Option<String>,
        definition: Definition,
    ) -> Result<Vec<ObjectId>, GeoError> {
        self.transaction(|c| {
            let corners = image_source(&c.state, &definition)
                .and_then(|source| c.get(source))
                .filter(|o| o.kind == ObjectKind::Polygon)
                .and_then(|o| match (&o.definition, o.value.as_polygon()) {
                    (Definition::Polygon { points }, _) => Some(points.len()),
                    (Definition::RegularPolygon { n, .. }, _) => Some(*n as usize),
                    (_, points) => points.map(<[_]>::len),
                })
                .map_or(0..0, |n| 0..n);
            let sides = match &definition {
                Definition::Polygon { points } => polygon_sides(c, points),
                _ => Vec::new(),
            };
            let corners = match &definition {
                Definition::RegularPolygon { n, .. } => 2..*n as usize,
                _ => corners,
            };
            let id = c.insert(name, definition)?;
            let mut created = vec![id];
            for index in corners {
                created.push(c.insert(None, Definition::PolygonVertex { polygon: id, index })?);
            }
            for side in sides {
                created.push(c.insert(None, side)?);
            }
            Ok(created)
        })
    }
}

/// Sidene i mangekanten gjennom `points` som ikke er tegnet fra før.
fn polygon_sides(c: &Construction, points: &[ObjectId]) -> Vec<Definition> {
    let mut sides = Vec::new();
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let drawn = c.objects().any(|o| {
            matches!(o.definition, Definition::Segment { a: p, b: q }
                if (p, q) == (a, b) || (p, q) == (b, a))
        });
        if a != b && !drawn {
            sides.push(Definition::Segment { a, b });
        }
    }
    sides
}

impl Construction {
    /// Utfør en inntasting der navn som ikke er definert avvises ([`Sliders::Reject`]).
    pub fn input(&mut self, expr: Expr) -> Result<Vec<ObjectId>, GeoError> {
        self.input_with(expr, Sliders::Reject)
    }

    /// Utfør en inntasting og gi id-ene til objektene den laget eller endret; det første er
    /// hovedobjektet. En ny definisjon av et navn erstatter den gamle. Navn som ikke er definert,
    /// blir glidere eller avvises, etter `sliders`. Alt blir ett angresteg.
    ///
    /// Å avvise er å gjøre det samme som å lage gliderne og så rulle alt tilbake: navnene i feilen
    /// er nøyaktig dem inntastingen ellers ville laget glidere av, og en feil som ellers ville
    /// kommet, kommer fortsatt først.
    pub fn input_with(&mut self, expr: Expr, sliders: Sliders) -> Result<Vec<ObjectId>, GeoError> {
        self.transaction(|c| {
            let mut made = Vec::new();
            let created = c.input_inner(expr, sliders, &mut made)?;
            undefined_unless_created(sliders, made)?;
            Ok(created)
        })
    }

    fn input_inner(
        &mut self,
        expr: Expr,
        sliders: Sliders,
        made: &mut Vec<String>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        // `Farge`, `Vis`, `Skjul` og `SettVerdi`.
        if let Some(changed) = self.input_action(&expr) {
            return changed;
        }
        if let Some(created) = self.input_command(&expr, sliders, made)? {
            return Ok(created);
        }
        let chosen = matches!(&expr, Expr::Assign { params: None, .. });
        let Parsed { name, expr } = self.shape(expr, None)?;
        if let Some(id) = name.as_deref().and_then(|n| self.find(n)) {
            // Konstruerte objekter har ofte skjult navn; en inntasting skal ikke ta over et
            // av dem uten at brukeren redigerer det.
            let typed = self.get(id).is_some_and(|o| {
                matches!(o.definition, Definition::Expression(_) | Definition::FreePoint { .. })
            });
            if !typed {
                return Err(GeoError::NameInUse(name.unwrap_or_default()));
            }
            let mut changed = vec![id];
            changed.extend(self.replace(id, expr, made)?);
            if chosen {
                self.mark_named(id)?;
            }
            self.require_result(id)?;
            return Ok(changed);
        }
        // Id-en settes av før gliderne, så hovedobjektet står først i lista.
        let id = ObjectId(self.next_id + 1);
        self.next_id = id.0;
        let slider_ids = self.add_missing_sliders(&expr, name.as_deref())?;
        made.extend(self.names_of(&slider_ids));
        // En løsning uten navn heter `L`.
        let solution = symbolic::is_solution(&expr);
        let definition = Definition::Expression(expr);
        let name = match name {
            Some(name) => Some(name),
            None if solution => {
                let taken = self.taken_names();
                Some(solution_name(|n| taken.contains(n)))
            }
            None if compute::analyze(&self.state, &definition)?.kind == ObjectKind::Number => {
                let taken = self.taken_names();
                Some(typed_number_name(|n| taken.contains(n)))
            }
            None => None,
        };
        self.insert_at(id, name, definition)?;
        if chosen {
            self.mark_named(id)?;
        }
        self.dress(id, true)?;
        self.require_result(id)?;
        Ok([id].into_iter().chain(slider_ids).collect())
    }

    fn names_of(&self, ids: &[ObjectId]) -> Vec<String> {
        ids.iter().filter_map(|id| self.get(*id)).map(|o| o.name.clone()).collect()
    }

    /// Redefiner `id` med et uttrykk; gir id-ene til nye glidere.
    fn replace(
        &mut self,
        id: ObjectId,
        expr: Expr,
        made: &mut Vec<String>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        let name = self.state.get(id)?.name.clone();
        let sliders = self.add_missing_sliders(&expr, Some(&name))?;
        made.extend(self.names_of(&sliders));
        let was = self.state.get(id)?.kind;
        self.redefine(id, Definition::Expression(expr))?;
        self.dress(id, false)?;
        // En strek som ble gitt automatisk følger ikke med til en ulikhet: randen får da den
        // strekfamilien ulikheten selv tilsier.
        if was != ObjectKind::Inequality && self.state.get(id)?.kind == ObjectKind::Inequality {
            self.edit(|state| {
                state.get_mut(id)?.style.look.dash = Dash::Auto;
                Ok(())
            })?;
        }
        Ok(sliders)
    }

    /// Hva uttrykket er som definisjon. Inntasting og redigering leser det likt.
    fn classify(&self, expr: &Expr) -> Result<Intent, GeoError> {
        // Det som hører til det andre rommet, nektes først, med navnet (`A = (2, 1)`) og alt: en
        // plankommando i rommet blir ellers lest som en konstruksjonskommando, og et tallpar til
        // et fritt punkt, uten at uttrykket sjekkes.
        crate::space::gate_row(&self.state, expr)?;
        let value = match expr {
            Expr::Assign { params: None, pieces, .. } => &pieces[0].value,
            other => other,
        };
        let Expr::Call { name: call, args } = value else { return Ok(Intent::Value) };
        if crate::actions::is_action(call) {
            return Ok(Intent::Action);
        }
        // `Normal(μ, σ, x)` er en fordeling, `Vektor(P)` en stedsvektor og `Median` av annet enn
        // tre punkter statistikk; romkommandoer er vanlige uttrykk.
        if !command::takes(&self.state, call, args) {
            return Ok(match crate::space::split(&self.state, expr) {
                Some(parts) => Intent::Split(parts),
                None => Intent::Value,
            });
        }
        if let Some((kind, ids)) = command::graph_command(&self.state, call, args) {
            return Ok(Intent::Graph(kind, ids));
        }
        // `Skjæring(f, y = 2)`.
        let found = match command::inline_graph_command(&self.state, call, args) {
            Some(Ok(found)) if found.is_empty() => return Err(no_points()),
            Some(found) => found,
            None => command::interpret(&self.state, call, args),
        };
        match found {
            Ok(definitions) => Ok(Intent::Commands(definitions)),
            Err(_) if let Some(solution) = self.numbered_graph_solution(call, args) => {
                solution.map(|found| Intent::Commands(vec![found]))
            }
            // `Avstand(A, B)` og lignende er også funksjoner i uttrykk.
            Err(e) if expression::is_hook(call) => match expression::check(&self.state, value) {
                Ok(_) => Ok(Intent::Value),
                Err(_) => Err(e),
            },
            Err(_) if symbolic::takes_over(&self.state, call, args) => Ok(Intent::Value),
            Err(e) => Err(e),
        }
    }

    /// `Nullpunkt(f, 2)` og `Skjæring(f, g, 1)`: den ene løsningen med nummeret. `None` for andre
    /// kall.
    fn numbered_graph_solution(
        &self,
        call: &str,
        args: &[Expr],
    ) -> Option<Result<Definition, GeoError>> {
        let [rest @ .., number] = args else { return None };
        let index = literal_value(number).filter(|v| v.fract() == 0.0 && *v >= 1.0)? as usize;
        // `GrafSkjæring(x^2, x + 2, 1)`.
        if let Some(found) = command::inline_graph_command(&self.state, call, rest) {
            return Some(match found {
                Ok(mut found) if index <= found.len() => Ok(found.swap_remove(index - 1)),
                Ok(_) => Err(no_points()),
                Err(e) => Err(e),
            });
        }
        let (kind, ids) = command::graph_command(&self.state, call, rest)?;
        let (from, to) = WHOLE_LINE;
        let mut found = graph::definitions(&self.state, kind, &ids, from, to);
        Some(match index <= found.len() {
            true => Ok(found.swap_remove(index - 1)),
            false if found.is_empty() => {
                Err(self.nothing_in_range(kind, &ids).unwrap_or_else(no_points))
            }
            false => Err(no_points()),
        })
    }

    /// Lag objektene en kommando gir. Et skrevet navn går til det første; finnes det fra før,
    /// får det kommandoens ene løsning.
    fn input_definitions(
        &mut self,
        name: Option<String>,
        definitions: Vec<Definition>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        if let Some(id) = name.as_deref().and_then(|n| self.find(n)) {
            let [definition] = definitions.as_slice() else {
                return Err(GeoError::NameInUse(name.unwrap_or_default()));
            };
            self.redefine(id, definition.clone())?;
            return Ok(vec![id]);
        }
        let mut created = Vec::new();
        for (i, definition) in definitions.into_iter().enumerate() {
            let name = name.clone().filter(|_| i == 0);
            created.extend(self.add_with_companions(name, definition)?);
        }
        Ok(created)
    }

    /// Kommandoer på øverste nivå (`M = Midtpunkt(A, B)`). `None` for andre uttrykk.
    fn input_command(
        &mut self,
        expr: &Expr,
        sliders: Sliders,
        made: &mut Vec<String>,
    ) -> Result<Option<Vec<ObjectId>>, GeoError> {
        let name = match expr {
            Expr::Assign { name, params: None, .. } => Some(name.clone()),
            _ => None,
        };
        let created = match self.classify(expr)? {
            // Handlingene er utført før.
            Intent::Value | Intent::Action => return Ok(None),
            Intent::Graph(kind, ids) if name.is_none() => self.graph_command(kind, &ids)?,
            // Et skrevet navn skal brukes, også når punktet finnes fra før.
            Intent::Graph(kind, ids) => {
                let (from, to) = WHOLE_LINE;
                let mut found = graph::definitions(&self.state, kind, &ids, from, to);
                found.truncate(MAX_SUGGESTED);
                if found.is_empty() {
                    return Err(self.nothing_in_range(kind, &ids).unwrap_or_else(no_points));
                }
                self.input_definitions(name, found)?
            }
            Intent::Commands(definitions) => self.input_definitions(name, definitions)?,
            Intent::Split(parts) => {
                let mut created = Vec::new();
                for part in parts {
                    created.extend(self.input_inner(part, sliders, made)?);
                }
                created
            }
        };
        Ok(Some(created))
    }

    fn graph_command(
        &mut self,
        kind: GraphKind,
        ids: &[ObjectId],
    ) -> Result<Vec<ObjectId>, GeoError> {
        let (from, to) = WHOLE_LINE;
        let created = match (kind, ids) {
            (GraphKind::Roots, [f]) => self.graph_points(*f, None, Suggestion::Roots, from, to)?,
            (GraphKind::Extrema, [f]) => {
                self.graph_points(*f, None, Suggestion::Extrema, from, to)?
            }
            (GraphKind::Intersections, [a, b]) => {
                let (a, b) =
                    if self.get(*a).is_some_and(graph::is_graph) { (*a, *b) } else { (*b, *a) };
                self.graph_points(a, Some(b), Suggestion::Intersections, from, to)?
            }
            _ => Vec::new(),
        };
        if created.is_empty() {
            return Err(self.nothing_in_range(kind, ids).unwrap_or_else(no_points));
        }
        Ok(created)
    }

    /// Feilen å melde når grafen bare kunne søkes numerisk; `None` når alle løsninger er prøvd.
    fn nothing_in_range(&self, kind: GraphKind, ids: &[ObjectId]) -> Option<GeoError> {
        let definition = graph::definition(&self.state, kind, ids, 0, WHOLE_LINE)?;
        graph::limited_search(&self.state, &definition)?;
        let (from, to) = WHOLE_LINE;
        let (_, flags) = graph::watching(|| graph::definitions(&self.state, kind, ids, from, to));
        Some(none_in_range(kind, flags.incomplete))
    }

    /// Nullpunktene og topp- og bunnpunktene til grafen `id` over hele tallinja: det samme svaret
    /// som `Nullpunkt(f)` og `Ekstremalpunkt(f)` gir. Kan ikke svaret gis for hele tallinja og har
    /// funksjonen ingen definisjonsmengde, letes det i `view`. `None` når objektet ikke er en graf.
    pub fn graph_features(&self, id: ObjectId, view: Option<(f64, f64)>) -> Option<GraphFeatures> {
        graph::features(&self.state, id, view)
    }

    /// Intervallet det er søkt numerisk i for å finne dette punktet på en graf, når det kan
    /// finnes flere utenfor. `None` når alle løsninger er med, eller intervallet er valgt.
    pub fn search_limit(&self, id: ObjectId) -> Option<(f64, f64)> {
        match &self.state.objects.get(&id)?.definition {
            Definition::Inline(def) => crate::inline::limited_search(&self.state, def),
            definition => graph::limited_search(&self.state, definition),
        }
    }

    /// Intervallet et forslag på grafen `id` ville søkt numerisk i, som [`Self::search_limit`].
    pub fn suggestion_limit(&self, id: ObjectId, suggestion: Suggestion) -> Option<(f64, f64)> {
        let limit = |b: Option<ObjectId>| {
            let (kind, ids) = match (suggestion, b) {
                (Suggestion::Roots, _) => (GraphKind::Roots, vec![id]),
                (Suggestion::Extrema, _) => (GraphKind::Extrema, vec![id]),
                (Suggestion::Intersections, Some(b)) => (GraphKind::Intersections, vec![id, b]),
                _ => return None,
            };
            let definition = graph::definition(&self.state, kind, &ids, 0, WHOLE_LINE)?;
            graph::limited_search(&self.state, &definition)
        };
        match suggestion {
            Suggestion::Intersections => {
                self.other_graphs(id).into_iter().find_map(|b| limit(Some(b)))
            }
            _ => limit(None),
        }
    }

    /// Hvor mange punkter forslaget finner, og om det numeriske søket meldte at det kan mangle noen.
    pub fn suggestion_count_checked(&self, id: ObjectId, suggestion: Suggestion) -> (usize, bool) {
        let (count, flags) = graph::watching(|| self.count_solutions(id, suggestion));
        (count, flags.incomplete)
    }

    fn count_solutions(&self, id: ObjectId, suggestion: Suggestion) -> usize {
        let (from, to) = WHOLE_LINE;
        match suggestion {
            Suggestion::Roots => graph::root_points(&self.state, id, from, to).len(),
            Suggestion::Extrema => graph::extremum_points(&self.state, id, from, to).len(),
            Suggestion::YIntercept => usize::from(graph::y_intercept(&self.state, id).is_some()),
            Suggestion::Intersections => self
                .other_graphs(id)
                .into_iter()
                .map(|b| graph::intersections(&self.state, id, b, from, to).len())
                .sum(),
        }
    }

    /// De andre synlige grafene et forslag om skjæringer gjelder.
    fn other_graphs(&self, id: ObjectId) -> Vec<ObjectId> {
        self.objects()
            .filter(|o| {
                o.id != id
                    && self.is_shown(o.id)
                    && matches!(o.definition, Definition::Expression(_))
                    && graph::is_graph(o)
            })
            .map(|o| o.id)
            .collect()
    }

    /// Endre definisjonen av et objekt til det uttrykket sier; navn som ikke er definert, avvises
    /// ([`Sliders::Reject`]).
    pub fn edit_input(&mut self, id: ObjectId, expr: Expr) -> Result<(), GeoError> {
        self.edit_input_with(id, expr, Sliders::Reject)
    }

    /// Endre definisjonen av et objekt til det uttrykket sier. Et nytt navn i uttrykket gir
    /// objektet det navnet. Navn som ikke er definert, blir glidere eller avvises, som ved
    /// [`Self::input_with`].
    pub fn edit_input_with(
        &mut self,
        id: ObjectId,
        expr: Expr,
        sliders: Sliders,
    ) -> Result<(), GeoError> {
        self.transaction(|c| {
            let mut made = Vec::new();
            let old = c.state.get(id)?.name.clone();
            let given = match &expr {
                Expr::Assign { name, .. } => Some(name.clone()),
                _ => None,
            };
            if let Some(new) = given.as_deref().filter(|n| *n != old) {
                c.rename(id, new)?;
            }
            if matches!(&expr, Expr::Assign { params: None, .. }) {
                c.mark_named(id)?;
            }
            let name = given.unwrap_or(old);
            // Samme tolkning som ved inntasting.
            let found = match c.classify(&expr)? {
                Intent::Value => None,
                Intent::Commands(definitions) => Some(definitions),
                Intent::Graph(kind, ids) => {
                    let (from, to) = WHOLE_LINE;
                    let found = graph::definitions(&c.state, kind, &ids, from, to);
                    if found.is_empty() {
                        return Err(c.nothing_in_range(kind, &ids).unwrap_or_else(no_points));
                    }
                    Some(found)
                }
                Intent::Split(parts) => return Err(several_solutions(&expr, parts.len())),
                Intent::Action => {
                    return Err(GeoError::InvalidDefinition(msg!("geo.actionDefinition")));
                }
            };
            if let Some(definitions) = found {
                return match definitions.as_slice() {
                    // En mangekant med nye hjørner får sidene den ikke har fra før, som når den
                    // skrives inn. Er hjørnene de samme, lages ingen side eleven har slettet.
                    [definition @ Definition::Polygon { points }]
                        if c.state.get(id)?.definition != *definition =>
                    {
                        let sides = polygon_sides(c, points);
                        c.redefine(id, definition.clone())?;
                        sides.into_iter().try_for_each(|side| c.insert(None, side).map(drop))
                    }
                    [definition] => c.redefine(id, definition.clone()),
                    [] => Err(no_points()),
                    several => Err(several_solutions(&expr, several.len())),
                };
            }
            let parsed = c.shape(expr, Some(&name))?;
            c.replace(id, parsed.expr, &mut made)?;
            c.require_result(id)?;
            undefined_unless_created(sliders, made)
        })
    }

    /// Som [`Self::edit_input`] for en rad som eier alle løsningene av en kommando (`E :=
    /// Skjæring(c, l)` med to punkter): `ids` er objektene, løsning for løsning (det første får
    /// navnet i uttrykket). Hver av dem får sin løsning i den nye kommandoen. Gir kommandoen flere
    /// løsninger enn det er objekter, lages de som mangler; færre, går de overflødige (eller
    /// skjules når noe bygger på dem). Alt eller ingenting.
    pub fn edit_input_all(&mut self, ids: &[ObjectId], expr: Expr) -> Result<(), GeoError> {
        let Some((&first, _)) = ids.split_first() else { return Ok(()) };
        self.transaction(|c| {
            let found = match c.classify(&expr)? {
                Intent::Commands(found) => found,
                Intent::Graph(kind, graph_ids) => {
                    let (from, to) = WHOLE_LINE;
                    graph::definitions(&c.state, kind, &graph_ids, from, to)
                }
                _ => return c.edit_input(first, expr),
            };
            if found.is_empty() {
                return Err(no_points());
            }
            let old = c.state.get(first)?.name.clone();
            if let Expr::Assign { name, .. } = &expr
                && *name != old
            {
                c.rename(first, name)?;
            }
            for (id, definition) in ids.iter().zip(&found) {
                c.redefine(*id, definition.clone())?;
            }
            for definition in found.iter().skip(ids.len()) {
                c.add_with_companions(None, definition.clone())?;
            }
            for &id in ids.iter().skip(found.len()) {
                if c.deletion_set(&[id]).len() == 1 {
                    c.delete(id)?;
                } else {
                    c.set_visible(id, false)?;
                }
            }
            Ok(())
        })
    }

    /// Kopi av et objekt, med nytt navn.
    pub fn duplicate(&mut self, id: ObjectId) -> Result<ObjectId, GeoError> {
        let object = self.state.get(id)?;
        let (definition, style, slider) =
            (object.definition.clone(), object.style.clone(), object.slider);
        self.transaction(|c| {
            let copy = c.insert(None, definition)?;
            let curve = c.get(copy).is_some_and(is_curve);
            let (color, dash) = if curve {
                let (color, dash) = c.next_curve_style(copy);
                (color.to_owned(), Some(dash))
            } else {
                (PALETTE[(c.len() - 1) % PALETTE.len()].to_owned(), None)
            };
            c.edit(|state| {
                let object = state.get_mut(copy)?;
                object.style = crate::Style { color, ..style };
                if let Some(dash) = dash {
                    object.style.look.dash = dash;
                }
                object.slider = slider;
                Ok(())
            })?;
            Ok(copy)
        })
    }

    /// Forslagene som passer for objektet.
    pub fn suggestions(&self, id: ObjectId) -> Vec<Suggestion> {
        let own = |o: &crate::GeoObject| {
            matches!(o.definition, Definition::Expression(_)) && graph::is_graph(o)
        };
        if !self.get(id).is_some_and(own) {
            return Vec::new();
        }
        let mut out = vec![Suggestion::Roots, Suggestion::Extrema, Suggestion::YIntercept];
        if self.objects().any(|o| o.id != id && self.is_shown(o.id) && own(o)) {
            out.push(Suggestion::Intersections);
        }
        out
    }

    /// Lag punktene et forslag gir for grafen `id` i `[from, to]` ([`WHOLE_LINE`] gir det samme
    /// som den tilsvarende kommandoen), som ett angresteg. Punktene
    /// følger med når grafen endres. Punkter som finnes fra før, lages ikke på nytt.
    pub fn apply_suggestion(
        &mut self,
        id: ObjectId,
        suggestion: Suggestion,
        from: f64,
        to: f64,
    ) -> Result<Vec<ObjectId>, GeoError> {
        if !self.suggestions(id).contains(&suggestion) {
            return Err(GeoError::InvalidDefinition(msg!("geo.suggestionMismatch")));
        }
        self.transaction(|c| {
            if suggestion != Suggestion::Intersections {
                return c.graph_points(id, None, suggestion, from, to);
            }
            let mut created = Vec::new();
            for other in c.other_graphs(id) {
                created.extend(c.graph_points(id, Some(other), suggestion, from, to)?);
            }
            Ok(created)
        })
    }

    fn graph_points(
        &mut self,
        a: ObjectId,
        b: Option<ObjectId>,
        suggestion: Suggestion,
        from: f64,
        to: f64,
    ) -> Result<Vec<ObjectId>, GeoError> {
        let state = &self.state;
        let found = match (suggestion, b) {
            (Suggestion::Roots, _) => graph::root_points(state, a, from, to),
            (Suggestion::Extrema, _) => graph::extremum_points(state, a, from, to),
            (Suggestion::YIntercept, _) => graph::y_intercept(state, a).into_iter().collect(),
            (Suggestion::Intersections, Some(b)) => graph::intersections(state, a, b, from, to),
            (Suggestion::Intersections, None) => Vec::new(),
        };
        let mut created = Vec::new();
        for (index, point) in found.into_iter().take(MAX_SUGGESTED).enumerate() {
            let definition = match (suggestion, b) {
                (Suggestion::Roots, _) => Definition::Root { object: a, index, from, to },
                (Suggestion::Extrema, _) => Definition::Extremum { object: a, index, from, to },
                (Suggestion::YIntercept, _) => Definition::YIntercept { object: a },
                (Suggestion::Intersections, Some(b)) => {
                    Definition::GraphIntersection { a, b, index, from, to }
                }
                (Suggestion::Intersections, None) => continue,
            };
            compute::analyze(&self.state, &definition)?;
            let kind = graph::graph_point(&definition);
            let exists = self.objects().any(|o| {
                graph::graph_point(&o.definition) == kind
                    && o.definition.object_parents() == definition.object_parents()
                    && o.value.as_point().is_some_and(|p| p.distance(point) < 1e-7)
            });
            if !exists {
                created.push(self.insert(None, definition)?);
            }
        }
        Ok(created)
    }
}

/// Kurver som deler rotasjonen av farge og strek: funksjoner, innskrevne likninger og kjeglesnitt
/// og parameterkurver. Konstruerte kjeglesnitt beholder sin stil.
fn is_curve(object: &crate::GeoObject) -> bool {
    matches!(object.kind, ObjectKind::Function | ObjectKind::Equation | ObjectKind::Curve)
        || (object.kind == ObjectKind::Conic
            && matches!(object.definition, Definition::Expression(_)))
}

const CURVE_DASHES: [Dash; 4] = [Dash::Auto, Dash::Dashed, Dash::Dotted, Dash::DashDot];
/// Antall ulike par av farge og strek før rotasjonen gjentar seg.
const CURVE_SLOTS: usize = 12;

impl Construction {
    /// Neste stilplass (farge og strek) for en kurve: den første som ingen andre kurver bruker.
    /// Er alle brukt, går det etter tur på antall kurver. Utfallet avhenger bare av de andre
    /// kurvene, så det er det samme etter lagring og gjenåpning.
    pub(crate) fn next_curve_style(&self, except: ObjectId) -> (&'static str, Dash) {
        let others: Vec<&crate::GeoObject> =
            self.objects().filter(|o| o.id != except && is_curve(o)).collect();
        let slot = |i: usize| (PALETTE[i % PALETTE.len()], CURVE_DASHES[i % CURVE_DASHES.len()]);
        (0..CURVE_SLOTS)
            .map(slot)
            .find(|(color, dash)| {
                !others.iter().any(|o| o.style.color == *color && o.style.look.dash == *dash)
            })
            .unwrap_or_else(|| slot(others.len() % CURVE_SLOTS))
    }
}

/// Objekter som får farge etter tur (og strektype, for kurver) når de skrives inn.
fn takes_palette(object: &crate::GeoObject) -> bool {
    object.kind.is_sampled()
        || matches!(object.kind, ObjectKind::Surface | ObjectKind::Curve3)
        // Innskrevne likninger får farge etter tur, konstruerte ikke.
        || (object.kind == ObjectKind::Conic
            && matches!(object.definition, Definition::Expression(_)))
        || matches!(object.kind, ObjectKind::Number | ObjectKind::List)
}
