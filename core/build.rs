//! El build script del Core: embebe el contenido canonico.
//!
//! El contenido son las skills que el Core sirve por MCP. El binario las
//! lleva dentro: no hay nada que instalar al lado, y el digest y el tamano
//! que el manifiesto anuncia son los de los bytes que se sirven.
//!
//! El modulo generado vive en `OUT_DIR` y lo incluye `api::skills`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let raiz = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let contenido = raiz.join("content/skills");
    println!("cargo:rerun-if-changed=content/skills");

    let mut archivos: Vec<String> = Vec::new();
    recorrer(&contenido, &contenido, &mut archivos).expect("no se pudo leer el contenido canonico");
    archivos.sort();

    let destino =
        PathBuf::from(std::env::var("OUT_DIR").expect("no hay OUT_DIR")).join("contenido.rs");
    let mut codigo = String::new();
    writeln!(
        codigo,
        "// El contenido canonico embebido: lo genero el build script.\n\
         //\n\
         // Cada entrada es la ruta dentro de `content/skills` y sus bytes.\n"
    )
    .expect("no se pudo escribir el modulo");
    writeln!(codigo, "pub static ARCHIVOS: &[(&str, &[u8])] = &[").expect("no se pudo escribir");
    for relativo in &archivos {
        writeln!(
            codigo,
            "    ({:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/content/skills/{}\"))),",
            relativo, relativo
        )
        .expect("no se pudo escribir");
    }
    writeln!(codigo, "];").expect("no se pudo escribir");
    std::fs::write(&destino, codigo).expect("no se pudo escribir el modulo generado");
}

/// Los archivos de una carpeta, con su ruta relativa.
///
/// Las carpetas vacías no se anotan: una skill sin archivos no es una skill.
fn recorrer(base: &Path, carpeta: &Path, salida: &mut Vec<String>) -> std::io::Result<()> {
    for entrada in std::fs::read_dir(carpeta)? {
        let entrada = entrada?;
        let camino = entrada.path();
        if camino.is_dir() {
            recorrer(base, &camino, salida)?;
            continue;
        }
        let relativa = camino
            .strip_prefix(base)
            .map_err(|e| std::io::Error::other(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        salida.push(relativa);
    }
    Ok(())
}
