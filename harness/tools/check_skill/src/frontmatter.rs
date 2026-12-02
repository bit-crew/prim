//! El frontmatter de una skill: el bloque YAML al principio del `SKILL.md`.

use serde_yaml::{Mapping, Value};

/// Extrae el frontmatter del contenido de un `SKILL.md`.
///
/// Sin bloque de frontmatter, o con un YAML inválido, devuelve `None`.
pub fn parse(content: &str) -> Option<Mapping> {
    let rest = content.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    let block = &rest[..end];
    let value: Value = serde_yaml::from_str(block).ok()?;
    match value {
        Value::Mapping(map) => Some(map),
        _ => None,
    }
}

/// El valor de una clave, como texto.
pub fn string(map: &Mapping, key: &str) -> Option<String> {
    let value = map.get(Value::String(key.to_string()))?;
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Las claves que el harness admite en el frontmatter de una skill.
///
/// Son las del estándar de Agent Skills más las dos que ZeroClaw usa de forma
/// nativa (`always` y `tags`). Cualquier otra clave es un error: casi siempre
/// es una falta de ortografía o un resto de otra versión.
pub const ALLOWED_KEYS: &[&str] = &[
    "name",
    "description",
    "license",
    "compatibility",
    "metadata",
    "allowed-tools",
    "disable-model-invocation",
    "always",
    "tags",
];

/// Las claves que aparecen en el frontmatter, en orden.
pub fn keys(map: &Mapping) -> Vec<String> {
    map.iter()
        .filter_map(|(key, _)| key.as_str().map(|s| s.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_frontmatter() {
        let content = "---\nname: logging\ndescription: \"Como loguear\"\n---\n\n# Logging\n";
        let map = parse(content).expect("frontmatter");
        assert_eq!(string(&map, "name").as_deref(), Some("logging"));
        assert_eq!(string(&map, "description").as_deref(), Some("Como loguear"));
    }

    #[test]
    fn parses_a_folded_description() {
        let content =
            "---\nname: migration\ndescription: >\n  Primera linea\n  Segunda linea\n---\nbody\n";
        let map = parse(content).expect("frontmatter");
        let description = string(&map, "description").unwrap();
        assert!(description.contains("Primera linea"));
        assert!(description.contains("Segunda linea"));
    }

    #[test]
    fn without_frontmatter_there_is_none() {
        assert!(parse("# Logging\n").is_none());
    }

    #[test]
    fn an_invalid_block_is_none() {
        assert!(parse("---\nname: [unclosed\n---\nbody\n").is_none());
    }

    #[test]
    fn lists_the_keys() {
        let content = "---\nname: logging\ntags: [a, b]\n---\nbody\n";
        let map = parse(content).expect("frontmatter");
        assert_eq!(keys(&map), vec!["name".to_string(), "tags".to_string()]);
    }
}
