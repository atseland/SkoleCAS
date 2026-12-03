//! Inntasting: fra et tolket uttrykk til objekter, med automatiske glidere, forslag på grafer og
//! redigering av eksisterende objekter.

use std::collections::BTreeSet;

use skolecas_expr::{Expr, UnaryOp};

use crate::command::{self, DEFAULT_RANGE, Kind as GraphKind};
use crate::compute;
// --- probability ---
use crate::distributions;
// --- /probability ---
use crate::construction::{image_source, literal_value};
use crate::expression;
use crate::graph;
use crate::naming::{auto_name, is_valid_name, typed_number_name};
use crate::style::PALETTE;
use crate::symbolic::{self, StateLookup};
// --- lists ---
use crate::{lists, vectors};
// --- /lists ---
use crate::{Construction, Definition, GeoError, ObjectId, ObjectKind, SliderSpec};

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
        self.objects().map(|o| o.name.clone()).collect()
    }

    /// Gi uttrykk uten funksjonshode den formen de lagres i: `x^2` blir `f(x) = x^2`.
    fn shape_input(&self, expr: Expr, keep: Option<&str>) -> Parsed {
        let (name, value) = match expr {
            Expr::Assign { name, params: Some(params), value } => {
                let expr = Expr::Assign { name: name.clone(), params: Some(params), value };
                return Parsed { name: Some(name), expr };
            }
            Expr::Assign { name, params: None, value } => (Some(name), *value),
            other => (None, other),
        };
        let structural = crate::space::is_space_value(&self.state, &value)
            || expression::is_region(&value)
            || expression::curve_parts(&value).is_some()
            // --- ode ---
            || crate::ode::is_call(&value)
            || expression::text_parts(&value).is_some()
            || matches!(value, Expr::List(_) | Expr::Text(_) | Expr::Tuple(_));
        // --- lists --- `x` i vilkåret til `Filtrer` gjør ikke uttrykket til en funksjon.
        if structural || !lists::uses_x(&value) {
            return Parsed { name, expr: value };
        }
        let name = name.or_else(|| keep.map(str::to_owned)).unwrap_or_else(|| {
            let mut taken = self.taken_names();
            taken.extend(value.free_symbols());
            auto_name(ObjectKind::Function, |n| taken.contains(n))
        });
        let expr = Expr::Assign {
            name: name.clone(),
            params: Some(vec!["x".to_owned()]),
            value: Box::new(value),
        };
        Parsed { name: Some(name), expr }
    }

    /// Som [`Self::shape_input`], men et uttrykk med CAS-kommandoer får form etter svaret.
    fn shape(&self, expr: Expr, keep: Option<&str>) -> Result<Parsed, GeoError> {
        if !symbolic::contains(&expr, &StateLookup(&self.state)) {
            return Ok(self.shape_input(expr, keep));
        }
        let (name, value) = match expr {
            Expr::Assign { name, params: Some(params), value } => {
                let expr = Expr::Assign { name: name.clone(), params: Some(params), value };
                return Ok(Parsed { name: Some(name), expr });
            }
            Expr::Assign { name, params: None, value } => (Some(name), *value),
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
        let expr =
            Expr::Assign { name: name.clone(), params: Some(vec![param]), value: Box::new(value) };
        Ok(Parsed { name: Some(name), expr })
    }

    /// En kommando som ikke ga noe svar, avvises når den skrives inn.
    fn require_result(&self, id: ObjectId) -> Result<(), GeoError> {
        match self.get(id).and_then(|o| o.symbolic_result()) {
            Some(Err(message)) => Err(GeoError::Symbolic(message.to_owned())),
            _ => Ok(()),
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
            // --- 3d --- kommandoene viser til objekter som må finnes.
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
        // --- lists ---
        let mut reserved = BTreeSet::new();
        lists::never_sliders(expr, &mut reserved);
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
        let colored = {
            let used = self.objects().filter(|o| o.id < id).count();
            PALETTE[used % PALETTE.len()]
        };
        self.edit(|state| {
            let object = state.get_mut(id)?;
            if new
                && (object.kind.is_sampled()
                    // --- 3d ---
                    || matches!(object.kind, ObjectKind::Surface | ObjectKind::Curve3)
                    // --- conic --- innskrevne likninger får farge etter tur, konstruerte ikke.
                    || (object.kind == ObjectKind::Conic
                        && matches!(object.definition, Definition::Expression(_)))
                    || matches!(object.kind, ObjectKind::Number | ObjectKind::List))
            {
                object.style.color = colored.to_owned();
            }
            // --- ode --- navnet ville stått midt i retningsfeltet.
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

    /// Legg til en definisjon, med hjørnepunkter til bildet av en mangekant. Det første id-et er
    /// objektet selv.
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
                .unwrap_or(0);
            let id = c.insert(name, definition)?;
            let mut created = vec![id];
            for index in 0..corners {
                created.push(c.insert(None, Definition::PolygonVertex { polygon: id, index })?);
            }
            Ok(created)
        })
    }

    /// Utfør en inntasting og gi id-ene til objektene den laget eller endret; det første er
    /// hovedobjektet. En ny definisjon av et navn erstatter den gamle, og udefinerte parametre
    /// blir glidere. Alt blir ett angresteg.
    pub fn input(&mut self, expr: Expr) -> Result<Vec<ObjectId>, GeoError> {
        self.transaction(|c| {
            // --- dynamics --- `Farge`, `Vis`, `Skjul` og `SettVerdi`.
            if let Some(changed) = c.input_action(&expr) {
                return changed;
            }
            if let Some(created) = c.input_command(&expr)? {
                return Ok(created);
            }
            // --- 3d ---
            if let Some(parts) = crate::space::split(&c.state, &expr) {
                let mut created = Vec::new();
                for part in parts {
                    created.extend(c.input(part)?);
                }
                return Ok(created);
            }
            // --- named ---
            let chosen = matches!(&expr, Expr::Assign { params: None, .. });
            let Parsed { name, expr } = c.shape(expr, None)?;
            if let Some(id) = name.as_deref().and_then(|n| c.find(n)) {
                // Konstruerte objekter har ofte skjult navn; en inntasting skal ikke ta over et
                // av dem uten at brukeren redigerer det.
                let typed = c.get(id).is_some_and(|o| {
                    matches!(o.definition, Definition::Expression(_) | Definition::FreePoint { .. })
                });
                if !typed {
                    return Err(GeoError::NameInUse(name.unwrap_or_default()));
                }
                let mut changed = vec![id];
                changed.extend(c.replace(id, expr)?);
                if chosen {
                    c.mark_named(id)?;
                }
                c.require_result(id)?;
                return Ok(changed);
            }
            // Id-en settes av før gliderne, så hovedobjektet står først i lista.
            let id = ObjectId(c.next_id + 1);
            c.next_id = id.0;
            let sliders = c.add_missing_sliders(&expr, name.as_deref())?;
            let definition = Definition::Expression(expr);
            let name = match name {
                Some(name) => Some(name),
                None if compute::analyze(&c.state, &definition)?.kind == ObjectKind::Number => {
                    let taken = c.taken_names();
                    Some(typed_number_name(|n| taken.contains(n)))
                }
                None => None,
            };
            c.insert_at(id, name, definition)?;
            if chosen {
                c.mark_named(id)?;
            }
            c.dress(id, true)?;
            c.require_result(id)?;
            Ok([id].into_iter().chain(sliders).collect())
        })
    }

    /// Redefiner `id` med et uttrykk; gir id-ene til nye glidere.
    fn replace(&mut self, id: ObjectId, expr: Expr) -> Result<Vec<ObjectId>, GeoError> {
        let name = self.state.get(id)?.name.clone();
        let sliders = self.add_missing_sliders(&expr, Some(&name))?;
        self.redefine(id, Definition::Expression(expr))?;
        self.dress(id, false)?;
        Ok(sliders)
    }

    /// Kommandoer på øverste nivå (`M = Midtpunkt(A, B)`). `None` for andre uttrykk.
    fn input_command(&mut self, expr: &Expr) -> Result<Option<Vec<ObjectId>>, GeoError> {
        let (name, value) = match expr {
            Expr::Assign { name, params: None, value } => (Some(name.clone()), &**value),
            other => (None, other),
        };
        let Expr::Call { name: call, args } = value else { return Ok(None) };
        // --- probability ---
        // `Normal(μ, σ, x)` er en fordeling, ikke en normallinje.
        if distributions::claims(&self.state, call, args)
            // --- dynamics --- `Median` av annet enn tre punkter er statistikk.
            || crate::shapes::declines(&self.state, call, args)
            // --- lists --- `Vektor(P)` er en stedsvektor.
            || vectors::is_call(&self.state, call, args)
        {
            return Ok(None);
        }
        // --- /probability ---
        // --- 3d --- romkommandoer er vanlige uttrykk.
        if !command::is_command(call) || crate::space::claims(&self.state, call, args) {
            return Ok(None);
        }
        if let Some((kind, ids)) = command::graph_command(&self.state, call, args) {
            return self.graph_command(kind, &ids).map(Some);
        }
        // --- inline --- `Skjæring(f, y = 2)`.
        let found = match command::inline_graph_command(&self.state, call, args) {
            Some(Ok(found)) if found.is_empty() => {
                return Err(GeoError::InvalidDefinition("fant ingen punkter"));
            }
            Some(found) => found,
            None => command::interpret(&self.state, call, args),
        };
        let definitions = match found {
            Ok(definitions) => definitions,
            // `Avstand(A, B)` og lignende er også funksjoner i uttrykk.
            Err(e) if expression::is_hook(call) => {
                return match expression::check(&self.state, value) {
                    Ok(_) => Ok(None),
                    Err(_) => Err(e),
                };
            }
            Err(_) if symbolic::takes_over(&self.state, call, args) => return Ok(None),
            Err(e) => return Err(e),
        };
        if let Some(id) = name.as_deref().and_then(|n| self.find(n)) {
            let [definition] = definitions.as_slice() else {
                return Err(GeoError::NameInUse(name.unwrap_or_default()));
            };
            self.redefine(id, definition.clone())?;
            return Ok(Some(vec![id]));
        }
        let mut created = Vec::new();
        for (i, definition) in definitions.into_iter().enumerate() {
            let name = name.clone().filter(|_| i == 0);
            created.extend(self.add_with_companions(name, definition)?);
        }
        Ok(Some(created))
    }

    fn graph_command(
        &mut self,
        kind: GraphKind,
        ids: &[ObjectId],
    ) -> Result<Vec<ObjectId>, GeoError> {
        let (from, to) = DEFAULT_RANGE;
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
            return Err(GeoError::InvalidDefinition("fant ingen punkter"));
        }
        Ok(created)
    }

    /// Endre definisjonen av et objekt til det uttrykket sier. Et nytt navn i uttrykket gir
    /// objektet det navnet.
    pub fn edit_input(&mut self, id: ObjectId, expr: Expr) -> Result<(), GeoError> {
        self.transaction(|c| {
            let old = c.state.get(id)?.name.clone();
            let given = match &expr {
                Expr::Assign { name, .. } => Some(name.clone()),
                _ => None,
            };
            if let Some(new) = given.as_deref().filter(|n| *n != old) {
                c.rename(id, new)?;
            }
            // --- named ---
            if matches!(&expr, Expr::Assign { params: None, .. }) {
                c.mark_named(id)?;
            }
            let name = given.unwrap_or(old);
            let value = match &expr {
                Expr::Assign { params: None, value, .. } => value,
                other => other,
            };
            if let Expr::Call { name: call, args } = value
                && command::is_command(call)
                // --- probability ---
                && !distributions::claims(&c.state, call, args)
                // --- lists ---
                && !vectors::is_call(&c.state, call, args)
                // --- dynamics ---
                && !crate::shapes::declines(&c.state, call, args)
                // --- /probability ---
                // --- 3d ---
                && !crate::space::claims(&c.state, call, args)
            {
                match command::interpret(&c.state, call, args) {
                    Ok(definitions) => {
                        let [definition] = definitions.as_slice() else {
                            return Err(GeoError::InvalidDefinition(
                                "oppgi hvilken løsning du mener",
                            ));
                        };
                        return c.redefine(id, definition.clone());
                    }
                    Err(_) if expression::is_hook(call) => {}
                    Err(_) if symbolic::takes_over(&c.state, call, args) => {}
                    Err(e) => return Err(e),
                }
            }
            let parsed = c.shape(expr, Some(&name))?;
            c.replace(id, parsed.expr)?;
            c.require_result(id)
        })
    }

    /// Kopi av et objekt, med nytt navn.
    pub fn duplicate(&mut self, id: ObjectId) -> Result<ObjectId, GeoError> {
        let object = self.state.get(id)?;
        let (definition, style, slider) =
            (object.definition.clone(), object.style.clone(), object.slider);
        self.transaction(|c| {
            let copy = c.insert(None, definition)?;
            let color = PALETTE[(c.len() - 1) % PALETTE.len()].to_owned();
            c.edit(|state| {
                let object = state.get_mut(copy)?;
                object.style = crate::Style { color, ..style };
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

    /// Lag punktene et forslag gir for grafen `id` i `[from, to]`, som ett angresteg. Punktene
    /// følger med når grafen endres. Punkter som finnes fra før, lages ikke på nytt.
    pub fn apply_suggestion(
        &mut self,
        id: ObjectId,
        suggestion: Suggestion,
        from: f64,
        to: f64,
    ) -> Result<Vec<ObjectId>, GeoError> {
        if !self.suggestions(id).contains(&suggestion) {
            return Err(GeoError::InvalidDefinition("forslaget passer ikke objektet"));
        }
        self.transaction(|c| {
            if suggestion != Suggestion::Intersections {
                return c.graph_points(id, None, suggestion, from, to);
            }
            let others: Vec<ObjectId> = c
                .objects()
                .filter(|o| {
                    o.id != id
                        && c.is_shown(o.id)
                        && matches!(o.definition, Definition::Expression(_))
                        && graph::is_graph(o)
                })
                .map(|o| o.id)
                .collect();
            let mut created = Vec::new();
            for other in others {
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
