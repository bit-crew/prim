//! Gráficos en HTML nativo: sin librerías, con los colores del theme.
//!
//! La entrada es un CSV de dos columnas, `etiqueta,valor` por línea. La salida
//! es una página con barras de `div` (nada de Chart.js) que hereda el theme y
//! cambia con el modo del sistema.

use crate::theme::Theme;
use std::fmt::Write as _;

/// Una fila del gráfico.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// La etiqueta de la fila.
    pub label: String,
    /// El valor de la fila.
    pub value: f64,
}

/// Lee un CSV de dos columnas. La primera fila es encabezado si su segundo
/// campo no es un número.
pub fn parse_csv(input: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split([',', ';', '\t']);
        let label = fields.next().unwrap_or("").trim().to_string();
        let raw = fields.next().unwrap_or("").trim();
        let Some(value) = parse_value(raw) else {
            if index == 0 {
                continue; // encabezado
            }
            continue;
        };
        rows.push(Row { label, value });
    }
    rows
}

/// Convierte un valor a número: acepta `40`, `40.5` y `40%`.
fn parse_value(raw: &str) -> Option<f64> {
    let cleaned = raw.trim().trim_end_matches('%');
    cleaned.parse::<f64>().ok()
}

/// Dibuja el gráfico como una página HTML.
pub fn render_html(rows: &[Row], theme: &Theme, title: &str) -> String {
    let max = rows.iter().map(|r| r.value.abs()).fold(0.0_f64, f64::max);
    let mut body = String::new();
    for row in rows {
        let width = if max > 0.0 {
            row.value.abs() / max * 100.0
        } else {
            0.0
        };
        let _ = writeln!(
            body,
            "<div class=\"row\"><span class=\"label\">{}</span>\
<span class=\"bar\" style=\"width:{width:.2}%\"></span>\
<span class=\"value\">{}</span></div>",
            escape(&row.label),
            row.value
        );
    }
    let font = format!("{}, {}", theme.font.family, theme.font.fallback);
    format!(
        "<!DOCTYPE html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n\
<title>{title}</title>\n<style>\n:root {{\n{vars}\n}}\n\
@media (prefers-color-scheme: dark) {{\n:root {{\n{dark_vars}\n}}\n}}\n\
* {{ box-sizing: border-box; }}\n\
body {{ margin: 0; padding: 2rem; background: var(--background); color: var(--text);\
font-family: {font}; font-size: 15px; line-height: 1.5; }}\n\
h1 {{ font-size: 1.1rem; font-weight: 600; margin: 0 0 1.5rem; }}\n\
.row {{ display: flex; align-items: center; gap: 1rem; margin: .3rem 0; }}\n\
.label {{ width: 14rem; color: var(--muted); }}\n\
.bar {{ height: 1rem; background: var(--accent); }}\n\
.value {{ color: var(--text); }}\n\
</style>\n</head>\n<body>\n<h1>{title}</h1>\n{body}</body>\n</html>\n",
        title = escape(title),
        vars = css_vars(theme, "light"),
        dark_vars = css_vars(theme, "dark"),
        font = font,
        body = body,
    )
}

/// Las variables CSS de una paleta.
fn css_vars(theme: &Theme, name: &str) -> String {
    let Some(palette) = theme.palette(name) else {
        return String::new();
    };
    format!(
        "  --background: {};\n  --surface: {};\n  --text: {};\n  --muted: {};\n  --accent: {};\n",
        palette.background, palette.surface, palette.text, palette.muted, palette.accent
    )
}

/// Escapa el texto que va al HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::default_theme().expect("theme por defecto")
    }

    #[test]
    fn reads_a_csv_with_a_header() {
        let rows = parse_csv("ciudad,ventas\nbuenos aires,40\ncordoba,25\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            Row {
                label: "buenos aires".to_string(),
                value: 40.0
            }
        );
    }

    #[test]
    fn reads_a_csv_without_a_header() {
        let rows = parse_csv("buenos aires,40\ncordoba,25");
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn accepts_percentages() {
        let rows = parse_csv("a,40%\nb,25%");
        assert_eq!(rows[0].value, 40.0);
    }

    #[test]
    fn the_bars_are_proportional_to_the_maximum() {
        let rows = parse_csv("a,50\nb,25");
        let html = render_html(&rows, &theme(), "Ventas");
        assert!(html.contains("width:100.00%"));
        assert!(html.contains("width:50.00%"));
    }

    #[test]
    fn the_html_carries_both_palettes() {
        let rows = parse_csv("a,1");
        let html = render_html(&rows, &theme(), "Ventas");
        assert!(html.contains("--background: #F3F0E7"));
        assert!(html.contains("prefers-color-scheme: dark"));
        assert!(html.contains("--background: #2B2D29"));
    }

    #[test]
    fn the_html_has_no_libraries() {
        let rows = parse_csv("a,1");
        let html = render_html(&rows, &theme(), "Ventas");
        assert!(!html.contains("script"));
        assert!(!html.contains("chart.js"));
    }

    #[test]
    fn the_labels_are_escaped() {
        let rows = parse_csv("<b>,1");
        let html = render_html(&rows, &theme(), "T");
        assert!(html.contains("&lt;b&gt;"));
    }
}
