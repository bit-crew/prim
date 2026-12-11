//! `check_style` — verifica la **forma** de un texto, no su contenido.
//!
//! El estándar de estilo del harness (palabras sencillas y directas, sin
//! verborrrea, con menos conectores y frases cortas) se puede revisar en parte
//! de forma automática. Este binario lee un texto por la entrada estándar y
//! reporta lo que se puede comprobar sin juzgar el contenido.
//!
//! Contrato de salida:
//!
//! - Todo bien: código 0, sin salida.
//! - Errores: código 1, una línea por error en `stderr`, con prefijo
//!   `error: `.
//! - Avisos: código 0, una línea por aviso en `stderr`, con prefijo
//!   `aviso: `.
//!
//! Reglas que verifica:
//!
//! 1. Conectores dentro del máximo del idioma (por cada 100 palabras).
//! 2. Cero palabras de relleno.
//! 3. Cero modismos.
//! 4. Frases de hasta 20 palabras (los bloques de código y las filas de tabla
//!    no cuentan como prosa).
//! 5. La primera línea no arranca con un preámbulo.
//! 6. Sin emojis.
//! 7. Aviso (no error) si el texto pasa las 15 líneas.
//!
//! El idioma del texto se detecta por sus palabras funcionales. Las listas
//! viven en `lists.json`, embebido en el binario con `include_str!`: para
//! ampliar el estándar alcanza con editar ese JSON, se agrega el idioma con sus
//! listas y, si hace falta, su límite de conectores. No hay que tocar el
//! código ni hay dependencias en runtime.

use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;

/// Máximo de palabras por frase.
const MAX_SENTENCE_WORDS: usize = 20;

/// Máximo de líneas antes de avisar.
const MAX_LINES: usize = 15;

/// Listas de un idioma.
#[derive(Debug, Deserialize)]
struct Language {
    /// Palabras funcionales: se usan para detectar el idioma del texto.
    stopwords: Vec<String>,
    /// Conectores del discurso: cada aparición cuenta para la densidad.
    connectors: Vec<String>,
    /// Palabras de relleno: no aportan información.
    filler: Vec<String>,
    /// Modismos y regionalismos.
    idioms: Vec<String>,
    /// Palabras de preámbulo: no pueden empezar la primera línea.
    preambles: Vec<String>,
    /// Conectores admitidos cada 100 palabras (`1.8` = 1,8 %).
    #[serde(default)]
    max_connectors_per_100_words: Option<f64>,
}

/// Todas las listas, por idioma.
#[derive(Debug, Deserialize)]
struct Lists {
    /// Idioma asumido cuando el texto no permite decidir.
    default_language: String,
    /// Los idiomas disponibles.
    languages: BTreeMap<String, Language>,
}

/// Hallazgos de una revisión.
#[derive(Debug, Default)]
struct Findings {
    /// Errores: hay que corregirlos, la salida termina con código 1.
    errors: Vec<String>,
    /// Avisos: informan, la salida termina con código 0.
    warnings: Vec<String>,
}

/// Patrón que encuentra palabras o frases de una lista.
///
/// El texto que se busca debe venir normalizado (ver [`normalize`]): las listas
/// se normalizan al compilar el patrón, así que minúsculas y acentos tienen
/// que estar resueltos de los dos lados.
struct Matcher {
    regex: Regex,
}

impl Matcher {
    /// Compone el patrón de una lista de palabras o frases.
    ///
    /// Las alternativas se ordenan de más larga a más corta para que el
    /// emparejamiento prefiera la frase completa sobre una parte de ella.
    fn new(phrases: &[String]) -> Option<Self> {
        let alternatives = alternatives(phrases);
        if alternatives.is_empty() {
            return None;
        }
        let regex = Regex::new(&format!(r"\b(?:{alternatives})\b")).ok()?;
        Some(Self { regex })
    }

    /// Compone el patrón de preámbulo: casa al principio de una línea,
    /// admitiendo puntuación inicial (`¡Perfecto!`).
    fn prefix(phrases: &[String]) -> Option<Self> {
        let alternatives = alternatives(phrases);
        if alternatives.is_empty() {
            return None;
        }
        let regex = Regex::new(&format!(r"^[^\p{{L}}\p{{N}}]*(?:{alternatives})\b")).ok()?;
        Some(Self { regex })
    }

