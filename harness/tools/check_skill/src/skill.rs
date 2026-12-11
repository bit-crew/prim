//! Las reglas de formato que tiene que cumplir una skill.
//!
//! El estándar es el de Agent Skills (`agentskills.io`), con las dos claves que
//! ZeroClaw usa de forma nativa. Ver `harness/skills/README.md` para el
//! detalle.

use crate::frontmatter;
use regex::Regex;
use std::path::Path;

/// Máximo de caracteres del nombre.
pub const MAX_NAME: usize = 64;

/// Máximo de caracteres de la descripción.
pub const MAX_DESCRIPTION: usize = 1024;

/// Máximo de tamaño del `SKILL.md`.
pub const MAX_SKILL_MD_BYTES: u64 = 50 * 1024;

/// A partir de estas líneas, el `SKILL.md` es demasiado largo.
pub const MAX_SKILL_MD_LINES: usize = 500;

/// Las carpetas que se admiten dentro de una skill.
pub const ALLOWED_DIRS: &[&str] = &["scripts", "references", "assets"];

/// Hallazgos de una revisión.
#[derive(Debug, Default)]
pub struct Findings {
    /// Errores: hay que corregirlos, la salida termina con código 1.
    pub errors: Vec<String>,
    /// Avisos: informan, la salida termina con código 0.
    pub warnings: Vec<String>,
}

/// Revisa una carpeta de skill y devuelve los problemas que encuentra.
///
/// La carpeta tiene que ser una skill: con un `SKILL.md` adentro.
pub fn check(dir: &Path) -> Findings {
    let mut findings = Findings::default();
    let skill_md = dir.join("SKILL.md");

    let Ok(content) = std::fs::read_to_string(&skill_md) else {
        findings
            .errors
            .push(format!("falta SKILL.md en {}", dir.display()));
        return findings;
    };

    check_size(&skill_md, &content, &mut findings);
    let Some(map) = frontmatter::parse(&content) else {
        findings.errors.push(format!(
            "frontmatter inválido o ausente en {}",
            skill_md.display()
        ));
        return findings;
    };
    check_keys(&map, &mut findings);
    check_name(dir, &map, &mut findings);
    check_description(&map, &mut findings);
    check_layout(dir, &mut findings);
    findings
}

/// El `SKILL.md` no se pasa del tamaño máximo; con muchas líneas, avisa.
fn check_size(path: &Path, content: &str, findings: &mut Findings) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > MAX_SKILL_MD_BYTES {
            findings.errors.push(format!(
                "SKILL.md de {} bytes (máximo {MAX_SKILL_MD_BYTES})",
                meta.len()
            ));
        }
    }
    let lines = content.lines().count();
    if lines > MAX_SKILL_MD_LINES {
        findings.warnings.push(format!(
            "SKILL.md de {lines} líneas (máximo {MAX_SKILL_MD_LINES})"
        ));
    }
}

/// Solo las claves del estándar (más `always` y `tags`).
fn check_keys(map: &serde_yaml::Mapping, findings: &mut Findings) {
    for key in frontmatter::keys(map) {
        if !frontmatter::ALLOWED_KEYS.contains(&key.as_str()) {
            findings
                .errors
                .push(format!("clave desconocida: \"{key}\""));
        }
    }
}

/// El nombre es kebab-case, tiene largo razonable y es el de la carpeta.
fn check_name(dir: &Path, map: &serde_yaml::Mapping, findings: &mut Findings) {
    let folder = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let Some(name) = frontmatter::string(map, "name") else {
        findings
            .errors
            .push(format!("falta \"name\" (la carpeta es {folder})"));
        return;
    };
    let pattern = Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").expect("regex de nombres");
    if !pattern.is_match(&name) {
        findings.errors.push(format!(
            "name inválido: \"{name}\" (solo minúsculas, números y guiones)"
        ));
    }
    if name.len() > MAX_NAME {
        findings.errors.push(format!(
            "name de {} caracteres (máximo {MAX_NAME})",
            name.len()
        ));
    }
    if name != folder {
        findings.errors.push(format!(
            "name \"{name}\" no coincide con la carpeta \"{folder}\""
        ));
    }
}

/// La descripción existe y entra en el tamaño.
fn check_description(map: &serde_yaml::Mapping, findings: &mut Findings) {
    let Some(description) = frontmatter::string(map, "description") else {
        findings.errors.push("falta \"description\"".to_string());
        return;
    };
    if description.trim().is_empty() {
        findings.errors.push("\"description\" vacía".to_string());
        return;
    }
    if description.chars().count() > MAX_DESCRIPTION {
        findings.errors.push(format!(
            "description de {} caracteres (máximo {MAX_DESCRIPTION})",
            description.chars().count()
        ));
    }
}

/// Dentro de la skill solo están `SKILL.md` y las carpetas permitidas, y no hay
/// symlinks.
fn check_layout(dir: &Path, findings: &mut Findings) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        findings
            .errors
            .push(format!("no se pudo leer {}", dir.display()));
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_symlink() {
            findings.errors.push(format!("symlink: {name}"));
            continue;
        }
        if path.is_dir() {
            if !ALLOWED_DIRS.contains(&name.as_str()) {
                findings
                    .errors
                    .push(format!("carpeta no permitida: {name}"));
            }
            check_symlinks(&path, findings);
            continue;
        }
        if name != "SKILL.md" {
            findings
                .errors
                .push(format!("archivo fuera de lugar: {name}"));
        }
    }
}

/// Ningún symlink dentro de la skill.
fn check_symlinks(dir: &Path, findings: &mut Findings) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_symlink() {
            findings.errors.push(format!("symlink: {name}"));
        } else if path.is_dir() {
            check_symlinks(&path, findings);
        }
    }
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

    #[test]
    fn a_valid_skill_has_no_findings() {
        let root = temp_dir("valid");
        let dir = root.join("logging");
        write(
            &dir,
            "SKILL.md",
            "---\nname: logging\ndescription: \"Como loguear\"\n---\n\n# Logging\n",
        );
        let findings = check(&dir);
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_skill_without_skill_md_is_an_error() {
        let root = temp_dir("empty");
        let dir = root.join("vacia");
        std::fs::create_dir_all(&dir).expect("dir");
        let findings = check(&dir);
        assert!(findings.errors.iter().any(|e| e.contains("falta SKILL.md")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_frontmatter_is_an_error() {
        let root = temp_dir("nofront");
        let dir = root.join("x");
        write(&dir, "SKILL.md", "# Sin frontmatter\n");
        let findings = check(&dir);
        assert!(findings
            .errors
            .iter()
            .any(|e| e.contains("frontmatter inválido")));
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
        let findings = check(&dir);
        assert!(findings.errors.iter().any(|e| e.contains("scope")));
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
        let findings = check(&dir);
        assert!(findings
            .errors
            .iter()
            .any(|e| e.contains("no coincide con la carpeta")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_description_is_required() {
        let root = temp_dir("desc");
        let dir = root.join("x");
        write(&dir, "SKILL.md", "---\nname: x\n---\nbody\n");
        let findings = check(&dir);
        assert!(findings.errors.iter().any(|e| e.contains("description")));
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
        let findings = check(&dir);
        assert!(findings
            .errors
            .iter()
            .any(|e| e.contains("carpeta no permitida")));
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
        let findings = check(&dir);
        assert!(findings
            .errors
            .iter()
            .any(|e| e.contains("archivo fuera de lugar")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
