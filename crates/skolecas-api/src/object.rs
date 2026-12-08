//! Objektene slik algebrafeltet viser dem.

use skolecas_expr::msg;
use skolecas_expr::{Expr, Message, Number, to_latex, to_text};
use skolecas_geo::{Construction, Definition, GeoObject, GeoValue, ObjectKind as Kind, Point2};

use crate::cas_engine::SymbolicCas;
use crate::flow::NoGraph;
use crate::format::{self, Value, decimal_text, number_expr};
use crate::{
    ErrorDto, Extremum, ObjectDto, ObjectKind, ResultLine, ResultSign, SliderDto, ValueDto,
    cas_engine, result,
};

/// Typen slik algebrafeltet og skjermleseren viser objektet.
pub(crate) fn kind(object: &GeoObject) -> ObjectKind {
    match object.kind {
        // Unntaket fra [`type_of`]: en linje gitt ved en likning vises som likningen den er skrevet.
        Kind::Line if matches!(object.definition, Definition::Expression(_)) => {
            ObjectKind::Equation
        }
        other => type_of(other),
    }
}

/// Typen motoren regner med, og som et eget verktøy krever av det som velges.
pub(crate) fn type_of(kind: Kind) -> ObjectKind {
    match kind {
        Kind::Point => ObjectKind::Point,
        Kind::Line => ObjectKind::Line,
        Kind::Segment => ObjectKind::Segment,
        Kind::Ray => ObjectKind::Ray,
        Kind::Circle => ObjectKind::Circle,
        Kind::Polygon => ObjectKind::Polygon,
        Kind::Vector => ObjectKind::Vector,
        Kind::Number => ObjectKind::Number,
        Kind::Angle => ObjectKind::Angle,
        Kind::Function => ObjectKind::Function,
        Kind::Equation => ObjectKind::Equation,
        Kind::Inequality => ObjectKind::Inequality,
        Kind::Curve => ObjectKind::Curve,
        Kind::List => ObjectKind::List,
        Kind::Text => ObjectKind::Text,
        Kind::Point3 => ObjectKind::Point3,
        Kind::Vector3 => ObjectKind::Vector3,
        Kind::Line3 => ObjectKind::Line3,
        Kind::Segment3 => ObjectKind::Segment3,
        Kind::Plane => ObjectKind::Plane,
        Kind::Sphere => ObjectKind::Sphere,
        Kind::Circle3 => ObjectKind::Circle3,
        Kind::Polygon3 => ObjectKind::Polygon3,
        Kind::Solid => ObjectKind::Solid,
        Kind::Surface => ObjectKind::Surface,
        Kind::Curve3 => ObjectKind::Curve3,
        Kind::Conic => ObjectKind::Conic,
        Kind::Matrix => ObjectKind::Matrix,
        Kind::Locus => ObjectKind::Locus,
        Kind::Arc => ObjectKind::Arc,
        Kind::Sector => ObjectKind::Sector,
    }
}

/// Verdien av et uttrykk som er et tall skrevet rett ut (`3`, `-0.5`, `30°`).
fn written(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) => true,
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg | skolecas_expr::UnaryOp::Degree, expr } => {
            written(expr)
        }
        Expr::Tuple(v) | Expr::List(v) => v.iter().all(written),
        _ => false,
    }
}

/// Definisjonen som LaTeX. Lange desimaltall i kommandoer kortes ned, og intervallet grafpunkter
/// søkes i, utelates.
fn latex(definition: &Definition, mut expr: Expr) -> String {
    if !matches!(definition, Definition::Expression(_) | Definition::FreePoint { .. })
        && let Expr::Assign { pieces, .. } = &mut expr
        && let [piece] = pieces.as_mut_slice()
        && let Expr::Call { args, .. } = &mut piece.value
    {
        args.truncate(args.len().saturating_sub(definition.interval_arguments()));
        for a in args {
            shorten(a);
        }
    }
    to_latex(&expr)
}

fn shorten(expr: &mut Expr) {
    match expr {
        Expr::Number(Number::Decimal { value, text }) if text.len() > 8 => {
            *expr = number_expr(*value, 4);
        }
        Expr::Unary { expr, .. } => shorten(expr),
        _ => {}
    }
}

