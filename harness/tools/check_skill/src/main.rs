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

mod frontmatter;
mod skill;

use std::path::{Path, PathBuf};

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
            let findings = skill::check(&dir);
            errors.extend(findings.errors);
            warnings.extend(findings.warnings);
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
