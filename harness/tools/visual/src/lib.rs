//! `visual` — el material visual del harness, sin gastar tokens.
//!
//! Todo vive en este archivo: el theme, el render de D2, el verificador, los
//! gráficos y la conversión de Markdown a HTML. El binario `src/main.rs` es
//! la interfaz de línea de comandos.
//!
//! Los dos módulos de abajo son rutas viejas que usa `harness/tools/docs`.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// El theme por defecto, embebido en el binario.
///
/// El canon de prim: vive en el Core (`core/content/theme.yaml`) y es el piso
/// de la resolucion. La empresa lo cambia desde su configuracion; el proyecto
/// lo sobreescribe.
const DEFAULT_THEME: &str = include_str!("../../../../core/content/theme.yaml");

/// Máximo de palabras por etiqueta.
const MAX_WORDS_PER_LABEL: usize = 3;

/// Los temas que trae D2. Los colores se reemplazan después, así que solo
/// importan para que existan los dos bloques.
const LIGHT_THEME_ID: &str = "0";
const DARK_THEME_ID: &str = "200";

// ---------------------------------------------------------------- theme

/// Las fuentes del theme.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Font {
    /// La familia de la marca.
    pub family: String,
    /// La pila de monospace del sistema, para cuando la fuente no está.
    pub fallback: String,
    /// El archivo de la fuente, relativo al theme. Opcional.
    #[serde(default)]
    pub regular: Option<String>,
}

/// Una paleta: un color por rol.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Palette {
    /// El fondo del lienzo.
    pub background: String,
    /// El relleno de las formas.
    pub surface: String,
    /// El texto principal.
    pub text: String,
    /// El texto secundario.
    pub muted: String,
    /// El color de acento: bordes y énfasis.
    pub accent: String,
}

impl Palette {
    /// El color de un rol.
    pub fn color(&self, role: &str) -> &str {
        match role {
            "background" => &self.background,
            "surface" => &self.surface,
            "text" => &self.text,
            "muted" => &self.muted,
            "accent" => &self.accent,
            _ => &self.text,
        }
    }

    /// La paleta vacia: la que se completa con lo que declara la empresa.
    pub fn vacia() -> Palette {
        Palette {
            background: String::new(),
            surface: String::new(),
            text: String::new(),
            muted: String::new(),
            accent: String::new(),
        }
    }
}

/// La paleta parcial de la empresa: lo que declara, rol por rol.
///
/// Lo que no declara lo pone el canon.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PaletteParcial {
    /// El fondo del lienzo.
    pub background: Option<String>,
    /// El relleno de las formas.
    pub surface: Option<String>,
    /// El texto principal.
    pub text: Option<String>,
    /// El texto secundario.
    pub muted: Option<String>,
    /// El color de acento.
    pub accent: Option<String>,
}

impl PaletteParcial {
    /// El color del rol, si la empresa lo declara.
    pub fn color(&self, role: &str) -> Option<&str> {
        match role {
            "background" => self.background.as_deref(),
            "surface" => self.surface.as_deref(),
            "text" => self.text.as_deref(),
            "muted" => self.muted.as_deref(),
            "accent" => self.accent.as_deref(),
            _ => None,
        }
    }
}

/// Las fuentes parciales de la empresa.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FontParcial {
    /// La familia de la marca.
    pub family: Option<String>,
    /// La pila de monospace del sistema.
    pub fallback: Option<String>,
    /// El archivo de la fuente.
    pub regular: Option<String>,
}

/// El theme parcial de la empresa: lo que su configuracion declara.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ThemeParcial {
    /// Las fuentes.
    pub font: FontParcial,
    /// Las paletas, por nombre (`light`, `dark`).
    pub palettes: BTreeMap<String, PaletteParcial>,
    /// Las formas.
    pub shape: Option<Shape>,
}

/// Las formas: lo que no se permite en el material visual.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Shape {
    /// El radio de las esquinas.
    #[serde(default)]
    pub radius: u32,
    /// Si se permiten sombras.
    #[serde(default)]
    pub shadow: bool,
    /// Si se permiten degradados.
    #[serde(default)]
    pub gradient: bool,
}