fn value_of(value: &GeoValue) -> Option<Value> {
    Some(match value {
        GeoValue::Number(n) => Value::Number(*n),
        GeoValue::Point(p) => point(*p),
        // Buer vises med lengden, sektorer med arealet.
        GeoValue::Arc(a) => Value::Number(if a.sector { a.area() } else { a.length() }),
        // En liste med andre objekter har ingen verdilinje.
        GeoValue::List(items) => Value::List(items.iter().map(value_of).collect::<Option<_>>()?),
        GeoValue::Segment { start, end } => Value::Number(start.distance(*end)),
        GeoValue::Vector { start, end } => point(*end - *start),
        GeoValue::Undefined => Value::Number(f64::NAN),
        _ => return None,
    })
}

fn point(p: Point2) -> Value {
    Value::Tuple(vec![Value::Number(p.x), Value::Number(p.y)])
}

fn plain(text: String) -> ValueDto {
    ValueDto { latex: text.clone(), text }
}

/// `+ 3` eller `- 3`.
fn term(v: f64) -> String {
    let sign = if v < 0.0 { '-' } else { '+' };
    format!("{sign} {}", decimal_text(v.abs()))
}

fn near_zero(v: f64) -> bool {
    v.abs() < 1e-12
}

fn line_equation(origin: Point2, dir: Point2) -> Option<String> {
    let d = dir.unit()?;
    if near_zero(d.x) {
        return Some(format!("x = {}", decimal_text(origin.x)));
    }
    let slope = d.y / d.x;
    let intercept = origin.y - slope * origin.x;
    Some(if near_zero(slope) {
        format!("y = {}", decimal_text(intercept))
    } else {
        let head = match decimal_text(slope).as_str() {
            "1" => "x".to_owned(),
            "-1" => "-x".to_owned(),
            other => format!("{other}x"),
        };
        if near_zero(intercept) {
            format!("y = {head}")
        } else {
            format!("y = {head} {}", term(intercept))
        }
    })
}

pub(crate) fn circle_equation(c: Point2, r: f64) -> ValueDto {
    let offset =
        |name: &str, v: f64| (!near_zero(v)).then(|| plain(format!("{name} {}", term(-v))));
    circle_form(offset("x", c.x), offset("y", c.y), plain(decimal_text(r * r)))
}

/// Sirkellikningen `(x - a)^2 + (y - b)^2 = r^2`, den ene formen alle steder bruker. `x` og `y` er
/// leddene i parentesene (`x - 2`), eller `None` når sentrum ligger på aksen (`x^2`); `square` er
/// høyresiden.
pub(crate) fn circle_form(x: Option<ValueDto>, y: Option<ValueDto>, square: ValueDto) -> ValueDto {
    let part = |name: char, inner: Option<ValueDto>| match inner {
        None => (format!("{name}^2"), format!("{name}^{{2}}")),
        Some(inner) => (
            format!("({})^2", inner.text),
            format!("{}^{{2}}", skolecas_expr::fenced("(", ")", &inner.latex)),
        ),
    };
    let (x, y) = (part('x', x), part('y', y));
    ValueDto {
        text: format!("{} + {} = {}", x.0, y.0, square.text),
        latex: format!("{} + {} = {}", x.1, y.1, square.latex),
    }
}

/// Er `text` den innskrevne likningen, bare skrevet på nytt?
fn repeats(object: &GeoObject, text: &str) -> bool {
    let Some(typed) = object.definition.expr() else { return false };
    skolecas_expr::parse(text).is_ok_and(|e| to_text(&e) == to_text(typed))
}

