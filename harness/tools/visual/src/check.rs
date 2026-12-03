//! La verificación del material visual contra el estándar.
//!
//! No juzga el diseño: mira que los colores sean del theme, que no haya
//! sombras ni degradados, que la fuente esté embebida y que las etiquetas
//! sean cortas.

use crate::theme::Theme;
use regex::Regex;

/// Máximo de palabras por etiqueta.
pub const MAX_WORDS_PER_LABEL: usize = 3;

/// Hallazgos de una revisión.
#[derive(Debug, Default)]
pub struct Findings {
    /// Errores: hay que corregirlos, la salida termina con código 1.
    pub errors: Vec<String>,
    /// Avisos: informan, la salida termina con código 0.
    pub warnings: Vec<String>,
}

/// Revisa un SVG o un HTML contra el theme y el estándar.
///
/// El SVG tiene reglas propias (la fuente embebida y las etiquetas cortas);
/// el HTML se revisa por los colores y las formas.
pub fn check(content: &str, theme: &Theme) -> Findings {
    let mut findings = Findings::default();
    check_colors(content, theme, &mut findings);
    check_shape(content, theme, &mut findings);
    if content.contains("<svg") {
        check_font(content, &mut findings);
        check_labels(content, &mut findings);
    }
    findings
}

/// Todos los colores del theme, en mayúsculas.
fn theme_colors(theme: &Theme) -> Vec<String> {
    let mut colors = Vec::new();
    for palette in theme.palettes.values() {
        for color in [
            &palette.background,
            &palette.surface,
            &palette.text,
            &palette.muted,
            &palette.accent,
        ] {
            colors.push(color.to_uppercase());
        }
    }
    colors
}

/// Los colores que usa el SVG, sin el bloque de variables de markdown.
fn svg_colors(svg: &str) -> Vec<String> {
    let without_markdown = strip_markdown_vars(svg);
    let regex = Regex::new(r"#[0-9A-Fa-f]{6}").expect("regex de colores");
    let mut found: Vec<String> = regex
        .find_iter(&without_markdown)
        .map(|m| m.as_str().to_uppercase())
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Saca el bloque `.md{...}` (los variables de markdown embebido).
fn strip_markdown_vars(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find(".md{") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        match tail.find('}') {
            Some(end) => rest = &tail[end + 1..],
            None => {
                out.push_str(tail);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Los colores del SVG tienen que ser del theme.
fn check_colors(svg: &str, theme: &Theme, findings: &mut Findings) {
    let allowed = theme_colors(theme);
    for color in svg_colors(svg) {
        if !allowed.contains(&color) {
            findings
                .errors
                .push(format!("color fuera del theme: {color}"));
        }
    }
}

/// Sin sombras ni degradados, si el theme los prohíbe.
fn check_shape(svg: &str, theme: &Theme, findings: &mut Findings) {
    if !theme.shape.gradient && (svg.contains("linearGradient") || svg.contains("radialGradient")) {
        findings
            .errors
            .push("degradado en el material visual".to_string());
    }
    if !theme.shape.shadow && (svg.contains("feDropShadow") || svg.contains("filter=")) {
        findings
            .errors
            .push("sombra en el material visual".to_string());
    }
}

/// La fuente va embebida: sin ella el SVG no se ve igual en otro equipo.
fn check_font(svg: &str, findings: &mut Findings) {
    if !svg.contains("@font-face") {
        findings
            .warnings
            .push("la fuente no está embebida en el SVG".to_string());
        return;
    }
    if !svg.contains("data:") {
        findings
            .errors
            .push("la fuente embebida no es un data URL".to_string());
    }
}

/// Las etiquetas son cortas: máximo tres palabras.
fn check_labels(svg: &str, findings: &mut Findings) {
    let regex = Regex::new(r"<text[^>]*>([^<]*)</text>").expect("regex de textos");
    for capture in regex.captures_iter(svg) {
        let label = capture[1].trim();
        if label.is_empty() {
            continue;
        }
        let words = label.split_whitespace().count();
        if words > MAX_WORDS_PER_LABEL {
            findings.errors.push(format!(
                "etiqueta de {words} palabras: \"{label}\" (máximo {MAX_WORDS_PER_LABEL})"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::default_theme().expect("theme por defecto")
    }

    #[test]
    fn a_clean_svg_has_no_findings() {
        let svg = "<svg><style>:root{--text:#2B2D29;}</style><text>hola mundo</text></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
    }

    #[test]
    fn a_color_outside_the_theme_is_an_error() {
        let svg = "<svg><rect fill=\"#123456\"/></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.iter().any(|e| e.contains("#123456")));
    }

    #[test]
    fn a_gradient_is_an_error() {
        let svg = "<svg><linearGradient/></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.iter().any(|e| e.contains("degradado")));
    }

    #[test]
    fn a_shadow_is_an_error() {
        let svg = "<svg><rect filter=\"url(#f)\"/></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.iter().any(|e| e.contains("sombra")));
    }

    #[test]
    fn a_long_label_is_an_error() {
        let svg = "<svg><text>esta etiqueta tiene cuatro palabras</text></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.iter().any(|e| e.contains("5 palabras")));
    }

    #[test]
    fn a_short_label_is_fine() {
        let svg = "<svg><text>tres palabras aqui</text></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
    }

    #[test]
    fn a_missing_font_is_a_warning() {
        let svg = "<svg><text>hola</text></svg>";
        let findings = check(svg, &theme());
        assert!(findings.warnings.iter().any(|w| w.contains("fuente")));
    }

    #[test]
    fn the_markdown_variables_are_ignored() {
        let svg = "<svg><style>.md{--color-fg-default:#123456;}</style><text>hola</text></svg>";
        let findings = check(svg, &theme());
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
    }

    #[test]
    fn an_html_is_checked_for_colors_and_shape() {
        let html =
            "<html><style>:root{--text:#2B2D29;}</style><div style=\"color:#123456\"></div></html>";
        let findings = check(html, &theme());
        assert!(findings.errors.iter().any(|e| e.contains("#123456")));
    }

    #[test]
    fn an_html_does_not_need_an_embedded_font() {
        let html = "<html><body>hola</body></html>";
        let findings = check(html, &theme());
        assert!(findings.warnings.is_empty(), "{:?}", findings.warnings);
    }
}
