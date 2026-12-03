//! Dynamisk farge og kommandoene som endrer objekter i stedet for å lage nye: `Farge`, `Vis`,
//! `Skjul` og `SettVerdi`. Hver av dem er ett angresteg.
//!
//! En dynamisk farge er uttrykk som regnes ut når objektet tegnes. Som synlighetsvilkåret er de
//! ikke en avhengighet: slettes et objekt de viser til, får objektet den faste fargen sin igjen.

use serde::{Deserialize, Serialize};
use skolecas_expr::{Expr, eval_f64};

use crate::construction::{GeoObject, State};
use crate::expression::{self, GeoEnv};
use crate::{Construction, Definition, GeoError, ObjectId, ObjectKind};

/// Hvordan fargen regnes ut. Kanalene er tall fra 0 til 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorRule {
    /// Fargetonen; tall utenfor `[0, 1)` går rundt fargesirkelen.
    Hue(Expr),
    /// Rødt, grønt og blått; tall utenfor `[0, 1]` kappes.
    Rgb(Box<[Expr; 3]>),
}

impl ColorRule {
    /// Ett uttrykk er fargetonen, tre er rødt, grønt og blått.
    pub fn from_channels(mut channels: Vec<Expr>) -> Option<ColorRule> {
        match channels.len() {
            1 => channels.pop().map(ColorRule::Hue),
            3 => <[Expr; 3]>::try_from(channels).ok().map(|c| ColorRule::Rgb(Box::new(c))),
            _ => None,
        }
    }

    pub fn channels(&self) -> &[Expr] {
        match self {
            ColorRule::Hue(h) => std::slice::from_ref(h),
            ColorRule::Rgb(c) => c.as_slice(),
        }
    }

    pub(crate) fn channels_mut(&mut self) -> &mut [Expr] {
        match self {
            ColorRule::Hue(h) => std::slice::from_mut(h),
            ColorRule::Rgb(c) => c.as_mut_slice(),
        }
    }
}

