//! `check_skill` — verifica el **formato** de las skills del harness.
//!
//! Revisa que cada skill cumpla el estándar de Agent Skills: frontmatter
//! válido, claves conocidas, `name` igual a la carpeta, descripción presente,
//! solo las carpetas permitidas y sin symlinks.
//!
//! Contrato de salida:
//!
//! - Todo bien: código 0, sin salida.
//! - Errores: código 1, una línea por error en `stderr`, con prefijo
//!   `error: `.
//! - Avisos: código 0, una línea por aviso en `stderr`, con prefijo
//!   `aviso: `.
//!
//! Cada argumento es una skill (una carpeta con `SKILL.md`) o una carpeta que
//! contiene skills. El detalle del estándar está en `harness/skills/README.md`.

use regex::Regex;
use serde_yaml::{Mapping, Value};
use std::path::{Path, PathBuf};

/// Máximo de caracteres del nombre.
const MAX_NAME: usize = 64;

/// Máximo de caracteres de la descripción.
const MAX_DESCRIPTION: usize = 1024;

/// Máximo de tamaño del `SKILL.md`.
const MAX_SKILL_MD_BYTES: u64 = 50 * 1024;

/// A partir de estas líneas, el `SKILL.md` es demasiado largo.
const MAX_SKILL_MD_LINES: usize = 500;

/// Las carpetas que se admiten dentro de una skill.
const ALLOWED_DIRS: &[&str] = &["scripts", "references", "assets"];

/// Las claves que el harness admite en el frontmatter de una skill.
///
/// Son las del estándar de Agent Skills más las dos que algunos runtimes de
/// agentes usan de forma nativa (`always` y `tags`). Cualquier otra clave es
/// un error: casi siempre es una falta de ortografía o un resto de otra
/// versión.
const ALLOWED_KEYS: &[&str] = &[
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return;
    }
    if args.is_empty() {
        eprintln!("error: falta indicar qué skills revisar");
        print_usage();
        std::process::exit(2);
    }

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for arg in &args {
        let path = PathBuf::from(arg);
        let skills = match skills_under(&path) {
            Ok(skills) => skills,
            Err(message) => {
                errors.push(message);
                continue;
            }
        };
        for dir in skills {
            check_skill(&dir, &mut errors, &mut warnings);
        }
    }

    for error in &errors {
        eprintln!("error: {error}");
    }
    for warning in &warnings {
        eprintln!("aviso: {warning}");
    }
    if !errors.is_empty() {
        std::process::exit(1);
    }
}

/// Las skills que hay que revisar dentro de una ruta.
///
/// Si la ruta es una skill (tiene `SKILL.md`), se revisa esa. Si es una
/// carpeta que contiene skills, se revisan sus subcarpetas con `SKILL.md`.
fn skills_under(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.is_dir() {
        return Err(format!("no existe: {}", path.display()));
    }
    if path.join("SKILL.md").is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    let entries = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut skills: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("SKILL.md").is_file())
        .collect();
    skills.sort();
    Ok(skills)
}

/// Revisa una carpeta de skill y anota los problemas que encuentra.
///
/// La carpeta tiene que ser una skill: con un `SKILL.md` adentro.
fn check_skill(dir: &Path, errors: &mut Vec<String>, warnings: &mut Vec<String>) {
    let skill_md = dir.join("SKILL.md");

    let Ok(content) = std::fs::read_to_string(&skill_md) else {
        errors.push(format!("falta SKILL.md en {}", dir.display()));
        return;
    };

    check_size(&skill_md, &content, errors, warnings);
    let Some(map) = parse_frontmatter(&content) else {
        errors.push(format!(
            "frontmatter inválido o ausente en {}",
            skill_md.display()
        ));
        return;
    };
    check_keys(&map, errors);
    check_name(dir, &map, errors);
    check_description(&map, errors);
    check_layout(dir, errors);
}

/// El `SKILL.md` no se pasa del tamaño máximo; con muchas líneas, avisa.
fn check_size(path: &Path, content: &str, errors: &mut Vec<String>, warnings: &mut Vec<String>) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > MAX_SKILL_MD_BYTES {
            errors.push(format!(
                "SKILL.md de {} bytes (máximo {MAX_SKILL_MD_BYTES})",
                meta.len()
            ));
        }
    }
    let lines = content.lines().count();
    if lines > MAX_SKILL_MD_LINES {
        warnings.push(format!(
            "SKILL.md de {lines} líneas (máximo {MAX_SKILL_MD_LINES})"
        ));
    }
}

