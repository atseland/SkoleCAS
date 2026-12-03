//! Tilstanden til ett åpent dokument.

use skolecas_expr::{Expr, ParseContext, parse_with, to_latex, to_text};

use crate::{DrawList, InputResult, ObjectDto, Viewport, grid};

struct Object {
    id: u64,
    expr: Expr,
}

impl Object {
    fn name(&self) -> Option<&str> {
        match &self.expr {
            Expr::Assign { name, .. } => Some(name),
            _ => None,
        }
    }

    fn dto(&self) -> ObjectDto {
        ObjectDto {
            id: self.id,
            name: self.name().map(str::to_owned),
            text: to_text(&self.expr),
            latex: to_latex(&self.expr),
        }
    }
}

#[derive(Default)]
pub struct Session {
    objects: Vec<Object>,
    last_id: u64,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// Navnene som er definert i dokumentet.
    fn context(&self) -> ParseContext {
        let mut ctx = ParseContext::new();
        for object in &self.objects {
            if let Expr::Assign { name, params, .. } = &object.expr {
                match params {
                    Some(_) => ctx.define_function(name.clone()),
                    None => ctx.define_variable(name.clone()),
                }
            }
        }
        ctx
    }

    /// Tolk en inntasting og legg den til. En ny definisjon av et navn erstatter den gamle.
    pub fn eval_input(&mut self, text: &str) -> InputResult {
        let expr = match parse_with(text, &self.context()) {
            Ok(expr) => expr,
            Err(error) => {
                let utf16 = |byte: usize| text.get(..byte).map_or(0, |s| s.encode_utf16().count());
                return InputResult::Error {
                    start: utf16(error.span.start),
                    end: utf16(error.span.end),
                    message: error.message,
                };
            }
        };
        let existing = match &expr {
            Expr::Assign { name, .. } => {
                self.objects.iter().position(|o| o.name() == Some(name.as_str()))
            }
            _ => None,
        };
        let index = match existing {
            Some(index) => {
                self.objects[index].expr = expr;
                index
            }
            None => {
                self.last_id += 1;
                self.objects.push(Object { id: self.last_id, expr });
                self.objects.len() - 1
            }
        };
        InputResult::Ok { object: self.objects[index].dto() }
    }

    pub fn objects(&self) -> Vec<ObjectDto> {
        self.objects.iter().map(Object::dto).collect()
    }

    /// Tegnelisten for en visning. Foreløpig bare rutenett og akser i grafikkvisningene.
    pub fn draw_list(&self, view: &str, vp: &Viewport) -> DrawList {
        match view {
            "graphics" | "graphics2" => grid::grid(vp),
            _ => DrawList::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(session: &mut Session, input: &str) -> ObjectDto {
        match session.eval_input(input) {
            InputResult::Ok { object } => object,
            error => panic!("{input}: {error:?}"),
        }
    }

    #[test]
    fn eval_gives_canonical_text_and_latex() {
        let mut s = Session::new();
        let o = ok(&mut s, "f(x)=2x^2");
        assert_eq!(o.name.as_deref(), Some("f"));
        assert_eq!(o.text, "f(x) = 2*x^2");
        assert_eq!(o.latex, r"f\left(x\right) = 2 x^{2}");
        assert_eq!(s.objects(), vec![o]);
    }

    #[test]
    fn redefinition_replaces_and_defines_names() {
        let mut s = Session::new();
        let first = ok(&mut s, "areal := 5");
        assert_eq!(ok(&mut s, "2areal").text, "2*areal");
        let second = ok(&mut s, "areal = 7");
        assert_eq!(second.id, first.id);
        assert_eq!(s.objects().len(), 2);
        ok(&mut s, "a(x) = x");
        assert_eq!(ok(&mut s, "a(2)").text, "a(2)");
    }

    #[test]
    fn error_positions_are_utf16() {
        let mut s = Session::new();
        let result = s.eval_input("π·# ");
        assert!(matches!(result, InputResult::Error { start: 2, end: 3, .. }), "{result:?}");
        assert!(s.objects().is_empty());
    }

    #[test]
    fn json_shape_matches_the_frontend() {
        let mut s = Session::new();
        let json = serde_json::to_value(s.eval_input("1")).unwrap();
        assert_eq!(json["status"], "ok");
        assert_eq!(json["object"]["text"], "1");
        let vp: Viewport = serde_json::from_str(
            r#"{"xmin":-1,"xmax":1,"ymin":-1,"ymax":1,"widthPx":100,"heightPx":100}"#,
        )
        .unwrap();
        let list = serde_json::to_value(s.draw_list("graphics", &vp)).unwrap();
        assert_eq!(list["items"][0]["type"], "polyline");
        assert!(list["items"][0]["style"]["fillOpacity"].is_number());
        assert!(s.draw_list("cas", &vp).items.is_empty());
    }
}