/// El theme completo.
///
/// Se resuelve en este orden:
///
/// 1. `<proyecto>/.harness/theme.yaml` — el override del proyecto (gana).
/// 2. El theme de la empresa — el que declara su configuracion.
/// 3. El canon de prim — el default del Core (`core/content/theme.yaml`).
///
/// Los roles son los que usa D2 y las plantillas: `background`, `surface`,
/// `text`, `muted` y `accent`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Theme {
    /// Las fuentes.
    pub font: Font,
    /// Las paletas, por nombre (`light`, `dark`).
    pub palettes: BTreeMap<String, Palette>,
    /// Las formas.
    #[serde(default)]
    pub shape: Shape,
}

impl Theme {
    /// El theme por defecto, embebido: el canon de prim.
    pub fn default_theme() -> Theme {
        serde_yaml::from_str(DEFAULT_THEME).expect("el theme del canon debe ser válido")
    }

    /// El theme que aplica en un directorio: el override del proyecto si
    /// existe, si no el de la empresa, si no el canon.
    pub fn resolve(from: &Path) -> (Theme, Option<PathBuf>) {
        Theme::resolve_con(from, None)
    }

    /// El theme que aplica, con el archivo de la organizacion que se le pase.
    ///
    /// El archivo se lee del entorno (`PRIM_ORG_CONFIG`) o del lugar de
    /// siempre. El parametro existe para las pruebas: sin el, el theme de la
    /// empresa puede cambiar bajo los pies.
    ///
    /// El segundo valor es el archivo del que sale el theme: el override del
    /// proyecto o la configuracion de la organizacion. Sin archivo (el canon
    /// manda) no hay ninguno.
    pub fn resolve_con(from: &Path, organizacion: Option<&Path>) -> (Theme, Option<PathBuf>) {
        if let Some(path) = find_override(from) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(theme) = serde_yaml::from_str::<Theme>(&text) {
                    return (theme, Some(path));
                }
            }
        }
        match theme_de_la_empresa(organizacion) {
            Some((theme, path)) => (theme, path),
            None => (Theme::default_theme(), None),
        }
    }

    /// El theme con lo que la empresa declara encima del canon.
    ///
    /// La empresa endurece el canon: declara lo que cambia y lo demas lo
    /// hereda. No puede aflojarlo: las formas del canon (sin sombras, sin
    /// degradados, sin radios) las valida el Core, no el theme.
    pub fn con_la_empresa(canon: &Theme, empresa: &ThemeParcial) -> Theme {
        let mut theme = canon.clone();
        if let Some(familia) = &empresa.font.family {
            theme.font.family = familia.clone();
        }
        if let Some(fallback) = &empresa.font.fallback {
            theme.font.fallback = fallback.clone();
        }
        if let Some(regular) = &empresa.font.regular {
            theme.font.regular = Some(regular.clone());
        }
        for (nombre, parcial) in &empresa.palettes {
            let paleta = theme
                .palettes
                .entry(nombre.clone())
                .or_insert_with(Palette::vacia);
            for rol in ["background", "surface", "text", "muted", "accent"] {
                if let Some(color) = parcial.color(rol) {
                    match rol {
                        "background" => paleta.background = color.to_string(),
                        "surface" => paleta.surface = color.to_string(),
                        "text" => paleta.text = color.to_string(),
                        "muted" => paleta.muted = color.to_string(),
                        _ => paleta.accent = color.to_string(),
                    }
                }
            }
        }
        if let Some(shape) = &empresa.shape {
            theme.shape = shape.clone();
        }
        theme
    }

    /// La paleta de un nombre, o la primera si no existe.
    pub fn palette(&self, name: &str) -> Option<&Palette> {
        self.palettes.get(name)
    }

    /// El archivo de la fuente, si el theme lo declara y el archivo existe.
    ///
    /// Se busca junto al theme, en su carpeta `fonts/` y en las fuentes que
    /// instala el harness.
    pub fn font_file(&self, theme_path: Option<&Path>) -> Option<PathBuf> {
        let name = self.font.regular.as_ref()?;
        if let Some(dir) = theme_path.and_then(|p| p.parent()) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            let candidate = dir.join("fonts").join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let installed = harness_dir()?.join("fonts").join(name);
        installed.is_file().then_some(installed)
    }
}

/// El directorio donde el harness deja sus archivos.
fn harness_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".local/share/prim/harness"))
}

/// La variable que dice donde esta el archivo de la organizacion.
const VARIABLE_ORG_CONFIG: &str = "PRIM_ORG_CONFIG";

/// Donde esta el archivo de la organizacion.
///
/// La variable manda; si no esta, el lugar de siempre:
/// `~/.config/prim/org.json`. Es el mismo archivo que lee el Core.
fn ruta_de_la_organizacion() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(VARIABLE_ORG_CONFIG) {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config/prim/org.json"))
}