/// Solo las claves del estándar (más `always` y `tags`).
fn check_keys(map: &Mapping, errors: &mut Vec<String>) {
    for key in frontmatter_keys(map) {
        if !ALLOWED_KEYS.contains(&key.as_str()) {
            errors.push(format!("clave desconocida: \"{key}\""));
        }
    }
}

/// El nombre es kebab-case, tiene largo razonable y es el de la carpeta.
fn check_name(dir: &Path, map: &Mapping, errors: &mut Vec<String>) {
    let folder = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let Some(name) = frontmatter_string(map, "name") else {
        errors.push(format!("falta \"name\" (la carpeta es {folder})"));
        return;
    };
    let pattern = Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").expect("regex de nombres");
    if !pattern.is_match(&name) {
        errors.push(format!(
            "name inválido: \"{name}\" (solo minúsculas, números y guiones)"
        ));
    }
    if name.len() > MAX_NAME {
        errors.push(format!(
            "name de {} caracteres (máximo {MAX_NAME})",
            name.len()
        ));
    }
    if name != folder {
        errors.push(format!(
            "name \"{name}\" no coincide con la carpeta \"{folder}\""
        ));
    }
}

/// La descripción existe y entra en el tamaño.
fn check_description(map: &Mapping, errors: &mut Vec<String>) {
    let Some(description) = frontmatter_string(map, "description") else {
        errors.push("falta \"description\"".to_string());
        return;
    };
    if description.trim().is_empty() {
        errors.push("\"description\" vacía".to_string());
        return;
    }
    if description.chars().count() > MAX_DESCRIPTION {
        errors.push(format!(
            "description de {} caracteres (máximo {MAX_DESCRIPTION})",
            description.chars().count()
        ));
    }
}

/// Dentro de la skill solo están `SKILL.md` y las carpetas permitidas, y no hay
/// symlinks.
fn check_layout(dir: &Path, errors: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        errors.push(format!("no se pudo leer {}", dir.display()));
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_symlink() {
            errors.push(format!("symlink: {name}"));
            continue;
        }
        if path.is_dir() {
            if !ALLOWED_DIRS.contains(&name.as_str()) {
                errors.push(format!("carpeta no permitida: {name}"));
            }
            check_symlinks(&path, errors);
            continue;
        }
        if name != "SKILL.md" {
            errors.push(format!("archivo fuera de lugar: {name}"));
        }
    }
}

/// Ningún symlink dentro de la skill.
fn check_symlinks(dir: &Path, errors: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_symlink() {
            errors.push(format!("symlink: {name}"));
        } else if path.is_dir() {
            check_symlinks(&path, errors);
        }
    }
}

/// Extrae el frontmatter del contenido de un `SKILL.md`.
///
/// Sin bloque de frontmatter, o con un YAML inválido, devuelve `None`.
fn parse_frontmatter(content: &str) -> Option<Mapping> {
    let rest = content.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    let block = &rest[..end];
    let value: Value = serde_yaml::from_str(block).ok()?;
    match value {
        Value::Mapping(map) => Some(map),
        _ => None,
    }
}

