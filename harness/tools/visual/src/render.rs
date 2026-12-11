//! Render de diagramas: D2 produce el SVG y el theme lo viste.
//!
//! D2 dibuja con su propia paleta y ya sabe generar el bloque de modo oscuro
//! (`--dark-theme`). Acá se reescriben los colores: cada slot del tema de D2
//! (`fill-N1`, `fill-N7`, `fill-B1`...) se traduce a un rol del theme, y el
//! SVG queda con variables CSS. Un solo archivo se ve bien en claro y en
//! oscuro, según el sistema.

use crate::theme::{Palette, Theme};
use regex::Regex;
use std::path::Path;
use std::process::Command;

/// El tema de D2 para el modo claro y el modo oscuro.
///
/// Los IDs son los temas que trae D2; los colores se reemplazan después, así
/// que solo importan para que existan los dos bloques.
const LIGHT_THEME_ID: &str = "0";
const DARK_THEME_ID: &str = "200";

/// Los slots de D2 y el rol del theme al que corresponde.
fn role_of(slot: &str) -> Option<&'static str> {
    match slot {
        "N1" => Some("text"),
        "N2" => Some("muted"),
        "N7" => Some("background"),
        "B6" => Some("surface"),
        "B1" | "B2" => Some("accent"),
        _ => None,
    }
}

/// Dibuja un diagrama D2 como SVG con el theme aplicado.
///
/// `d2_bin` es el binario de D2; `font` es la fuente a embeber, si hay.
pub fn render(
    d2_bin: &Path,
    input: &Path,
    output: &Path,
    theme: &Theme,
    font: Option<&Path>,
) -> Result<(), String> {
    let mut command = Command::new(d2_bin);
    command
        .arg(format!("--theme={LIGHT_THEME_ID}"))
        .arg(format!("--dark-theme={DARK_THEME_ID}"));
    if let Some(font) = font {
        for flag in [
            "font-regular",
            "font-bold",
            "font-italic",
            "font-semibold",
            "font-mono",
            "font-mono-bold",
            "font-mono-italic",
            "font-mono-semibold",
        ] {
            command.arg(format!("--{flag}={}", font.display()));
        }
    }
    command.arg(input).arg(output);

    let output_run = command
        .output()
        .map_err(|e| format!("no se pudo correr {}: {e}", d2_bin.display()))?;
    if !output_run.status.success() {
        return Err(format!(
            "d2 falló: {}",
            String::from_utf8_lossy(&output_run.stderr).trim()
        ));
    }

    let svg =
        std::fs::read_to_string(output).map_err(|e| format!("no se pudo leer el SVG: {e}"))?;
    let styled = apply_theme(&svg, theme);
    std::fs::write(output, styled).map_err(|e| format!("no se pudo escribir el SVG: {e}"))
}

/// Reemplaza los colores de D2 por los roles del theme.
pub fn apply_theme(svg: &str, theme: &Theme) -> String {
    let dark = dark_block(svg);
    let (head, tail) = match &dark {
        Some((start, end)) => (&svg[..*start], &svg[*end..]),
        None => (svg, ""),
    };
    let dark_body = dark.map(|(start, end)| &svg[start..end]).unwrap_or("");

    let light_map = slot_colors(head);
    let dark_map = slot_colors(dark_body);

    let mut out = String::with_capacity(svg.len() + 512);
    out.push_str(head);
    out.push_str(&replace_colors(dark_body, &dark_map, theme.palette("dark")));
    out.push_str(tail);
    out = replace_colors(&out, &light_map, None);

    if let Some(vars) = root_vars(theme) {
        out = inject_style(&out, &vars);
    }
    out
}

/// Los colores de cada slot, con su rol, en el texto indicado.
fn slot_colors(text: &str) -> Vec<(String, String)> {
    let fill = Regex::new(r"\.fill-([A-Z]\d)\{fill:(#[0-9A-Fa-f]{6})").expect("regex de fill");
    let stroke =
        Regex::new(r"\.stroke-([A-Z]\d)\{stroke:(#[0-9A-Fa-f]{6})").expect("regex de stroke");
    let mut found: Vec<(String, String)> = Vec::new();
    for (regex, kind) in [(&fill, "fill"), (&stroke, "stroke")] {
        for capture in regex.captures_iter(text) {
            let slot = &capture[1];
            // El color se guarda tal cual aparece: el reemplazo es literal.
            let color = capture[2].to_string();
            if role_of(slot).is_some() {
                let key = if kind == "fill" {
                    format!("fill-{slot}")
                } else {
                    format!("stroke-{slot}")
                };
                if !found.iter().any(|(k, _)| *k == key) {
                    found.push((key, color));
                }
            }
        }
    }
    found
}