/// Det som vises under definisjonen: verdien når den ikke står der fra før.
pub(crate) fn decimal_value(object: &GeoObject) -> Option<ValueDto> {
    let written_out = match &object.definition {
        Definition::FreePoint { .. } => true,
        // `30°` vises også i radianer når det er valgt.
        Definition::Expression(e) => {
            written(e) && !(format::radians() && object.kind == Kind::Angle)
        }
        _ => false,
    };
    if written_out {
        return None;
    }
    // Ja/nei-svar.
    if object.is_predicate()
        && let GeoValue::Number(v) = object.value
    {
        let word = if v == 0.0 { msg!("word.false") } else { msg!("word.true") }.localized();
        return Some(ValueDto { latex: format!(r"\text{{{word}}}"), text: word });
    }
    if object.kind.is_sampled() || object.kind == Kind::Text {
        return (!object.value.is_defined()).then(|| Value::Number(f64::NAN).dto());
    }
    let equation = matches!(object.definition, Definition::Expression(_));
    match &object.value {
        GeoValue::Angle(a) if format::radians() => {
            let value = Value::Number(a.radians).dto();
            Some(ValueDto {
                text: format!("{} rad", value.text),
                latex: format!(r"{}\,\text{{rad}}", value.latex),
            })
        }
        GeoValue::Angle(a) => {
            let degrees = decimal_text(a.radians.to_degrees());
            Some(ValueDto { text: format!("{degrees}°"), latex: format!(r"{degrees}^{{\circ}}") })
        }
        GeoValue::Line(_) if equation => None,
        GeoValue::Line(l) => line_equation(l.origin, l.dir).map(plain),
        GeoValue::Ray { .. } => None,
        GeoValue::Circle { center, radius } => Some(circle_equation(*center, *radius)),
        // Likningen, med mindre den står i definisjonen fra før.
        GeoValue::Conic(c) => {
            crate::conic::decimal(object, c).filter(|v| !equation || !repeats(object, &v.text))
        }
        GeoValue::Polygon(points) => {
            Some(Value::Number(skolecas_geo::geom::signed_area(points).abs()).dto())
        }
        value @ GeoValue::Space(_) => {
            let typed = matches!(
                &object.definition,
                Definition::Expression(Expr::Equation { .. } | Expr::Assign { .. })
            );
            crate::space::value_text(value, typed)
        }
        other => value_of(other).map(|v| v.dto()),
    }
}

/// Svaret på et ja/nei-spørsmål med verdien `v`; NaN er ikke noe svar.
fn truth(v: f64) -> Option<bool> {
    (!v.is_nan()).then_some(v != 0.0)
}

/// Topp- eller bunnpunkt, for et punkt funnet som ekstremalpunkt på en graf: grafen ligger
/// henholdsvis under og over punktet på begge sider.
fn extremum(c: &Construction, object: &GeoObject) -> Option<Extremum> {
    let Definition::Extremum { object: graph, .. } = &object.definition else { return None };
    let GeoValue::Point(p) = &object.value else { return None };
    // Er grafen flat nær punktet, må det sammenliknes lenger ut.
    [1e-6, 1e-4, 1e-2].into_iter().find_map(|step: f64| {
        let step = step * p.x.abs().max(1.0);
        let side = |x: f64| c.eval_function(*graph, &[x]).map(|y| y - p.y);
        match (side(p.x - step)?, side(p.x + step)?) {
            (left, right) if left < 0.0 && right < 0.0 => Some(Extremum::Max),
            (left, right) if left > 0.0 && right > 0.0 => Some(Extremum::Min),
            _ => None,
        }
    })
}

/// Linjene under definisjonen, i formen objektet er satt til. Ja/nei-svar skrives av
/// grensesnittet, på språket som er valgt.
fn result_lines(
    object: &GeoObject,
    exact: Option<&ValueDto>,
    expr: Option<&Expr>,
    decimal: Option<&ValueDto>,
) -> Vec<ResultLine> {
    if object.is_predicate() {
        return Vec::new();
    }
    // Likninger står etter en pil, så det ikke blir to likhetstegn.
    let statement = expr.is_some_and(result::is_statement)
        || matches!(
            object.kind,
            Kind::Line
                | Kind::Circle
                | Kind::Conic
                | Kind::Line3
                | Kind::Circle3
                | Kind::Plane
                | Kind::Sphere
        );
    let alone = |d: &ValueDto| vec![result::decimal(exact, d.clone(), statement)];
    if !object.style.exact {
        return decimal.map(alone).unwrap_or_default();
    }
    let sign = if statement { ResultSign::Gives } else { ResultSign::Equals };
    match (exact, expr) {
        (Some(value), Some(expr)) => result::exact(sign, value.clone(), expr, || decimal.cloned()),
        (Some(value), None) => vec![result::line(sign, value.clone())],
        // Når det eksakte ikke har noen annen form enn definisjonen (`sin(30)`, `1/3`), eller
        // objektet ikke har noen, står desimalverdien.
        (None, _) => decimal.map(alone).unwrap_or_default(),
    }
}