    /// Cuántas veces aparece la lista en el texto.
    fn count(&self, text: &str) -> usize {
        self.regex.find_iter(text).count()
    }

    /// Todas las apariciones, con su offset y el texto casado.
    fn find_all<'t>(&self, text: &'t str) -> Vec<(usize, &'t str)> {
        self.regex
            .find_iter(text)
            .map(|m| (m.start(), m.as_str()))
            .collect()
    }

    /// La aparición que abre el texto, si el texto arranca con la lista.
    fn at_start<'t>(&self, text: &'t str) -> Option<(usize, &'t str)> {
        self.regex
            .find(text)
            .filter(|m| m.start() == 0)
            .map(|m| (m.start(), m.as_str()))
    }
}

fn main() {
    let mut skip_length = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--largo" => skip_length = true,
            "-h" | "--help" => {
                print_usage();
                return;
            }
            other => {
                eprintln!("error: argumento desconocido: {other}");
                print_usage();
                std::process::exit(2);
            }
        }
    }

    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("error: no se pudo leer la entrada estándar");
        std::process::exit(2);
    }

    let lists = load_lists();
    let findings = check(&input, &lists, skip_length);

    for error in &findings.errors {
        eprintln!("error: {error}");
    }
    for warning in &findings.warnings {
        eprintln!("aviso: {warning}");
    }
    if !findings.errors.is_empty() {
        std::process::exit(1);
    }
}

/// Imprime cómo se usa el binario.
fn print_usage() {
    eprintln!(
        "check_style — verifica la forma de un texto, no su contenido.

Uso:
  check_style [--largo] < texto

  --largo   omite el aviso de longitud
  -h       muestra esta ayuda

Contrato:
  todo bien    salida 0, sin salida
  con errores  salida 1, una línea por error en stderr con prefijo \"error: \"
  con avisos   salida 0, una línea por aviso en stderr con prefijo \"aviso: \""
    );
}

/// Carga las listas embebidas en el binario.
fn load_lists() -> Lists {
    serde_json::from_str(include_str!("../lists.json")).expect("lists.json válido")
}

/// Convierte el texto a minúsculas y sin acentos, conservando la longitud.
///
/// Los caracteres cuya minúscula ocupa más de un carácter se dejan como
/// estaban, para no romper la alineación de los offsets.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let lower: Vec<char> = ch.to_lowercase().collect();
        let ch = if lower.len() == 1 { lower[0] } else { ch };
        out.push(deaccent(ch));
    }
    out
}

/// Quita el acento de un carácter latino habitual.
fn deaccent(ch: char) -> char {
    match ch {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Cantidad de palabras: secuencias de caracteres alfanuméricos.
fn count_words(text: &str) -> usize {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .count()
}

/// Reemplaza por espacios el contenido de los bloques de código y de las filas
/// de tabla, conservando la cantidad de líneas y la longitud.
///
/// Así la prosa que se revisa es solo la prosa: una tabla con celdas largas no
/// cuenta como una frase gigante, y el código no cuenta como texto.
fn mask_non_prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_code = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let is_fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        if is_fence {
            in_code = !in_code;
            out.push_str(&blank(line));
            continue;
        }
        if in_code || trimmed.starts_with('|') {
            out.push_str(&blank(line));
            continue;
        }
        out.push_str(line);
    }
    out
}

/// Sustituye el contenido de una línea por espacios, dejando el salto de línea.
fn blank(line: &str) -> String {
    line.chars()
        .map(|c| if c == '\n' { '\n' } else { ' ' })
        .collect()
}

/// Número de línea (desde 1) del offset dado.
fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count() + 1
}

/// Primera línea del texto, sin el salto final.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

