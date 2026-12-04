//! Tegnelisten som SVG. All utregning skjer her, så filen blir lik på alle plattformer; PNG
//! lages ved å tegne denne filen i ønsket oppløsning.

use crate::contract::{KNOB_PX, POINT_LABEL_PX};
use crate::shapes::{self, Marker};
use std::fmt::Write;

use skolecas_geo::PointStyle;

use crate::{DrawItem, DrawList, Style, Viewport};

/// Blekkfargen i det lyse temaet: skriften i eksporterte filer, og fargen når navnet ikke kjennes.
pub(crate) const INK: &str = "#1b2430";

/// Fargene i det lyse temaet; navnene er CSS-variablene i grensesnittet.
const PALETTE: [(&str, &str); 14] = [
    ("--surface", "#ffffff"),
    ("--ink", INK),
    ("--grid", "#e6eaf0"),
    ("--grid-minor", "#f1f3f7"),
    ("--axis", "#3a4657"),
    ("--axis-label", "#566275"),
    ("--obj-1", "#0f7c85"),
    ("--obj-2", "#c94028"),
    ("--obj-3", "#8c47e1"),
    ("--obj-4", "#740666"),
    ("--obj-5", "#1337a9"),
    ("--obj-6", "#363f08"),
    ("--geo-ink", "#2b3443"),
    ("--geo-dependent", "#586577"),
];

const FONT: &str = "system-ui, -apple-system, 'Segoe UI', sans-serif";

