//! El ciclo de vida de los trabajos, por la interfaz pública: el binario.
//!
//! Un trabajo lo pide alguien (`docs investigar`), lo toma el OAS
//! (`docs job <id> --take`), lo cierra con su resumen (`docs job <id> --close`)
//! o lo deja en fallo con el motivo (`docs job <id> --fail`). Quien lo pidió
//! lo encuentra con `docs job <id>` y con `docs jobs` ve los pendientes.

use std::process::Command;

/// El resultado de una llamada al binario.
struct Run {
    stdout: String,
    stderr: String,
    code: i32,
}

/// Corre `docs` con la base en un archivo temporal.
fn docs(db: &str, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_docs"))
        .args(args)
        .env("PRIM_DOCS_DSN", db)
        .output()
        .expect("el binario corre");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        code: output.status.code().unwrap_or(-1),
    }
}

/// Una base nueva para cada prueba.
fn db(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("docs_cli_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("directorio");
    dir.join("docs.db")
}

#[test]
fn un_pedido_devuelve_el_id_y_queda_pendiente() {
    let path = db("pedido");
    let db = path.to_str().unwrap_or("docs.db");
    let run = docs(
        db,
        &["investigar", "¿qué es X?", "--por", "cag", "--canal", "mcp"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    let id = run.stdout.trim().to_string();
    assert!(id.starts_with("job-"), "{id}");

    let run = docs(db, &["job", &id]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("estado: pendiente"), "{}", run.stdout);
    assert!(
        run.stdout.contains("pedido por: cag (mcp)"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("pregunta: ¿qué es X?"),
        "{}",
        run.stdout
    );
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}

#[test]
fn el_oas_toma_el_trabajo_y_lo_cierra_con_su_resumen() {
    let path = db("cierra");
    let db = path.to_str().unwrap_or("docs.db");
    let id = docs(db, &["investigar", "¿qué es X?"])
        .stdout
        .trim()
        .to_string();

    let run = docs(db, &["job", &id, "--take"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("tomado"), "{}", run.stdout);

    let run = docs(db, &["job", &id]);
    assert!(run.stdout.contains("estado: corriendo"), "{}", run.stdout);

    let run = docs(
        db,
        &[
            "job",
            &id,
            "--close",
            "--summary",
            "se usa DuckDB",
            "--documents",
            "doc-1,doc-2",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("cerrado"), "{}", run.stdout);

    let run = docs(db, &["job", &id]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("estado: hecho"), "{}", run.stdout);
    assert!(
        run.stdout.contains("resumen: se usa DuckDB"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("documentos: doc-1,doc-2"),
        "{}",
        run.stdout
    );
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}

#[test]
fn un_trabajo_que_no_se_puede_hacer_queda_en_fallo_con_el_motivo() {
    let path = db("fallo");
    let db = path.to_str().unwrap_or("docs.db");
    let id = docs(db, &["investigar", "¿qué es X?"])
        .stdout
        .trim()
        .to_string();

    let run = docs(db, &["job", &id, "--fail", "--reason", "no hay red"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("fallo"), "{}", run.stdout);

    let run = docs(db, &["job", &id]);
    assert!(run.stdout.contains("estado: fallo"), "{}", run.stdout);
    assert!(run.stdout.contains("resumen: no hay red"), "{}", run.stdout);
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}

#[test]
fn los_pendientes_se_listan_y_se_filtran() {
    let path = db("lista");
    let db = path.to_str().unwrap_or("docs.db");
    let uno = docs(db, &["investigar", "primera"])
        .stdout
        .trim()
        .to_string();
    let dos = docs(db, &["investigar", "segunda"])
        .stdout
        .trim()
        .to_string();
    docs(db, &["job", &dos, "--close", "--summary", "resuelto"]);

    let run = docs(db, &["jobs"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains(&uno), "{}", run.stdout);
    assert!(run.stdout.contains(&dos), "{}", run.stdout);

    let run = docs(db, &["jobs", "--status", "pendiente"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains(&uno), "{}", run.stdout);
    assert!(!run.stdout.contains(&dos), "{}", run.stdout);

    let run = docs(db, &["jobs", "--status", "hecho"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains(&dos), "{}", run.stdout);
    assert!(!run.stdout.contains(&uno), "{}", run.stdout);
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}

#[test]
fn un_trabajo_inexistente_da_error_y_no_crea_nada() {
    let path = db("fantasma");
    let db = path.to_str().unwrap_or("docs.db");

    let run = docs(db, &["job", "job-nada"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("no está el trabajo job-nada"),
        "{}",
        run.stderr
    );

    let run = docs(db, &["job", "job-nada", "--take"]);
    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("no está el trabajo"), "{}", run.stderr);

    // Nada se inventó: la lista sigue vacía.
    let run = docs(db, &["jobs"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.trim().is_empty(), "{}", run.stdout);
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}

#[test]
fn cerrar_un_trabajo_ya_cerrado_falla_y_deja_el_resumen_anterior() {
    let path = db("recierra");
    let db = path.to_str().unwrap_or("docs.db");
    let id = docs(db, &["investigar", "¿qué es X?"])
        .stdout
        .trim()
        .to_string();
    docs(db, &["job", &id, "--close", "--summary", "el resumen"]);

    let run = docs(db, &["job", &id, "--close", "--summary", "otro"]);
    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("ya está cerrado"), "{}", run.stderr);

    let run = docs(db, &["job", &id]);
    assert!(run.stdout.contains("resumen: el resumen"), "{}", run.stdout);
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}

#[test]
fn un_trabajo_ya_tomado_no_se_toma_dos_veces() {
    let path = db("retoma");
    let db = path.to_str().unwrap_or("docs.db");
    let id = docs(db, &["investigar", "¿qué es X?"])
        .stdout
        .trim()
        .to_string();
    docs(db, &["job", &id, "--take"]);

    let run = docs(db, &["job", &id, "--take"]);
    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("no está pendiente"), "{}", run.stderr);
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
}