/// Alternativas de un patrón, de la más larga a la más corta.
///
/// Cada palabra de la frase se escapa y se une con `\s+`, así "sin embargo"
/// casa también con "sin  embargo". Las palabras se normalizan (minúsculas y
/// sin acentos) igual que el texto.
fn alternatives(phrases: &[String]) -> String {
    let mut unique: Vec<String> = Vec::new();
    for phrase in phrases {
        let normalized = normalize(phrase);
        if !normalized.is_empty() && !unique.contains(&normalized) {
            unique.push(normalized);
        }
    }
    unique.sort_by_key(|p| std::cmp::Reverse(p.chars().count()));
    unique
        .iter()
        .map(|phrase| {
            phrase
                .split_whitespace()
                .map(regex::escape)
                .collect::<Vec<_>>()
                .join(r"\s+")
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// Revisa el texto contra el estándar del idioma que le corresponde.
///
/// Cada regla mira la **forma** del texto, nunca su contenido: densidad de
/// conectores, palabras de relleno, modismos, longitud de las frases,
/// preámbulos, emojis y longitud total del texto.
fn check(text: &str, lists: &Lists, skip_length: bool) -> Findings {
    let normalized = normalize(text);
    let detected = detect_language(&normalized, lists);
    let Some(data) = lists.languages.get(&detected) else {
        return Findings::default();
    };

    let mut findings = Findings::default();
    check_connectors(&normalized, data, &mut findings);
    check_occurrences(
        &normalized,
        &data.filler,
        "palabra de relleno",
        &mut findings,
    );
    check_occurrences(&normalized, &data.idioms, "modismo", &mut findings);
    check_sentences(text, &mut findings);
    check_preamble(&normalized, &data.preambles, &mut findings);
    check_emojis(text, &mut findings);
    if !skip_length {
        check_length(text, &mut findings);
    }
    findings
}

/// Idioma del texto: el que más palabras funcionales tenga.
///
/// Si dos idiomas empatan, gana el idioma por defecto de las listas: con un
/// texto corto el empate es lo normal, y la lista por defecto es la que el
/// equipo usa. Sin ninguna coincidencia, también el idioma por defecto.
fn detect_language(normalized: &str, lists: &Lists) -> String {
    let mut best = lists.default_language.clone();
    let mut best_count = 0usize;
    let mut tie = false;
    for (name, data) in &lists.languages {
        let Some(matcher) = Matcher::new(&data.stopwords) else {
            continue;
        };
        let count = matcher.count(normalized);
        if count > best_count {
            best_count = count;
            best = name.clone();
            tie = false;
        } else if count == best_count && count > 0 && best != lists.default_language {
            tie = true;
        }
    }
    if tie {
        return lists.default_language.clone();
    }
    best
}

/// Regla 1: los conectores no pueden pasar del máximo del idioma.
///
/// El máximo va por cada 100 palabras: 0,8 en español, 0,5 en inglés. Menos
/// conectores está bien; el límite solo corta hacia arriba. El tope se
/// redondea hacia arriba, así que un texto corto siempre puede usar un
/// conector: en quince palabras, 0,8% daría 0,12 y no se puede roundar a
/// menos de uno. Para cada texto, el máximo es un número absoluto de
/// conectores, derivado de su longitud y del tope del idioma.
fn check_connectors(normalized: &str, data: &Language, findings: &mut Findings) {
    let Some(matcher) = Matcher::new(&data.connectors) else {
        return;
    };
    let words = count_words(normalized);
    if words == 0 {
        return;
    }
    let connectors = matcher.count(normalized);
    let max = data.max_connectors_per_100_words.unwrap_or(0.8);
    let allowed = (max * words as f64 / 100.0).ceil() as usize;
    if connectors > allowed {
        findings.errors.push(format!(
            "conectores: {connectors} en {words} palabras (máximo {allowed})"
        ));
    }
}

/// Reglas 2 y 3: cada aparición de una palabra de la lista es un error.
fn check_occurrences(normalized: &str, phrases: &[String], label: &str, findings: &mut Findings) {
    let Some(matcher) = Matcher::new(phrases) else {
        return;
    };
    for (offset, matched) in matcher.find_all(normalized) {
        findings.errors.push(format!(
            "{label}: \"{matched}\" (línea {})",
            line_of(normalized, offset)
        ));
    }
}

/// Regla 4: ninguna frase puede pasar de las palabras admitidas.
///
/// Los bloques de código y las filas de tabla no cuentan como prosa.
fn check_sentences(text: &str, findings: &mut Findings) {
    let masked = mask_non_prose(text);
    for sentence in masked.unicode_sentences() {
        let words = count_words(sentence);
        if words > MAX_SENTENCE_WORDS {
            let offset = masked.find(sentence).unwrap_or(0);
            findings.errors.push(format!(
                "frase de {words} palabras (línea {})",
                line_of(text, offset)
            ));
        }
    }
}

/// Regla 5: la primera línea no puede arrancar con un preámbulo.
fn check_preamble(normalized: &str, phrases: &[String], findings: &mut Findings) {
    let Some(matcher) = Matcher::prefix(phrases) else {
        return;
    };
    let first = normalize(first_line(normalized));
    if let Some((_, matched)) = matcher.at_start(&first) {
        findings
            .errors
            .push(format!("preámbulo: \"{matched}\" (línea 1)"));
    }
}

/// Emoji: cualquier carácter pictográfico extended.
fn check_emojis(text: &str, findings: &mut Findings) {
    static EMOJI: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\p{Extended_Pictographic}").expect("regex de emojis"));
    for found in EMOJI.find_iter(text) {
        findings.errors.push(format!(
            "emoji: \"{}\" (línea {})",
            found.as_str(),
            line_of(text, found.start())
        ));
    }
}

/// Regla 7: el texto largo se avisa, no se bloquea.
fn check_length(text: &str, findings: &mut Findings) {
    let lines = text.lines().count();
    if lines > MAX_LINES {
        findings
            .warnings
            .push(format!("{lines} líneas (máximo {MAX_LINES})"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Lists {
        load_lists()
    }

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn check_text(text: &str) -> Findings {
        check(text, &lists(), false)
    }

    fn has_error(findings: &Findings, needle: &str) -> bool {
        findings.errors.iter().any(|e| e.contains(needle))
    }

    #[test]
    fn counts_occurrences() {
        let matcher = Matcher::new(&list(&["además", "sin embargo"])).unwrap();
        let text = normalize("además, y sin embargo sin embargo");
        assert_eq!(matcher.count(&text), 3);
    }

    #[test]
    fn matches_without_case_or_accents() {
        let matcher = Matcher::new(&list(&["además"])).unwrap();
        let text = normalize("ADEMÁS y AdemAs");
        assert_eq!(matcher.count(&text), 2);
    }

    #[test]
    fn respects_word_boundaries() {
        let matcher = Matcher::new(&list(&["por"])).unwrap();
        assert_eq!(matcher.count("por pero"), 1);
    }

    #[test]
    fn matches_phrases() {
        let matcher = Matcher::new(&list(&["sin embargo"])).unwrap();
        assert_eq!(matcher.count("sin embargo, y sin  embargo"), 2);
    }

    #[test]
    fn prefers_the_longest_phrase() {
        let matcher = Matcher::new(&list(&["en resumen", "en"])).unwrap();
        let text = normalize("en resumen");
        let found = matcher.find_all(&text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, "en resumen");
    }

    #[test]
    fn detects_a_prefix() {
        let matcher = Matcher::prefix(&list(&["perfecto"])).unwrap();
        assert!(matcher.at_start(&normalize("perfecto, hacelo")).is_some());
        assert!(matcher.at_start(&normalize("¡perfecto!")).is_some());
        assert!(matcher.at_start(&normalize("no perfecto")).is_none());
    }

    #[test]
    fn an_empty_list_has_no_matcher() {
        assert!(Matcher::new(&[]).is_none());
        assert!(Matcher::prefix(&[]).is_none());
    }

    #[test]
    fn loads_the_embedded_lists() {
        let lists = lists();
        assert!(lists.languages.contains_key("es"));
        assert!(lists.languages.contains_key("en"));
        assert_eq!(lists.default_language, "es");
    }

    #[test]
    fn a_clean_text_has_no_findings() {
        let findings = check_text("Recomiendo Turso.\nPostgres agrega un servicio.");
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
        assert!(findings.warnings.is_empty());
    }

    #[test]
    fn detects_spanish() {
        let spanish = normalize("la verdad es que el equipo de trabajo no lo tiene claro");
        let english = normalize("the truth is that the team does not have it clear");
        assert_eq!(detect_language(&spanish, &lists()), "es");
        assert_eq!(detect_language(&english, &lists()), "en");
    }

    #[test]
    fn a_tie_falls_back_to_the_default_language() {
        let text = normalize("Sin embargo, además, el plan no funciona.");
        assert_eq!(detect_language(&text, &lists()), "es");
    }

    #[test]
    fn rejects_filler_words_in_spanish() {
        let findings = check_text("Básicamente el plan funciona como estaba previsto.");
        assert!(has_error(&findings, "palabra de relleno"));
    }

    #[test]
    fn rejects_filler_words_in_english() {
        let findings = check_text("Basically the plan works as expected today.");
        assert!(has_error(&findings, "palabra de relleno"));
    }

    #[test]
    fn rejects_idioms_in_spanish() {
        let findings = check_text("El agente está al pedo con la tarea.");
        assert!(has_error(&findings, "modismo"));
    }

    #[test]
    fn rejects_idioms_in_english() {
        let findings = check_text("The agent is under the weather today.");
        assert!(has_error(&findings, "modismo"));
    }

    #[test]
    fn rejects_a_long_sentence() {
        let sentence = "el equipo ".repeat(12);
        let findings = check_text(&sentence);
        assert!(has_error(&findings, "frase de"));
    }

    #[test]
    fn ignores_code_blocks_and_table_rows() {
        let long = "palabra ".repeat(30);
        let text = format!("```\n{long}\n```\n| a | {long} |\n");
        let findings = check_text(&text);
        assert!(!has_error(&findings, "frase de"), "{:?}", findings.errors);
    }

    #[test]
    fn rejects_a_preamble_on_the_first_line() {
        let findings = check_text("Perfecto, lo hago así.\nSegunda línea.");
        assert!(has_error(&findings, "preámbulo"));
    }

    #[test]
    fn rejects_an_emoji() {
        let findings = check_text("Listo 👍\nSegunda línea.");
        assert!(has_error(&findings, "emoji"));
    }

    #[test]
    fn warns_about_long_text_only() {
        let text = (0..20)
            .map(|i| format!("línea {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let findings = check(&text, &lists(), false);
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
        assert!(findings.warnings.iter().any(|w| w.contains("20 líneas")));
    }

    #[test]
    fn the_long_flag_drops_the_length_warning() {
        let text = (0..20)
            .map(|i| format!("línea {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let findings = check(&text, &lists(), true);
        assert!(findings.warnings.is_empty());
    }

    #[test]
    fn rejects_too_many_connectors() {
        let text = "Además, sin embargo, por lo tanto. ".repeat(4);
        let findings = check_text(&text);
        assert!(has_error(&findings, "conectores"));
    }

    #[test]
    fn accepts_few_connectors() {
        let text = "Recomiendo Turso. Postgres agrega un servicio. SQLite no se comparte.";
        let findings = check_text(text);
        assert!(!has_error(&findings, "conectores"), "{:?}", findings.errors);
    }

    #[test]
    fn a_short_text_may_use_one_connector() {
        let findings = check_text("Recomiendo Turso, sin embargo, para el equipo.");
        assert!(!has_error(&findings, "conectores"), "{:?}", findings.errors);
    }

    #[test]
    fn a_short_text_may_not_use_two_connectors() {
        let findings = check_text("Sin embargo, además, el plan no funciona.");
        assert!(has_error(&findings, "conectores"), "{:?}", findings.errors);
    }

    #[test]
    fn normalize_lowercases_and_strips_accents() {
        assert_eq!(normalize("Érase una vez, Añil"), "erase una vez, anil");
    }

    #[test]
    fn normalize_keeps_the_length() {
        for text in ["Añil", "Érase", "naïve", "Ökonomie"] {
            assert_eq!(normalize(text).chars().count(), text.chars().count());
        }
    }

    #[test]
    fn counts_words() {
        assert_eq!(count_words("hola mundo"), 2);
        assert_eq!(count_words("uno, dos; tres"), 3);
        assert_eq!(count_words("   "), 0);
    }

    #[test]
    fn masks_code_blocks_and_table_rows() {
        let text = "texto\n```rust\nlet x = 1;\n```\n| a | b |\nfin\n";
        let masked = mask_non_prose(text);
        assert!(masked.contains("texto"));
        assert!(!masked.contains("let x"));
        assert!(!masked.contains("| a |"));
        assert!(masked.contains("fin"));
        assert_eq!(masked.lines().count(), text.lines().count());
    }

    #[test]
    fn finds_the_line_of_an_offset() {
        let text = "uno\ndos\ntres";
        assert_eq!(line_of(text, 0), 1);
        assert_eq!(line_of(text, 4), 2);
        assert_eq!(line_of(text, 8), 3);
    }

    #[test]
    fn reads_the_first_line() {
        assert_eq!(first_line("hola\nmundo"), "hola");
        assert_eq!(first_line(""), "");
    }
}
