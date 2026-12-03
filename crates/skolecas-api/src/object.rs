//! Objektene slik algebrafeltet viser dem.

use skolecas_expr::{Expr, Number, to_latex, to_text};
use skolecas_geo::{Construction, Definition, GeoObject, GeoValue, ObjectKind as Kind, Point2};

use crate::format::{self, Value, decimal_text, number_expr};
use crate::{Cas, ErrorDto, ObjectDto, ObjectKind, SliderDto, ValueDto, cas_engine};

pub(crate) fn kind(object: &GeoObject) -> ObjectKind {
    match object.kind {
        Kind::Point => ObjectKind::Point,
        // Linjer gitt ved en likning vises som likninger.
        Kind::Line if matches!(object.definition, Definition::Expression(_)) => {
            ObjectKind::Equation
        }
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
        // --- 3d ---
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
        // --- conic ---
        Kind::Conic => ObjectKind::Conic,
        // --- matrix ---
        Kind::Matrix => ObjectKind::Matrix,
        // --- locus ---
        Kind::Locus => ObjectKind::Locus,
        // --- dynamics ---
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
        && let Expr::Assign { value, .. } = &mut expr
        && let Expr::Call { args, .. } = &mut **value
    {
        if matches!(
            definition,
            Definition::Root { .. }
                | Definition::Extremum { .. }
                | Definition::GraphIntersection { .. }
        )
            // --- inline ---
            || matches!(definition, Definition::Inline(d) if d.searches_interval())
        {
            args.truncate(args.len().saturating_sub(2));
        }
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
        // --- dynamics --- buer vises med lengden, sektorer med arealet.
        GeoValue::Arc(a) => Value::Number(if a.sector { a.area() } else { a.length() }),
        // --- lists --- en liste med andre objekter har ingen verdilinje.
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

fn circle_equation(c: Point2, r: f64) -> ValueDto {
    let part = |name: char, v: f64| {
        if near_zero(v) {
            (format!("{name}^2"), format!("{name}^{{2}}"))
        } else {
            let inner = format!("{name} {}", term(-v));
            (format!("({inner})^2"), format!(r"\left({inner}\right)^{{2}}"))
        }
    };
    let (x, y) = (part('x', c.x), part('y', c.y));
    let square = decimal_text(r * r);
    ValueDto {
        text: format!("{} + {} = {square}", x.0, y.0),
        latex: format!("{} + {} = {square}", x.1, y.1),
    }
}

// --- conic ---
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
    // --- lists --- ja/nei-svar.
    if object.is_predicate()
        && let GeoValue::Number(v) = object.value
    {
        let word = if v == 0.0 { "usann" } else { "sann" };
        return Some(ValueDto { text: word.to_owned(), latex: format!(r"\text{{{word}}}") });
    }
    // --- /lists ---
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
        // --- conic --- likningen, med mindre den står i definisjonen fra før.
        GeoValue::Conic(c) => {
            crate::conic::decimal(object, c).filter(|v| !equation || !repeats(object, &v.text))
        }
        GeoValue::Polygon(points) => {
            Some(Value::Number(skolecas_geo::geom::signed_area(points).abs()).dto())
        }
        // --- 3d ---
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

pub(crate) fn dto(c: &Construction, object: &GeoObject, cas: &dyn Cas) -> ObjectDto {
    // Alle objekter i konstruksjonen kan skrives; en tom definisjon vil vise at noe er galt.
    let expr = c.definition_expr(object.id).unwrap_or_else(|_| Expr::symbol(object.name.clone()));
    let mut problem = None;
    let (exact_value, decimal) = match cas_engine::answer(object, c.degrees()) {
        // Svaret på en CAS-kommando; tall vises som vanlig i desimalvisningen.
        Some(Ok((exact, decimal))) => {
            let decimal = match object.kind {
                Kind::Number | Kind::Angle => decimal_value(object),
                _ => Some(decimal),
            };
            (Some(exact), decimal)
        }
        Some(Err(message)) => {
            problem = Some(ErrorDto { code: "cas".to_owned(), name: None, message });
            (None, None)
        }
        // --- conic --- standardformen er den eksakte visningen.
        None if object.kind == Kind::Conic => (
            crate::conic::exact(object).filter(|v| {
                !matches!(object.definition, Definition::Expression(_)) || !repeats(object, &v.text)
            }),
            decimal_value(object),
        ),
        None => (cas_engine::exact_value(c, object, cas), decimal_value(object)),
    };
    // --- lists ---
    let boolean = match object.value {
        GeoValue::Number(v) if object.is_predicate() => truth(v),
        _ => None,
    };
    let exact_value = exact_value.filter(|_| !object.is_predicate());
    // --- /lists ---
    let slider = object.slider.and_then(|s| {
        let value = object.value.as_number()?;
        Some(SliderDto { value, min: s.min, max: s.max, step: s.step })
    });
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
        // --- dynamics ---
        color: c.color_of(object.id).unwrap_or_else(|| object.style.color.clone()),
        line_width: object.style.line_thickness,
        exact: object.style.exact,
        exact_value,
        decimal_value: decimal,
        slider,
        error: problem,
        pending: c.is_pending(object.id),
        // --- conic ---
        conic: crate::conic::info(object),
        // --- vector form ---
        vector_form: c.vector_form(object.id),
        // --- lists ---
        boolean,
        // --- dynamics ---
        trace: object.style.look.trace,
        // --- grafsøk ---
        searched: c.search_limit(object.id),
        incomplete: object.search_incomplete(),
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