/// El theme de la empresa: el que declara su configuracion.
///
/// El archivo de la organizacion es JSON. Aca se lee como YAML: JSON es un
/// subconjunto de YAML (los espacios de tabulacion se cambian por espacios
/// comunes, porque YAML no los acepta en la indentacion).
///
/// Si el archivo no esta, o no declara un theme, el canon manda.
fn theme_de_la_empresa(organizacion: Option<&Path>) -> Option<(Theme, Option<PathBuf>)> {
    let path = organizacion
        .map(PathBuf::from)
        .or_else(ruta_de_la_organizacion)?;
    let texto = std::fs::read_to_string(&path).ok()?;
    let valor: serde_yaml::Value = serde_yaml::from_str(&texto.replace('\t', " ")).ok()?;
    let seccion = valor.get("theme")?.clone();
    let parcial: ThemeParcial = serde_yaml::from_value(seccion).ok()?;
    Some((
        Theme::con_la_empresa(&Theme::default_theme(), &parcial),
        Some(path),
    ))
}

/// El override del proyecto: `.harness/theme.yaml`, buscando hacia arriba.
fn find_override(from: &Path) -> Option<PathBuf> {
    let mut dir = Some(from);
    while let Some(current) = dir {
        let candidate = current.join(".harness").join("theme.yaml");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = current.parent();
    }
    None
}

// ---------------------------------------------------------------- html

/// La página HTML con el theme: las dos paletas, la tipografía y nada de
/// librerías.
fn html_page(body: &str, theme: &Theme, title: &str) -> String {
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
.row {{ display: flex; align-items: center; gap: 1rem; margin: .3rem 0; }}\n\
.label {{ width: 14rem; color: var(--muted); }}\n\
.bar {{ height: 1rem; background: var(--accent); }}\n\
.value {{ color: var(--text); }}\n\
</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        title = escape_html(title),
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
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// ---------------------------------------------------------------- chart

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
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split([',', ';', '\t']);
        let label = fields.next().unwrap_or("").trim().to_string();
        let raw = fields.next().unwrap_or("").trim();
        let Some(value) = parse_value(raw) else {
            continue; // encabezado o fila sin número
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

/// Dibuja el gráfico como una página HTML: barras de `div`, nada de
/// Chart.js.
pub fn chart_html(rows: &[Row], theme: &Theme, title: &str) -> String {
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
            escape_html(&row.label),
            row.value
        );
    }
    html_page(&body, theme, title)
}

// ---------------------------------------------------------------- doc

/// Convierte Markdown en una página HTML con el theme.
///
/// La conversión es determinista: el Markdown es la fuente de verdad y el HTML
/// es una proyección regenerable. Nada de esto pasa por un modelo.
pub fn markdown_to_html(markdown: &str, theme: &Theme, title: &str) -> String {
    let mut options = comrak::Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.render.r#unsafe = true;
    let body = comrak::markdown_to_html(markdown, &options);
    html_page(&body, theme, title)
}

// ---------------------------------------------------------------- check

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
/// No juzga el diseño: mira que los colores sean del theme, que no haya
/// sombras ni degradados, que la fuente esté embebida y que las etiquetas
/// sean cortas.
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

// ---------------------------------------------------------------- render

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
///
/// D2 dibuja con su propia paleta y ya sabe generar el bloque de modo oscuro
/// (`--dark-theme`). Acá se reescriben los colores: cada slot del tema de D2
/// (`fill-N1`, `fill-N7`, `fill-B1`...) se traduce a un rol del theme, y el
/// SVG queda con variables CSS. Un solo archivo se ve bien en claro y en
/// oscuro, según el sistema.
fn apply_theme(svg: &str, theme: &Theme) -> String {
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
            Some(palette) => palette.color(role).to_string(),
            None => format!("var(--{role})"),
        };
        out = out.replace(color.as_str(), &value);
    }
    out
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

// ---------------------------------------------------------------- compat

/// Ruta vieja que usa `harness/tools/docs`.
pub mod theme {
    pub use crate::Theme;
}

