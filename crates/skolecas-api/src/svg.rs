//! Tegnelisten som SVG. All utregning skjer her, så filen blir lik på alle plattformer; PNG
//! lages ved å tegne denne filen i ønsket oppløsning.

use crate::shapes::{self, Marker, Outline, Surface};
use std::fmt::Write;

use crate::{DrawItem, DrawList, Style, Viewport};

/// Blekkfargen i det lyse temaet: skriften i eksporterte filer, og fargen når navnet ikke kjennes.
pub(crate) const INK: &str = "#0d2044";

/// Fargene i det lyse temaet; navnene er CSS-variablene i grensesnittet.
const PALETTE: [(&str, &str); 14] = [
    ("--surface", "#ffffff"),
    ("--ink", INK),
    ("--grid", "#d7dde8"),
    ("--grid-minor", "#f4f6fa"),
    ("--axis", "#0d2044"),
    ("--axis-label", "#4a5672"),
    ("--obj-1", "#0e766d"),
    ("--obj-2", "#9a5a00"),
    ("--obj-3", "#8c47e1"),
    ("--obj-4", "#740666"),
    ("--obj-5", "#1337a9"),
    ("--obj-6", "#363f08"),
    ("--geo-ink", "#0d2044"),
    ("--geo-dependent", "#4a5672"),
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
    fn path(&self, points: &[[f64; 2]], closed: bool) -> String {
        let pixels: Vec<(f64, f64)> = points.iter().map(|p| shapes::pixel(self.vp, *p)).collect();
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
}

impl Surface for Canvas<'_> {
    fn viewport(&self) -> &Viewport {
        self.vp
    }

    fn background(&mut self, paint: &str) {
        let attributes = format!(r#"width="100%" height="100%" fill="{}""#, color(paint));
        self.element("rect", &attributes, None);
    }

    fn outline(&mut self, outline: Outline<'_>, style: &Style, object: Option<u64>) {
        let (tag, attributes) = match outline {
            Outline::Line(points) => {
                let d = self.path(points, false);
                ("path", format!(r#"d="{d}" fill="none"{}"#, stroke(style)))
            }
            Outline::Area(points) => {
                let d = self.path(points, true);
                ("path", format!(r#"d="{d}"{}{}"#, fill(style), stroke(style)))
            }
            Outline::Region(rings) => {
                let d: String = rings.iter().map(|r| self.path(r, true)).collect();
                ("path", format!(r#"class="region" d="{d}"{}"#, fill(style)))
            }
            Outline::Oval { center: (x, y), radii: (rx, ry) } => (
                "ellipse",
                format!(
                    r#"cx="{}" cy="{}" rx="{}" ry="{}"{}{}"#,
                    n(x),
                    n(y),
                    n(rx),
                    n(ry),
                    fill(style),
                    stroke(style)
                ),
            ),
        };
        self.element(tag, &attributes, object);
    }

    fn mark(
        &mut self,
        marker: Marker,
        (x, y): (f64, f64),
        r: f64,
        paint: &str,
        object: Option<u64>,
    ) {
        let paint = color(paint);
        let circle = format!(r#"cx="{}" cy="{}" r="{}""#, n(x), n(y), n(r));
        let (paper, width) = (shapes::PAPER, shapes::MARKER_STROKE_PX);
        let (tag, attributes) = match marker {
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

    fn dot(&mut self, (x, y): (f64, f64), r: f64, paint: &str, object: u64) {
        let attributes = format!(
            r#"cx="{}" cy="{}" r="{}" fill="{}" fill-opacity="{}""#,
            n(x),
            n(y),
            n(r),
            color(paint),
            shapes::DOT_OPACITY
        );
        self.element("circle", &attributes, Some(object));
    }

    fn track(&mut self, ends: [(f64, f64); 2], paint: &str, object: u64) {
        let attributes = format!(
            r#"d="{}" stroke="{}" stroke-width="{}" stroke-linecap="round""#,
            line(&ends),
            color(paint),
            shapes::TRACK_PX
        );
        self.element("path", &attributes, Some(object));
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

    fn ghost(&mut self, items: &[DrawItem], object: u64) {
        let opacity = shapes::GHOST_OPACITY;
        let _ = writeln!(self.out, r#"<g opacity="{opacity}" data-trace="{object}">"#);
        for item in items {
            self.item(item);
        }
        self.out.push_str("</g>\n");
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

    /// Innholdet i lyst-tema-blokken i et stilark.
    fn light_block(css: &str) -> &str {
        for opener in [":root, [data-theme=\"light\"] {", ":root {"] {
            if let Some((_, rest)) = css.split_once(opener) {
                return rest.split_once('}').map_or(rest, |(block, _)| block);
            }
        }
        ""
    }

    /// Verdien variabelen har i lyst tema; `var(--x)` følges gjennom alle arkene.
    fn light_value(sheets: &[&str], name: &str) -> Option<String> {
        let raw = sheets.iter().find_map(|css| {
            light_block(css)
                .lines()
                .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(':'))
                .map(|value| value.trim().trim_end_matches(';').to_string())
        })?;
        match raw.strip_prefix("var(").and_then(|r| r.strip_suffix(')')) {
            Some(inner) => light_value(sheets, inner.trim()),
            None => Some(raw),
        }
    }

    #[test]
    fn the_palette_matches_the_light_theme_of_the_interface() {
        let sheets = [
            include_str!("../../../ui/src/styles.css"),
            include_str!("../../../ui/src/design/tokens.css"),
            include_str!("../../../ui/src/styles/settings.css"),
        ];
        for (name, value) in PALETTE {
            assert_eq!(light_value(&sheets, name).as_deref(), Some(value), "{name}");
        }
        // Alle navn objekter kan få, har en verdi i bildene.
        let object_colors = skolecas_geo::PALETTE.iter().copied();
        for name in object_colors.chain([skolecas_geo::INK, skolecas_geo::DEPENDENT]) {
            assert!(PALETTE.iter().any(|(n, _)| *n == name), "{name}");
        }
    }

    #[test]
    fn colours_and_text_are_safe() {
        assert_eq!(color("--obj-1"), "#0e766d");
        assert_eq!(color("#abcdef"), "#abcdef");
        assert_eq!(color("#abc"), "#abc");
        assert_eq!(color(r#"red" onload="x"#), INK);
        assert_eq!(escape("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
    }
}