/// El valor de una clave del frontmatter, como texto.
fn frontmatter_string(map: &Mapping, key: &str) -> Option<String> {
    let value = map.get(Value::String(key.to_string()))?;
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Las claves que aparecen en el frontmatter, en orden.
fn frontmatter_keys(map: &Mapping) -> Vec<String> {
    map.iter()
        .filter_map(|(key, _)| key.as_str().map(|s| s.to_string()))
        .collect()
}

/// Imprime cómo se usa el binario.
fn print_usage() {
    eprintln!(
        "check_skill — verifica el formato de las skills del harness.

Uso:
  check_skill <ruta>...

Cada ruta es una skill (carpeta con SKILL.md) o una carpeta que contiene
skills.

Contrato:
  todo bien    salida 0, sin salida
  con errores  salida 1, una línea por error en stderr con prefijo \"error: \"
  con avisos   salida 0, una línea por aviso en stderr con prefijo \"aviso: \""
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::create_dir_all(dir).expect("dir");
        std::fs::write(dir.join(name), body).expect("archivo");
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("check_skill_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    /// Revisa una skill y devuelve los errores y los avisos que encuentra.
    fn check(dir: &Path) -> (Vec<String>, Vec<String>) {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        check_skill(dir, &mut errors, &mut warnings);
        (errors, warnings)
    }

    #[test]
    fn a_valid_skill_has_no_findings() {
        let root = temp_dir("valid");
        let dir = root.join("logging");
        write(
            &dir,
            "SKILL.md",
            "---\nname: logging\ndescription: \"Como loguear\"\n---\n\n# Logging\n",
        );
        let (errors, _) = check(&dir);
        assert!(errors.is_empty(), "{errors:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_skill_without_skill_md_is_an_error() {
        let root = temp_dir("empty");
        let dir = root.join("vacia");
        std::fs::create_dir_all(&dir).expect("dir");
        let (errors, _) = check(&dir);
        assert!(errors.iter().any(|e| e.contains("falta SKILL.md")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_frontmatter_is_an_error() {
        let root = temp_dir("nofront");
        let dir = root.join("x");
        write(&dir, "SKILL.md", "# Sin frontmatter\n");
        let (errors, _) = check(&dir);
        assert!(errors.iter().any(|e| e.contains("frontmatter inválido")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        let root = temp_dir("unknown");
        let dir = root.join("x");
        write(
            &dir,
            "SKILL.md",
            "---\nname: x\ndescription: \"d\"\nscope: \"s\"\n---\nbody\n",
        );
        let (errors, _) = check(&dir);
        assert!(errors.iter().any(|e| e.contains("scope")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_name_must_match_the_folder() {
        let root = temp_dir("name");
        let dir = root.join("logging");
        write(
            &dir,
            "SKILL.md",
            "---\nname: \"Logging\"\ndescription: \"d\"\n---\nbody\n",
        );
        let (errors, _) = check(&dir);
        assert!(errors
            .iter()
            .any(|e| e.contains("no coincide con la carpeta")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_description_is_required() {
        let root = temp_dir("desc");
        let dir = root.join("x");
        write(&dir, "SKILL.md", "---\nname: x\n---\nbody\n");
        let (errors, _) = check(&dir);
        assert!(errors.iter().any(|e| e.contains("description")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_allowed_folders_are_accepted() {
        let root = temp_dir("layout");
        let dir = root.join("x");
        write(
            &dir,
            "SKILL.md",
            "---\nname: x\ndescription: \"d\"\n---\nbody\n",
        );
        std::fs::create_dir_all(dir.join("notas")).expect("dir");
        let (errors, _) = check(&dir);
        assert!(errors.iter().any(|e| e.contains("carpeta no permitida")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_outside_skill_md_is_an_error() {
        let root = temp_dir("stray");
        let dir = root.join("x");
        write(
            &dir,
            "SKILL.md",
            "---\nname: x\ndescription: \"d\"\n---\nbody\n",
        );
        write(&dir, "README.md", "notas\n");
        let (errors, _) = check(&dir);
        assert!(errors.iter().any(|e| e.contains("archivo fuera de lugar")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_a_frontmatter() {
        let content = "---\nname: logging\ndescription: \"Como loguear\"\n---\n\n# Logging\n";
        let map = parse_frontmatter(content).expect("frontmatter");
        assert_eq!(frontmatter_string(&map, "name").as_deref(), Some("logging"));
        assert_eq!(
            frontmatter_string(&map, "description").as_deref(),
            Some("Como loguear")
        );
    }

    #[test]
    fn parses_a_folded_description() {
        let content =
            "---\nname: migration\ndescription: >\n  Primera linea\n  Segunda linea\n---\nbody\n";
        let map = parse_frontmatter(content).expect("frontmatter");
        let description = frontmatter_string(&map, "description").unwrap();
        assert!(description.contains("Primera linea"));
        assert!(description.contains("Segunda linea"));
    }

    #[test]
    fn without_frontmatter_there_is_none() {
        assert!(parse_frontmatter("# Logging\n").is_none());
    }

    #[test]
    fn an_invalid_block_is_none() {
        assert!(parse_frontmatter("---\nname: [unclosed\n---\nbody\n").is_none());
    }

    #[test]
    fn lists_the_keys() {
        let content = "---\nname: logging\ntags: [a, b]\n---\nbody\n";
        let map = parse_frontmatter(content).expect("frontmatter");
        assert_eq!(
            frontmatter_keys(&map),
            vec!["name".to_string(), "tags".to_string()]
        );
    }
}