/// Ruta vieja que usa `harness/tools/docs`.
pub mod doc {
    pub use crate::markdown_to_html;
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::default_theme()
    }

    // -- theme

    #[test]
    fn the_default_theme_has_both_palettes() {
        let theme = theme();
        assert!(theme.palette("light").is_some());
        assert!(theme.palette("dark").is_some());
        assert_eq!(theme.shape.radius, 0);
        assert!(!theme.shape.shadow);
        assert!(!theme.shape.gradient);
    }

    #[test]
    fn a_project_override_wins() {
        let root = std::env::temp_dir().join(format!("visual_theme_{}", std::process::id()));
        let dir = root.join("sub");
        std::fs::create_dir_all(dir.join(".harness")).expect("dir");
        std::fs::write(
            dir.join(".harness/theme.yaml"),
            "font:\n  family: Test\n  fallback: mono\npalettes:\n  light:\n    background: \"#000000\"\n    surface: \"#111111\"\n    text: \"#222222\"\n    muted: \"#333333\"\n    accent: \"#444444\"\nshape:\n  radius: 0\n  shadow: false\n  gradient: false\n",
        )
        .expect("archivo");
        let (theme, path) = Theme::resolve_con(&dir, Some(&root.join("no-existe.json")));
        assert_eq!(theme.font.family, "Test");
        assert!(path.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn without_an_override_the_default_applies() {
        let root = std::env::temp_dir().join(format!("visual_theme_none_{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("dir");
        let (theme, path) = Theme::resolve_con(&root, Some(&root.join("no-existe.json")));
        assert_eq!(theme.font.family, "Courier Prime");
        assert!(path.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// El theme de la empresa va en el medio: gana al canon y pierde ante el
    /// override del proyecto.
    #[test]
    fn el_theme_de_la_empresa_va_en_el_medio() {
        let root =
            std::env::temp_dir().join(format!("visual_theme_empresa_{}", std::process::id()));
        let dir = root.join("proyecto");
        std::fs::create_dir_all(&dir).expect("dir");
        let archivo = root.join("org.json");
        std::fs::write(
            &archivo,
            r##"{
  "org": "acme",
  "theme": {
    "font": { "family": "Acme", "fallback": "mono" },
    "palettes": { "light": { "background": "#010101", "surface": "#020202", "text": "#030303", "muted": "#040404", "accent": "#050505" } }
  }
}"##,
        )
        .expect("archivo");

        let (theme, path) = Theme::resolve_con(&dir, Some(&archivo));
        assert_eq!(
            theme.font.family, "Acme",
            "el tema de la empresa gana al canon"
        );
        assert_eq!(
            theme.palette("light").expect("paleta").background,
            "#010101"
        );
        assert_eq!(
            path.expect("el archivo de la organizacion"),
            archivo,
            "el theme de la empresa viene de su configuracion"
        );
        // lo que la empresa no declara lo pone el canon
        assert_eq!(theme.palette("dark").expect("paleta").background, "#2B2D29");

        // el proyecto gana
        std::fs::create_dir_all(dir.join(".harness")).expect("dir");
        std::fs::write(
            dir.join(".harness/theme.yaml"),
            "font:\n  family: Proyecto\n  fallback: mono\npalettes:\n  light:\n    background: \"#000000\"\n    surface: \"#111111\"\n    text: \"#222222\"\n    muted: \"#333333\"\n    accent: \"#444444\"\n",
        )
        .expect("archivo");
        let (theme, path) = Theme::resolve_con(&dir, Some(&archivo));
        assert_eq!(
            theme.font.family, "Proyecto",
            "el proyecto gana a la empresa"
        );
        assert!(path.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    // -- chart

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
        let html = chart_html(&rows, &theme(), "Ventas");
        assert!(html.contains("width:100.00%"));
        assert!(html.contains("width:50.00%"));
    }

    #[test]
    fn the_html_carries_both_palettes() {
        let rows = parse_csv("a,1");
        let html = chart_html(&rows, &theme(), "Ventas");
        assert!(html.contains("--background: #F3F0E7"));
        assert!(html.contains("prefers-color-scheme: dark"));
        assert!(html.contains("--background: #2B2D29"));
    }

    #[test]
    fn the_html_has_no_libraries() {
        let rows = parse_csv("a,1");
        let html = chart_html(&rows, &theme(), "Ventas");
        assert!(!html.contains("script"));
        assert!(!html.contains("chart.js"));
    }

    #[test]
    fn the_labels_are_escaped() {
        let rows = parse_csv("<b>,1");
        let html = chart_html(&rows, &theme(), "T");
        assert!(html.contains("&lt;b&gt;"));
    }

    // -- doc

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

    // -- check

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

    // -- render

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