/// Reemplaza los colores del mapa.
///
/// Con paleta, el color es el de ese rol en la paleta; sin paleta, es una
/// variable CSS (el modo claro se resuelve con las variables del theme).
fn replace_colors(text: &str, map: &[(String, String)], palette: Option<&Palette>) -> String {
    let mut out = text.to_string();
    for (key, color) in map {
        let role = key
            .split_once('-')
            .and_then(|(_, slot)| role_of(slot))
            .unwrap_or("text");
        let value = match palette {
            Some(palette) => color_of(palette, role).to_string(),
            None => format!("var(--{role})"),
        };
        out = out.replace(color.as_str(), &value);
    }
    out
}

/// El color de un rol en la paleta clara.
fn color_of<'a>(palette: &'a Palette, role: &str) -> &'a str {
    match role {
        "background" => &palette.background,
        "surface" => &palette.surface,
        "text" => &palette.text,
        "muted" => &palette.muted,
        "accent" => &palette.accent,
        _ => &palette.text,
    }
}

/// Las variables CSS de la paleta clara.
fn root_vars(theme: &Theme) -> Option<String> {
    let palette = theme.palette("light")?;
    Some(format!(
        ":root{{--background:{};--surface:{};--text:{};--muted:{};--accent:{};}}",
        palette.background, palette.surface, palette.text, palette.muted, palette.accent
    ))
}

/// El bloque de modo oscuro de D2, con sus límites.
fn dark_block(svg: &str) -> Option<(usize, usize)> {
    let start = svg.find("@media screen and (prefers-color-scheme:dark)")?;
    let mut depth = 0usize;
    for (offset, ch) in svg[start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start, start + offset + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// Inserta un bloque de estilo antes del primero que hay en el SVG.
fn inject_style(svg: &str, css: &str) -> String {
    let block = format!("<style type=\"text/css\"><![CDATA[\n{css}\n]]></style>");
    match svg.find("<style") {
        Some(index) => {
            let mut out = String::with_capacity(svg.len() + block.len());
            out.push_str(&svg[..index]);
            out.push_str(&block);
            out.push_str(&svg[index..]);
            out
        }
        None => format!("{block}{svg}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::default_theme().expect("theme por defecto")
    }

    const SAMPLE: &str = r##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"><style type="text/css"><![CDATA[
		.d2-1 .fill-N1{fill:#0A0F25;}
		.d2-1 .fill-N7{fill:#FFFFFF;}
		.d2-1 .fill-B1{fill:#0D32B2;}
		.d2-1 .stroke-B1{stroke:#0D32B2;}]]></style><style type="text/css"><![CDATA[@media screen and (prefers-color-scheme:dark){
		.d2-1 .fill-N1{fill:#CDD6F4;}
		.d2-1 .fill-N7{fill:#1E1E2E;}
		.d2-1 .fill-B1{fill:#CBA6f7;}
		.d2-1 .stroke-B1{stroke:#CBA6f7;}}]]></style><rect fill="#FFFFFF" class=" fill-N7" /><text fill="#0A0F25">hola</text></svg>"##;

    #[test]
    fn light_colors_become_variables() {
        let out = apply_theme(SAMPLE, &theme());
        assert!(out.contains("var(--text)"));
        assert!(out.contains("var(--background)"));
        assert!(out.contains("var(--accent)"));
        assert!(!out.contains("#0A0F25"));
    }

    #[test]
    fn dark_colors_become_the_dark_palette() {
        let out = apply_theme(SAMPLE, &theme());
        assert!(
            out.contains("#F3F0E7"),
            "el texto oscuro debe ser el claro del theme"
        );
        assert!(
            out.contains("#2B2D29"),
            "el fondo oscuro debe ser el ink del theme"
        );
    }

    #[test]
    fn the_variables_are_injected() {
        let out = apply_theme(SAMPLE, &theme());
        assert!(out.contains("--text:#2B2D29"));
        assert!(out.contains("--background:#F3F0E7"));
    }

    #[test]
    fn the_inline_attributes_are_rewritten_too() {
        let out = apply_theme(SAMPLE, &theme());
        assert!(out.contains("fill=\"var(--background)\""));
    }

    #[test]
    fn slots_map_to_roles() {
        assert_eq!(role_of("N1"), Some("text"));
        assert_eq!(role_of("N7"), Some("background"));
        assert_eq!(role_of("B6"), Some("surface"));
        assert_eq!(role_of("B1"), Some("accent"));
        assert_eq!(role_of("X9"), None);
    }
}