/// Forklaringen under en likning uten løsninger, skrevet i algebrafeltet.
fn solve_note(c: &Construction, object: &GeoObject, cas: &SymbolicCas) -> Option<Message> {
    let answer = object.symbolic_result()?.ok()?;
    let Definition::Expression(question) = &object.definition else { return None };
    crate::solve_note::empty_solution(question, answer, |complex| {
        cas.evaluate(crate::CasMode::Exact, &complex, &cas_engine::definitions(c)).ok()
    })
}

pub(crate) fn dto(c: &Construction, object: &GeoObject, cas: &SymbolicCas) -> ObjectDto {
    // Alle objekter i konstruksjonen kan skrives; en tom definisjon vil vise at noe er galt.
    let expr = c.definition_expr(object.id).unwrap_or_else(|_| Expr::symbol(object.name.clone()));
    let mut problem = None;
    // Det eksakte svaret som uttrykk; kjeglesnitt har bare teksten.
    let mut exact_expr = None;
    let (exact_value, decimal) = match cas_engine::answer(object, c.degrees()) {
        // Svaret på en CAS-kommando; tall vises som vanlig i desimalvisningen.
        Some(Ok((exact, decimal))) => {
            let decimal = match object.kind {
                Kind::Number | Kind::Angle => decimal_value(object),
                _ => Some(decimal),
            };
            let value = cas_engine::shown(&exact);
            exact_expr = Some(exact);
            (Some(value), decimal)
        }
        Some(Err(message)) => {
            problem = Some(ErrorDto::from(message.clone()));
            (None, None)
        }
        // En eldre fil kan ha intervallet som argument; objektet beholdes uten verdi.
        None if object.definition.removed_interval() => {
            problem = Some(ErrorDto::from(skolecas_expr::msg!("cas.intervalRemoved")));
            (None, None)
        }
        // Standardformen er den eksakte visningen.
        None if object.kind == Kind::Conic => (
            crate::conic::exact(object).filter(|v| {
                !matches!(object.definition, Definition::Expression(_)) || !repeats(object, &v.text)
            }),
            decimal_value(object),
        ),
        None => {
            exact_expr = cas_engine::exact_value(c, object, cas);
            (exact_expr.as_ref().map(cas_engine::shown), decimal_value(object))
        }
    };
    let boolean = match object.value {
        GeoValue::Number(v) if object.is_predicate() => truth(v),
        _ => None,
    };
    let exact_value = exact_value.filter(|_| !object.is_predicate());
    let result = result_lines(object, exact_value.as_ref(), exact_expr.as_ref(), decimal.as_ref());
    let slider = object.slider.and_then(|s| {
        let value = object.value.as_number()?;
        Some(SliderDto { value, min: s.min, max: s.max, step: s.step })
    });
    let no_graph = crate::flow::no_graph(c, object);
    ObjectDto {
        id: object.id.0,
        name: Some(object.name.clone()),
        kind: kind(object),
        text: to_text(&expr),
        // Punkter og glidertall er verdier og avrundes i visningen; teksten er uendret.
        latex: latex(
            &object.definition,
            if matches!(object.definition, Definition::FreePoint { .. }) || slider.is_some() {
                format::rounded_expr(&expr)
            } else {
                expr.clone()
            },
        ),
        visible: object.style.visible,
        color: c.color_of(object.id).unwrap_or_else(|| object.style.color.clone()),
        line_width: object.style.line_thickness,
        exact: object.style.exact,
        exact_value,
        decimal_value: decimal,
        result,
        extremum: extremum(c, object),
        slider,
        error: problem,
        pending: c.is_pending(object.id),
        conic: crate::conic::info(object),
        vector_form: c.vector_form(object.id),
        boolean,
        trace: object.style.look.trace,
        searched: c.search_limit(object.id),
        incomplete: object.search_incomplete(),
        approximate: object.search_approximate(),
        no_values: no_graph == Some(NoGraph::NoValues),
        too_heavy: no_graph == Some(NoGraph::TooHeavy),
        note: solve_note(c, object, cas).map(Into::into),
    }
}

#[cfg(test)]
mod truth_tests {
    use super::truth;

    #[test]
    fn not_a_number_is_not_true() {
        assert_eq!(truth(f64::NAN), None);
        assert_eq!(truth(0.0), Some(false));
        assert_eq!(truth(1.0), Some(true));
    }
}