fn hex([r, g, b]: [f64; 3]) -> String {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

/// Fargetonen med fast metning og lyshet, valgt så fargen synes på lys og mørk bunn.
fn of_hue(hue: f64) -> [f64; 3] {
    const SATURATION: f64 = 0.75;
    const LIGHTNESS: f64 = 0.45;
    let chroma = (1.0 - (2.0 * LIGHTNESS - 1.0f64).abs()) * SATURATION;
    let sector = hue.rem_euclid(1.0) * 6.0;
    let second = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match sector as u8 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let base = LIGHTNESS - chroma / 2.0;
    [r + base, g + base, b + base]
}

/// Fargen objektet har nå: den dynamiske når den lar seg regne ut, ellers den faste.
pub(crate) fn color(state: &State, object: &GeoObject) -> String {
    let computed = object.style.look.color_rule.as_ref().and_then(|rule| {
        let env = GeoEnv::new(state);
        let eval = |e: &Expr| eval_f64(e, &env).ok().filter(|v| v.is_finite());
        Some(match rule {
            ColorRule::Hue(h) => hex(of_hue(eval(h)?)),
            ColorRule::Rgb(c) => hex([eval(&c[0])?, eval(&c[1])?, eval(&c[2])?]),
        })
    });
    computed.unwrap_or_else(|| object.style.color.clone())
}

/// Fargenavnene på bokmål, nynorsk og engelsk.
const NAMED: &[(&[&str], &str)] = &[
    (&["svart", "sort", "black"], "#000000"),
    (&["hvit", "kvit", "white"], "#ffffff"),
    (&["rød", "raud", "red"], "#d62828"),
    (&["grønn", "grøn", "green"], "#2a7f3f"),
    (&["blå", "blue"], "#1d4ed8"),
    (&["gul", "yellow"], "#eab308"),
    (&["oransje", "orange"], "#e8700a"),
    (&["lilla", "fiolett", "purple", "violet"], "#7e22ce"),
    (&["rosa", "pink"], "#db2777"),
    (&["magenta"], "#c026d3"),
    (&["brun", "brown"], "#8b5a2b"),
    (&["grå", "gray", "grey"], "#6b7280"),
    (&["turkis", "turquoise", "cyan"], "#0f7c85"),
];

/// `#rrggbb` fra et fargenavn, `#rgb` eller `#rrggbb`.
pub fn parse_color(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    if let Some((_, value)) = NAMED.iter().find(|(names, _)| names.contains(&text.as_str())) {
        return Some((*value).to_owned());
    }
    let digits = text.strip_prefix('#').filter(|d| d.chars().all(|c| c.is_ascii_hexdigit()))?;
    match digits.len() {
        6 => Some(text),
        3 => Some(digits.chars().fold("#".to_owned(), |mut out, c| {
            out.extend([c, c]);
            out
        })),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Color,
    Show,
    Hide,
    SetValue,
}

const ACTIONS: &[(&str, Action)] = &[
    ("Farge", Action::Color),
    ("SetColor", Action::Color),
    ("Vis", Action::Show),
    ("Show", Action::Show),
    ("Skjul", Action::Hide),
    ("Hide", Action::Hide),
    ("SettVerdi", Action::SetValue),
    ("SetValue", Action::SetValue),
];

fn action(name: &str) -> Option<Action> {
    ACTIONS.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

pub(crate) fn is_action(name: &str) -> bool {
    action(name).is_some()
}

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    ACTIONS.iter().map(|(n, _)| *n)
}

fn wrong(command: &str, expected: &'static str, count: usize) -> GeoError {
    let found = match count {
        1 => "ett argument".to_owned(),
        n => format!("{n} argumenter"),
    };
    GeoError::Arguments { command: command.to_owned(), expected, found }
}

impl Construction {
    /// Fargen objektet tegnes med akkurat nå.
    pub fn color_of(&self, id: ObjectId) -> Option<String> {
        self.state.objects.get(&id).map(|o| color(&self.state, o))
    }

    /// Sett eller fjern den dynamiske fargen.
    pub fn set_color_rule(
        &mut self,
        id: ObjectId,
        rule: Option<ColorRule>,
    ) -> Result<(), GeoError> {
        for channel in rule.iter().flat_map(ColorRule::channels) {
            expression::check_numeric(&self.state, channel)?;
        }
        self.edit(|state| {
            state.get_mut(id)?.style.look.color_rule = rule;
            Ok(())
        })
    }

    fn named_object(&self, command: &str, arg: &Expr) -> Result<ObjectId, GeoError> {
        match arg {
            Expr::Symbol(name) => Ok(self.state.by_name(name)?.id),
            _ => Err(GeoError::Arguments {
                command: command.to_owned(),
                expected: "navnet på et objekt",
                found: "et uttrykk".to_owned(),
            }),
        }
    }

    /// Utfør en handlingskommando. `None` for andre uttrykk. Gir objektene som ble endret.
    pub(crate) fn input_action(&mut self, expr: &Expr) -> Option<Result<Vec<ObjectId>, GeoError>> {
        let (assigned, value) = match expr {
            Expr::Assign { params: None, value, .. } => (true, &**value),
            other => (false, other),
        };
        let Expr::Call { name, args } = value else { return None };
        let found = action(name)?;
        if assigned {
            return Some(Err(GeoError::InvalidDefinition(
                "kommandoen endrer objekter og lager ikke noe som kan få et navn",
            )));
        }
        Some(self.perform(name, found, args))
    }

    fn perform(
        &mut self,
        name: &str,
        action: Action,
        args: &[Expr],
    ) -> Result<Vec<ObjectId>, GeoError> {
        match action {
            Action::Show | Action::Hide => {
                if args.is_empty() {
                    return Err(wrong(name, "ett eller flere objekter", 0));
                }
                let ids = args
                    .iter()
                    .map(|a| self.named_object(name, a))
                    .collect::<Result<Vec<_>, _>>()?;
                for id in &ids {
                    self.set_visible(*id, action == Action::Show)?;
                }
                Ok(ids)
            }
            Action::Color => {
                const EXPECTED: &str =
                    "et objekt og et fargenavn, en fargetone, eller rødt, grønt og blått";
                let [target, rest @ ..] = args else { return Err(wrong(name, EXPECTED, 0)) };
                let id = self.named_object(name, target)?;
                if let [Expr::Text(text)] = rest {
                    let color = parse_color(text).ok_or_else(|| {
                        GeoError::InvalidExpression(format!(
                            "«{text}» er ikke en kjent farge; skriv for eksempel \"rød\" eller \
                             \"#1d4ed8\""
                        ))
                    })?;
                    let mut style = self.state.get(id)?.style.clone();
                    style.color = color;
                    style.look.color_rule = None;
                    self.set_style(id, style)?;
                } else {
                    let rule = ColorRule::from_channels(rest.to_vec())
                        .ok_or_else(|| wrong(name, EXPECTED, args.len()))?;
                    self.set_color_rule(id, Some(rule))?;
                }
                Ok(vec![id])
            }
            Action::SetValue => {
                const EXPECTED: &str = "et fritt tall eller punkt og den nye verdien";
                let [target, value] = args else { return Err(wrong(name, EXPECTED, args.len())) };
                let id = self.named_object(name, target)?;
                let object = self.state.get(id)?;
                if matches!(object.definition, Definition::FreePoint { .. }) {
                    let Expr::Tuple(items) = value else { return Err(wrong(name, EXPECTED, 2)) };
                    let [x, y] = items.as_slice() else { return Err(wrong(name, EXPECTED, 2)) };
                    let (x, y) = (self.eval(x)?, self.eval(y)?);
                    self.drag_point(id, x, y)?;
                } else {
                    let angle = object.kind == ObjectKind::Angle;
                    let mut v = self.eval(value)?;
                    // I gradmodus er et tall uten gradtegn i grader.
                    let written =
                        matches!(value, Expr::Unary { op: skolecas_expr::UnaryOp::Degree, .. });
                    if angle && self.degrees() && !written {
                        v = v.to_radians();
                    }
                    self.set_number(id, v)?;
                }
                Ok(vec![id])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_by_name_and_hex() {
        assert_eq!(parse_color("Rød").as_deref(), Some("#d62828"));
        assert_eq!(parse_color("raud"), parse_color("red"));
        assert_eq!(parse_color("#AbC").as_deref(), Some("#aabbcc"));
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("blåbær"), None);
        assert_eq!(hex(of_hue(0.0)), hex(of_hue(1.0)));
        assert_ne!(hex(of_hue(0.0)), hex(of_hue(0.5)));
    }

    #[test]
    fn commands_change_objects_as_one_undo_step() {
        let mut c = Construction::new();
        let run = |c: &mut Construction, text: &str| {
            let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
            c.input(expr)
        };
        let a = run(&mut c, "a = 0").unwrap()[0];
        let p = run(&mut c, "P = (1, 2)").unwrap()[0];
        let q = run(&mut c, "Q = (3, 2)").unwrap()[0];
        assert_eq!(run(&mut c, "Farge(P, \"blå\")").unwrap(), [p]);
        assert_eq!(c.color_of(p).unwrap(), "#1d4ed8");
        run(&mut c, "Farge(P, a/5, 0, 1 - a/5)").unwrap();
        assert_eq!(c.color_of(p).unwrap(), "#0000ff");
        run(&mut c, "SettVerdi(a, 5)").unwrap();
        assert_eq!(c.color_of(p).unwrap(), "#ff0000");
        c.rename(a, "t").unwrap();
        assert_eq!(c.color_of(p).unwrap(), "#ff0000");
        c.delete(a).unwrap();
        assert_eq!(c.color_of(p).unwrap(), "#1d4ed8");
        run(&mut c, "Skjul(P, Q)").unwrap();
        assert!(!c.is_shown(p) && !c.is_shown(q));
        assert!(c.undo());
        assert!(c.is_shown(p) && c.is_shown(q));
        run(&mut c, "SettVerdi(Q, (0, -1))").unwrap();
        assert_eq!(c.value(q).unwrap().as_point().unwrap().y, -1.0);
        for bad in ["Farge(P, \"tull\")", "Farge(P)", "Vis(2)", "x1 = Vis(P)", "SettVerdi(P, 3)"] {
            assert!(run(&mut c, bad).is_err(), "{bad}");
        }
        assert!(c.parse("Vis = 3").map_or(true, |e| c.scratch().input(e).is_err()));
    }
}
