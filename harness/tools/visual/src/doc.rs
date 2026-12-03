//! Markdown → HTML con el theme.
//!
//! La conversión es determinista: el Markdown es la fuente de verdad y el HTML
//! es una proyección regenerable. Nada de esto pasa por un modelo.

use crate::theme::Theme;

/// Convierte Markdown en una página HTML con el theme.
pub fn markdown_to_html(markdown: &str, theme: &Theme, title: &str) -> String {
    let mut options = comrak::Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.render.r#unsafe = true;
    let body = comrak::markdown_to_html(markdown, &options);
    page(&body, theme, title)
}

/// La página con el theme: las dos paletas, la tipografía y nada de librerías.
pub fn page(body: &str, theme: &Theme, title: &str) -> String {
    let font = format!("{}, {}", theme.font.family, theme.font.fallback);
    format!(
        "<!DOCTYPE html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n\
<title>{title}</title>\n<style>\n:root {{\n{vars}\n}}\n\
@media (prefers-color-scheme: dark) {{\n:root {{\n{dark_vars}\n}}\n}}\n\
* {{ box-sizing: border-box; }}\n\
body {{ margin: 0; padding: 2rem; background: var(--background); color: var(--text);\
font-family: {font}; font-size: 15px; line-height: 1.6; max-width: 60rem; }}\n\
h1, h2, h3 {{ line-height: 1.25; margin: 2rem 0 .8rem; }}\n\
h1 {{ font-size: 1.4rem; }} h2 {{ font-size: 1.15rem; }} h3 {{ font-size: 1rem; }}\n\
p, ul, ol, table, pre {{ margin: 0 0 1rem; }}\n\
a {{ color: var(--accent); }}\n\
code {{ background: var(--surface); padding: .1rem .3rem; }}\n\
pre {{ background: var(--surface); padding: 1rem; overflow-x: auto; }}\n\
pre code {{ background: none; padding: 0; }}\n\
table {{ border-collapse: collapse; }}\n\
th, td {{ border: 1px solid var(--muted); padding: .4rem .6rem; text-align: left; }}\n\
th {{ background: var(--surface); }}\n\
blockquote {{ margin: 0 0 1rem; padding-left: 1rem; border-left: 2px solid var(--muted);\
color: var(--muted); }}\n\
</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        title = escape(title),
        vars = css_vars(theme, "light"),
        dark_vars = css_vars(theme, "dark"),
        font = font,
        body = body,
    )
}

/// Las variables CSS de una paleta.
pub fn css_vars(theme: &Theme, name: &str) -> String {
    let Some(palette) = theme.palette(name) else {
        return String::new();
    };
    format!(
        "  --background: {};\n  --surface: {};\n  --text: {};\n  --muted: {};\n  --accent: {};\n",
        palette.background, palette.surface, palette.text, palette.muted, palette.accent
    )
}

/// Escapa el texto que va al HTML.
pub fn escape(text: &str) -> String {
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
    fn converts_markdown_to_html() {
        let html = markdown_to_html("# Titulo\n\nUn texto.", &theme(), "T");
        assert!(html.contains("<h1>Titulo</h1>"));
        assert!(html.contains("<p>Un texto.</p>"));
    }

    #[test]
    fn the_page_carries_both_palettes() {
        let html = markdown_to_html("texto", &theme(), "T");
        assert!(html.contains("--background: #F3F0E7"));
        assert!(html.contains("prefers-color-scheme: dark"));
        assert!(html.contains("--background: #2B2D29"));
    }

    #[test]
    fn the_page_has_no_scripts() {
        let html = markdown_to_html("texto", &theme(), "T");
        assert!(!html.contains("<script"));
    }

    #[test]
    fn tables_are_converted() {
        let html = markdown_to_html("| a | b |\n|---|---|\n| 1 | 2 |", &theme(), "T");
        assert!(html.contains("<table>"));
    }
}
