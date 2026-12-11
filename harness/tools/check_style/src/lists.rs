//! Listas de palabras por idioma y los patrones que las detectan.
//!
//! Las listas viven en `lists.json`, embebido en el binario con `include_str!`.
//! Para ampliar el estándar alcanza con editar ese JSON: agregar un idioma es
//! agregar una entrada con sus listas y, si hace falta, su límite de
//! conectores. No hay que tocar el código.

use crate::text::normalize;
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Listas de un idioma.
#[derive(Debug, Deserialize)]
pub struct Language {
    /// Palabras funcionales: se usan para detectar el idioma del texto.
    pub stopwords: Vec<String>,
    /// Conectores del discurso: cada aparición cuenta para la densidad.
    pub connectors: Vec<String>,
    /// Palabras de relleno: no aportan información.
    pub filler: Vec<String>,
    /// Modismos y regionalismos.
    pub idioms: Vec<String>,
    /// Palabras de preámbulo: no pueden empezar la primera línea.
    pub preambles: Vec<String>,
    /// Conectores admitidos cada 100 palabras (`1.8` = 1,8 %).
    #[serde(default)]
    pub max_connectors_per_100_words: Option<f64>,
}

/// Todas las listas, por idioma.
#[derive(Debug, Deserialize)]
pub struct Lists {
    /// Idioma asumido cuando el texto no permite decidir.
    pub default_language: String,
    /// Los idiomas disponibles.
    pub languages: BTreeMap<String, Language>,
}

impl Lists {
    /// Carga las listas embebidas en el binario.
    pub fn load() -> Self {
        serde_json::from_str(include_str!("../lists.json")).expect("lists.json válido")
    }

    /// Las listas de un idioma, si existe.
    pub fn language(&self, name: &str) -> Option<&Language> {
        self.languages.get(name)
    }
}

/// Patrón que encuentra palabras o frases de una lista.
///
/// El texto que se busca debe venir normalizado (ver [`crate::text::normalize`]):
/// las listas se normalizan al compilar el patrón, así que minúsculas y
/// acentos tienen que estar resueltos de los dos lados.
pub struct Matcher {
    regex: Regex,
}

impl Matcher {
    /// Compone el patrón de una lista de palabras o frases.
    ///
    /// Las alternativas se ordenan de más larga a más corta para que el
    /// emparejamiento prefiera la frase completa sobre una parte de ella.
    pub fn new(phrases: &[String]) -> Option<Self> {
        let alternatives = alternatives(phrases);
        if alternatives.is_empty() {
            return None;
        }
        let regex = Regex::new(&format!(r"\b(?:{alternatives})\b")).ok()?;
        Some(Self { regex })
    }

    /// Compone el patrón de preámbulo: casa al principio de una línea,
    /// admitiendo puntuación inicial (`¡Perfecto!`).
    pub fn prefix(phrases: &[String]) -> Option<Self> {
        let alternatives = alternatives(phrases);
        if alternatives.is_empty() {
            return None;
        }
        let regex = Regex::new(&format!(r"^[^\p{{L}}\p{{N}}]*(?:{alternatives})\b")).ok()?;
        Some(Self { regex })
    }

    /// Cuántas veces aparece la lista en el texto.
    pub fn count(&self, text: &str) -> usize {
        self.regex.find_iter(text).count()
    }

    /// Todas las apariciones, con su offset y el texto casado.
    pub fn find_all<'t>(&self, text: &'t str) -> Vec<(usize, &'t str)> {
        self.regex
            .find_iter(text)
            .map(|m| (m.start(), m.as_str()))
            .collect()
    }

    /// La aparición que abre el texto, si el texto arranca con la lista.
    pub fn at_start<'t>(&self, text: &'t str) -> Option<(usize, &'t str)> {
        self.regex
            .find(text)
            .filter(|m| m.start() == 0)
            .map(|m| (m.start(), m.as_str()))
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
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
        let lists = Lists::load();
        assert!(lists.language("es").is_some());
        assert!(lists.language("en").is_some());
        assert_eq!(lists.default_language, "es");
    }
}
