//! Las reglas del estándar de estilo.
//!
//! Cada regla mira la **forma** del texto, nunca su contenido: densidad de
//! conectores, palabras de relleno, modismos, longitud de las frases,
//! preámbulos, emojis y longitud total del texto.

use crate::lists::{Language, Lists, Matcher};
use crate::text::{count_words, first_line, line_of, mask_non_prose, normalize};
use regex::Regex;
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;

/// Máximo de palabras por frase.
pub const MAX_SENTENCE_WORDS: usize = 20;

/// Máximo de líneas antes de avisar.
pub const MAX_LINES: usize = 15;

/// Hallazgos de una revisión.
#[derive(Debug, Default)]
pub struct Findings {
    /// Errores: hay que corregirlos, la salida termina con código 1.
    pub errors: Vec<String>,
    /// Avisos: informan, la salida termina con código 0.
    pub warnings: Vec<String>,
}

/// Revisa el texto contra el estándar del idioma que le corresponde.
pub fn check(text: &str, lists: &Lists, skip_length: bool) -> Findings {
    let normalized = normalize(text);
    let language = detect_language(&normalized, lists);
    let Some(data) = lists.language(&language) else {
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
pub fn detect_language(normalized: &str, lists: &Lists) -> String {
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
        Lists::load()
    }

    fn check_text(text: &str) -> Findings {
        check(text, &lists(), false)
    }

    fn has_error(findings: &Findings, needle: &str) -> bool {
        findings.errors.iter().any(|e| e.contains(needle))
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
}