/// En farge som trygt kan skrives inn i filen.
pub(crate) fn color(name: &str) -> &str {
    if let Some((_, value)) = PALETTE.iter().find(|(n, _)| *n == name) {
        return value;
    }
    if skolecas_geo::hex_digits(name).is_some() { name } else { INK }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Koordinat med to desimaler. Verdier langt utenfor bildet klippes, så filen ikke blir ugyldig.
fn n(v: f64) -> String {
    let v = if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 };
    let text = format!("{v:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

struct Canvas<'a> {
    vp: &'a Viewport,
    out: String,
}

impl Canvas<'_> {
    fn at(&self, p: [f64; 2]) -> (f64, f64) {
        shapes::pixel(self.vp, p)
    }

    fn path(&self, points: &[[f64; 2]], closed: bool) -> String {
        let pixels: Vec<(f64, f64)> = points.iter().map(|p| self.at(*p)).collect();
        let mut d = line(&pixels);
        if closed {
            d.push('Z');
        }
        d
    }

    fn element(&mut self, tag: &str, attributes: &str, object: Option<u64>) {
        let object = object.map(|id| format!(r#" data-object="{id}""#)).unwrap_or_default();
        let _ = writeln!(self.out, "<{tag} {attributes}{object}/>");
    }

    fn text(&mut self, (x, y): (f64, f64), content: &str, size: f64, paint: &str) {
        let _ = writeln!(
            self.out,
            r#"<text x="{}" y="{}" font-size="{}" fill="{}" stroke="{}" stroke-width="{}" paint-order="stroke">{}</text>"#,
            n(x),
            n(y),
            n(size),
            color(paint),
            shapes::PAPER,
            shapes::HALO_PX,
            escape(content),
        );
    }

    fn point(&mut self, shape: PointStyle, pos: [f64; 2], style: &Style, object: Option<u64>) {
        let (x, y) = self.at(pos);
        let r = f64::from(style.point_size) / 2.0;
        let paint = color(&style.color);
        let circle = format!(r#"cx="{}" cy="{}" r="{}""#, n(x), n(y), n(r));
        let (paper, width) = (shapes::PAPER, shapes::MARKER_STROKE_PX);
        let (tag, attributes) = match shapes::marker(shape, (x, y), r) {
            Marker::Disc => ("circle", format!(r#"{circle} fill="{paint}""#)),
            Marker::Ring => (
                "circle",
                format!(r#"{circle} fill="{paper}" stroke="{paint}" stroke-width="{width}""#),
            ),
            Marker::Cross(strokes) => {
                let d: String = strokes.iter().map(|ends| line(ends)).collect();
                let rest = format!(r#"fill="none" stroke="{paint}" stroke-width="{width}""#);
                ("path", format!(r#"d="{d}" {rest}"#))
            }
            Marker::Corners(corners) => {
                ("path", format!(r#"d="{}Z" fill="{paint}""#, line(&corners)))
            }
        };
        self.element(tag, &attributes, object);
    }

    fn point_label(&mut self, pos: [f64; 2], style: &Style, label: Option<&str>) {
        if let Some(label) = label {
            let at = shapes::label_at(self.at(pos), f64::from(style.point_size) / 2.0);
            self.text(at, label, POINT_LABEL_PX, &style.color);
        }
    }

    fn item(&mut self, item: &DrawItem) {
        match item {
            DrawItem::Background { color: paint } => {
                let attributes = format!(r#"width="100%" height="100%" fill="{}""#, color(paint));
                self.element("rect", &attributes, None);
            }
            DrawItem::Polyline { points, style, object } => {
                let d = self.path(points, false);
                let attributes = format!(r#"d="{d}" fill="none"{}"#, stroke(style));
                self.element("path", &attributes, *object);
            }
            DrawItem::Polygon { points, style, object } => {
                let d = self.path(points, true);
                let attributes = format!(r#"d="{d}"{}{}"#, fill(style), stroke(style));
                self.element("path", &attributes, *object);
            }
            DrawItem::Dots { points, style, object } => {
                for p in points {
                    let (x, y) = self.at(*p);
                    let attributes = format!(
                        r#"cx="{}" cy="{}" r="{}" fill="{}" fill-opacity="{}""#,
                        n(x),
                        n(y),
                        n(f64::from(style.point_size) * shapes::DOT_RADIUS),
                        color(&style.color),
                        shapes::DOT_OPACITY
                    );
                    self.element("circle", &attributes, Some(*object));
                }
            }
            DrawItem::Ghost { items, object } => {
                let opacity = shapes::GHOST_OPACITY;
                let _ = writeln!(self.out, r#"<g opacity="{opacity}" data-trace="{object}">"#);
                for item in items {
                    self.item(item);
                }
                self.out.push_str("</g>\n");
            }
            DrawItem::Region { rings, style, object } => {
                let d: String = rings.iter().map(|r| self.path(r, true)).collect();
                let attributes = format!(r#"class="region" d="{d}"{}"#, fill(style));
                self.element("path", &attributes, *object);
            }
            DrawItem::Circle { center, radius, style, object } => {
                let (x, y) = self.at(*center);
                let (rx, ry) = shapes::radii(self.vp, *radius);
                let attributes = format!(
                    r#"cx="{}" cy="{}" rx="{}" ry="{}"{}{}"#,
                    n(x),
                    n(y),
                    n(rx),
                    n(ry),
                    fill(style),
                    stroke(style)
                );
                self.element("ellipse", &attributes, *object);
            }
            DrawItem::Point { pos, style, label, object, .. } => {
                self.point(PointStyle::Dot, *pos, style, *object);
                self.point_label(*pos, style, label.as_deref());
            }
            DrawItem::Marker { pos, shape, style, label, object, .. } => {
                self.point(*shape, *pos, style, *object);
                self.point_label(*pos, style, label.as_deref());
            }
            DrawItem::Text { pos, text, style } => {
                let at = self.at(*pos);
                self.text(at, text, f64::from(style.point_size), &style.color);
            }
            DrawItem::TextBox { pos, plain, style, .. } => {
                let at = self.at(*pos);
                self.text(at, plain, f64::from(style.point_size), &style.color);
            }
            DrawItem::Slider { pos, value, min, max, text, style, object, .. } => {
                let parts = shapes::slider(self.at(*pos), *value, *min, *max);
                let paint = color(&style.color);
                let width = shapes::TRACK_PX;
                let track = format!(
                    r#"d="{}" stroke="{paint}" stroke-width="{width}" stroke-linecap="round""#,
                    line(&parts.track)
                );
                self.element("path", &track, Some(*object));
                let (x, y) = parts.knob;
                let knob =
                    format!(r#"cx="{}" cy="{}" r="{}" fill="{paint}""#, n(x), n(y), n(KNOB_PX));
                self.element("circle", &knob, Some(*object));
                self.text(parts.text, text, POINT_LABEL_PX, &style.color);
            }
        }
    }
}

/// Stidata for en linje gjennom punkter gitt i piksler.
fn line(points: &[(f64, f64)]) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        let _ = write!(d, "{}{} {}", if i == 0 { "M" } else { "L" }, n(*x), n(*y));
    }
    d
}

fn stroke(style: &Style) -> String {
    if style.width <= 0.0 {
        return String::new();
    }
    let dash = style.dash.as_ref().map_or_else(String::new, |d| {
        let list: Vec<String> = d.iter().map(|v| n(f64::from(*v))).collect();
        format!(r#" stroke-dasharray="{}""#, list.join(" "))
    });
    format!(
        r#" stroke="{}" stroke-width="{}" stroke-linejoin="round"{dash}"#,
        color(&style.color),
        n(f64::from(style.width))
    )
}

fn fill(style: &Style) -> String {
    if style.fill_opacity <= 0.0 {
        return r#" fill="none""#.to_owned();
    }
    format!(
        r#" fill="{}" fill-opacity="{}""#,
        color(&style.color),
        n(f64::from(style.fill_opacity))
    )
}

/// Tegnelisten som et frittstående SVG-bilde. `scale` bestemmer pikselstørrelsen; med
/// `transparent` males ingen bakgrunn.
pub(crate) fn render(list: &DrawList, vp: &Viewport, scale: f64, transparent: bool) -> String {
    let (w, h) = (vp.width_px, vp.height_px);
    let mut canvas = Canvas { vp, out: String::new() };
    let _ = writeln!(
        canvas.out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" font-family="{FONT}">"#,
        n(w * scale),
        n(h * scale),
        n(w),
        n(h),
    );
    if !transparent && !list.items.iter().any(|i| matches!(i, DrawItem::Background { .. })) {
        canvas.element(
            "rect",
            &format!(r#"width="100%" height="100%" fill="{}""#, shapes::PAPER),
            None,
        );
    }
    for item in &list.items {
        if !(transparent && matches!(item, DrawItem::Background { .. })) {
            canvas.item(item);
        }
    }
    canvas.out.push_str("</svg>\n");
    canvas.out
}

const SYMBOLS: [(&str, &str); 40] = [
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("theta", "θ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("phi", "φ"),
    ("omega", "ω"),
    ("Delta", "Δ"),
    ("Sigma", "Σ"),
    ("Omega", "Ω"),
    ("cdot", "·"),
    ("times", "×"),
    ("div", "÷"),
    ("pm", "±"),
    ("le", "≤"),
    ("leq", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("approx", "≈"),
    ("infty", "∞"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("Rightarrow", "⇒"),
    ("int", "∫"),
    ("sum", "∑"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("ln", "ln"),
    ("log", "log"),
    ("circ", "°"),
];

/// Innholdet i `{…}` fra `at`, eller ett tegn.
fn group(chars: &[char], at: &mut usize) -> String {
    while chars.get(*at) == Some(&' ') {
        *at += 1;
    }
    if chars.get(*at) != Some(&'{') {
        let one = chars.get(*at).map(char::to_string).unwrap_or_default();
        *at += 1;
        return one;
    }
    let (start, mut depth) = (*at + 1, 0);
    while let Some(c) = chars.get(*at) {
        depth += match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        *at += 1;
        if depth == 0 {
            return chars[start..*at - 1].iter().collect();
        }
    }
    chars[start..].iter().collect()
}

fn plain(chars: &[char], depth: u8) -> String {
    let mut out = String::new();
    let mut at = 0;
    let inner = |text: String| {
        if depth > 8 {
            return text;
        }
        plain(&text.chars().collect::<Vec<_>>(), depth + 1)
    };
    let wrapped = |text: String| {
        if text.chars().count() > 1 { format!("({text})") } else { text }
    };
    while at < chars.len() {
        let c = chars[at];
        at += 1;
        match c {
            '\\' => {
                let start = at;
                while chars.get(at).is_some_and(char::is_ascii_alphabetic) {
                    at += 1;
                }
                let command: String = chars[start..at].iter().collect();
                match command.as_str() {
                    "frac" => {
                        let top = inner(group(chars, &mut at));
                        let bottom = inner(group(chars, &mut at));
                        let _ = write!(out, "{}/{}", wrapped(top), wrapped(bottom));
                    }
                    "sqrt" => {
                        let body = inner(group(chars, &mut at));
                        let _ = write!(out, "√{}", wrapped(body));
                    }
                    "left" | "right" | "text" | "mathrm" => {}
                    // `\,` og lignende.
                    "" => {
                        match chars.get(at) {
                            Some(',' | ';' | ' ' | '\\') => out.push(' '),
                            Some(other) => out.push(*other),
                            None => {}
                        }
                        at += 1;
                    }
                    other => match SYMBOLS.iter().find(|(name, _)| *name == other) {
                        Some((_, symbol)) => out.push_str(symbol),
                        None => out.push_str(other),
                    },
                }
            }
            '{' | '}' | '$' => {}
            c => out.push(c),
        }
    }
    out
}

/// LaTeX skrevet som vanlig tekst, til eksporterte bilder der formelen ikke kan settes.
pub(crate) fn latex_plain(latex: &str) -> String {
    plain(&latex.chars().collect::<Vec<_>>(), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_as_text() {
        for (latex, expected) in [
            (r"\frac{1}{2}", "1/2"),
            (r"\frac{x+1}{2}", "(x+1)/2"),
            (r"\sqrt{2} \cdot \pi", "√2 · π"),
            (r"x^{2} \le 4", "x^2 ≤ 4"),
            (r"\left(a\right)", "(a)"),
        ] {
            assert_eq!(latex_plain(latex), expected, "{latex}");
        }
    }

    /// Verdien variabelen har i den første `:root`-blokken (lyst tema) i stilarket.
    fn light_value<'a>(css: &'a str, name: &str) -> Option<&'a str> {
        let root = css.split_once(":root {")?.1.split_once('}')?.0;
        root.lines()
            .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(':'))
            .map(|value| value.trim().trim_end_matches(';'))
    }

    #[test]
    fn the_palette_matches_the_light_theme_of_the_interface() {
        let sheets = [
            include_str!("../../../ui/src/styles.css"),
            include_str!("../../../ui/src/styles/settings.css"),
        ];
        for (name, value) in PALETTE {
            let found = sheets.iter().find_map(|css| light_value(css, name));
            assert_eq!(found, Some(value), "{name}");
        }
        // Alle navn objekter kan få, har en verdi i bildene.
        let object_colors = skolecas_geo::PALETTE.iter().copied();
        for name in object_colors.chain([skolecas_geo::INK, skolecas_geo::DEPENDENT]) {
            assert!(PALETTE.iter().any(|(n, _)| *n == name), "{name}");
        }
    }

    #[test]
    fn colours_and_text_are_safe() {
        assert_eq!(color("--obj-1"), "#0f7c85");
        assert_eq!(color("#abcdef"), "#abcdef");
        assert_eq!(color("#abc"), "#abc");
        assert_eq!(color(r#"red" onload="x"#), INK);
        assert_eq!(escape("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
    }
}
