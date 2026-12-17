//! El flujo del ticket por el binario: la misma escalera que usa un agente.
//!
//! Cada test corre el binario de verdad contra una base temporal, así que
//! cubre el contrato de salida: código 0 cuando todo bien, código 1 con una
//! línea `error: ` por problema.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Un instante, para que cada test tenga su base.
fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

/// La base temporal de un test.
fn base(nombre: &str) -> PathBuf {
    let carpeta = std::env::temp_dir().join(format!("docs-cli-{nombre}-{}", unique()));
    std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
    carpeta.join("docs.db")
}

/// Corre el binario y devuelve el código, la salida y el error.
fn correr(dsn: &Path, args: &[&str]) -> (i32, String, String) {
    let salida = Command::new(env!("CARGO_BIN_EXE_docs"))
        .env("PRIM_DOCS_DSN", dsn)
        .env("HOME", dsn.parent().expect("la base no tiene carpeta"))
        .args(args)
        .output()
        .expect("no se pudo correr el binario");
    (
        salida.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&salida.stdout).to_string(),
        String::from_utf8_lossy(&salida.stderr).to_string(),
    )
}

/// El contrato de un ticket, en un archivo.
fn contrato(carpeta: &Path) -> PathBuf {
    let ruta = carpeta.join("contrato.md");
    std::fs::write(
        &ruta,
        "# Agregar el comando de tickets\n\nCriterio: el comando existe.\n",
    )
    .expect("no se pudo escribir el contrato");
    ruta
}

/// Crea un ticket y devuelve su id y su hash.
fn crear(dsn: &Path, carpeta: &Path) -> (String, String) {
    let ruta = contrato(carpeta);
    let (codigo, salida, error) = correr(
        dsn,
        &[
            "ticket",
            "create",
            "--file",
            ruta.to_str().expect("ruta invalida"),
            "--title",
            "Agregar el comando de tickets",
            "--kind",
            "codigo",
            "--executor",
            "cag",
            "--risk",
            "medio",
        ],
    );
    assert_eq!(codigo, 0, "no se pudo crear el ticket: {error}");
    let linea = salida.trim().to_string();
    let hash = linea
        .split_whitespace()
        .last()
        .expect("sin hash")
        .to_string();
    ("T-001".to_string(), hash)
}

#[test]
fn el_ticket_nace_draft_y_el_codigo_lo_aprueba_una_persona() {
    let dsn = base("nace");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);

    let (codigo, salida, error) = correr(&dsn, &["tickets"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(
        salida.contains("DRAFT"),
        "el ticket no nació en DRAFT: {salida}"
    );

    // El OAS no aprueba código: lo aprueba una persona.
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "APPROVED", "--actor", "oas"],
    );
    assert_eq!(codigo, 1);
    assert!(error.contains("error: "), "{error}");

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "APPROVED",
            "--actor",
            "persona",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    // De APPROVED a READY lo pasa el OAS.
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "READY", "--actor", "persona"],
    );
    assert_eq!(codigo, 1, "solo el OAS pasa a READY");
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "READY", "--actor", "oas"],
    );
    assert_eq!(codigo, 0, "{error}");

    // De READY lo toma su ejecutor, no el OAS.
    let (codigo, _, _) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "oas",
        ],
    );
    assert_eq!(codigo, 1, "el OAS no toma el ticket de otro");
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
}

#[test]
fn el_hash_detecta_el_contrato_cambiado() {
    let dsn = base("hash");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, hash) = crear(&dsn, &carpeta);

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--verify", "--hash", &hash]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&hash), "{salida}");

    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--verify", "--hash", "0000000000000000"],
    );
    assert_eq!(
        codigo, 1,
        "un hash que no es el del contrato tiene que fallar"
    );
    assert!(error.contains("error: "), "{error}");
}

#[test]
fn el_bloqueo_parcial_no_mueve_el_ticket() {
    let dsn = base("bloqueo");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    for (estado, actor) in [
        ("APPROVED", "persona"),
        ("READY", "oas"),
        ("IN_PROGRESS", "cag"),
    ] {
        let (codigo, _, error) = correr(
            &dsn,
            &["ticket", &id, "--transition", estado, "--actor", actor],
        );
        assert_eq!(codigo, 0, "{estado}: {error}");
    }

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--block",
            "--actor",
            "cag",
            "--note",
            "falta la clave de la API",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(
        salida.trim(),
        "IN_PROGRESS",
        "el bloqueo parcial no mueve el ticket"
    );
}

#[test]
fn un_estado_que_no_existe_da_error() {
    let dsn = base("estado");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "HECHO", "--actor", "oas"],
    );
    assert_eq!(codigo, 1);
    assert!(error.contains("error: "), "{error}");
    assert!(error.contains("estado desconocido"), "{error}");
}
