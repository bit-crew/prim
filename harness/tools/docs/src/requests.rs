//! La traza de peticiones: cada pedido que llega queda como una fila.
//!
//! No es un log de texto: es una tabla consultable. Cada fila dice el tipo
//! de la ruta, un resumen corto y quién pidió. Con eso se ven las peticiones
//! más frecuentes: el primer paso para saber si hay una optimización que
//! evite el sobreuso de tokens.

use serde_json::Value;

use super::{option, print_line, timestamp, Store};

/// El esquema de la traza de peticiones.
///
/// El `id` es un correlativo, como en la traza de los tickets: se calcula
/// con `MAX(id) + 1`, no con el rowid.
pub const SCHEMA_REQUESTS: &[&str] = &[r#"
-- La traza de peticiones: cada pedido que llega, como fila consultable.
CREATE TABLE IF NOT EXISTS requests (
  id    INTEGER NOT NULL,
  at    TEXT    NOT NULL,
  kind  TEXT    NOT NULL,
  slug  TEXT    NOT NULL DEFAULT '',
  actor TEXT    NOT NULL DEFAULT '',
  PRIMARY KEY (id)
);
"#];

/// Los tipos de la ruta: los mismos que clasifica el router.
pub const TIPOS: &[&str] = &[
    "consulta",
    "investigacion",
    "cambio-pequeno",
    "cambio-grande",
    "explicacion",
];

/// Quién puede pedir.
pub const ACTORES: &[&str] = &["persona", "oas", "cag"];

/// El largo máximo del resumen corto.
const SLUG_MAX: usize = 120;

/// Valida el tipo de la ruta.
///
/// Un tipo que no es de la ruta no es una petición: es un error.
pub fn validar_tipo(kind: &str) -> Result<(), String> {
    if TIPOS.contains(&kind) {
        Ok(())
    } else {
        Err(format!(
            "tipo desconocido: {kind} (valores: {})",
            TIPOS.join(", ")
        ))
    }
}

/// Valida quién pidió.
///
/// Vacío vale: la petición no dice quién la hizo.
pub fn validar_actor(actor: &str) -> Result<(), String> {
    if actor.is_empty() || ACTORES.contains(&actor) {
        Ok(())
    } else {
        Err(format!(
            "actor desconocido: {actor} (valores: {})",
            ACTORES.join(", ")
        ))
    }
}

/// Registra una petición y devuelve su id.
///
/// El tipo tiene que ser uno de la ruta: si no, no es una petición.
pub fn add(store: &Store, kind: &str, slug: &str, actor: &str) -> Result<i64, String> {
    validar_tipo(kind)?;
    validar_actor(actor)?;
    let id = siguiente_id(store)?;
    store.execute(
        "INSERT INTO requests (id, at, kind, slug, actor) VALUES (?, ?, ?, ?, ?)",
        &[
            Value::from(id),
            Value::from(timestamp()),
            Value::from(kind),
            Value::from(recortar(slug, SLUG_MAX)),
            Value::from(actor),
        ],
    )?;
    Ok(id)
}

/// Las peticiones más frecuentes por tipo, de más a menos.
///
/// A igual conteo, ordena por tipo: la salida es estable.
pub fn top(store: &Store, kind: Option<&str>, limit: usize) -> Result<Vec<(String, i64)>, String> {
    let mut params: Vec<Value> = Vec::new();
    let where_clause = match kind {
        Some(kind) => {
            params.push(Value::from(kind));
            " WHERE kind = ?".to_string()
        }
        None => String::new(),
    };
    let sql = format!(
        "SELECT kind, COUNT(*) FROM requests{where_clause} GROUP BY kind ORDER BY COUNT(*) DESC, kind ASC LIMIT {limit}"
    );
    Ok(store
        .query(&sql, &params)?
        .iter()
        .map(|row| {
            (
                row[0].as_str().unwrap_or_default().to_string(),
                row[1].as_i64().unwrap_or_default(),
            )
        })
        .collect())
}

/// El siguiente id: el correlativo, como en la traza de los tickets.
fn siguiente_id(store: &Store) -> Result<i64, String> {
    let rows = store.query("SELECT COALESCE(MAX(id), 0) + 1 FROM requests", &[])?;
    Ok(rows.first().and_then(|row| row[0].as_i64()).unwrap_or(1))
}

/// Recorta el resumen corto al largo máximo.
fn recortar(texto: &str, max: usize) -> String {
    texto.chars().take(max).collect()
}

/// `docs requests`: registra una petición o lista las más frecuentes.
pub fn command_requests(args: &[String]) -> u8 {
    if args.iter().any(|a| a == "--add") {
        return agregar(args);
    }
    if args.iter().any(|a| a == "--top") {
        return contar(args);
    }
    eprintln!("error: falta --add o --top (qué hacer con la traza)");
    2
}

/// Registra una petición: queda la fila y se imprime el id.
fn agregar(args: &[String]) -> u8 {
    let Some(kind) = option(args, "--kind") else {
        eprintln!("error: falta --kind (el tipo de la ruta)");
        return 2;
    };
    if let Err(motivo) = validar_tipo(&kind) {
        eprintln!("error: {motivo}");
        return 2;
    }
    let slug = option(args, "--slug").unwrap_or_default();
    let actor = option(args, "--actor").unwrap_or_default();
    if let Err(motivo) = validar_actor(&actor) {
        eprintln!("error: {motivo}");
        return 2;
    }
    let store = match super::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match add(&store, &kind, &slug, &actor) {
        Ok(id) => {
            print_line(&id.to_string());
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Lista las peticiones más frecuentes, con su conteo.
fn contar(args: &[String]) -> u8 {
    let limit = match limite(args) {
        Ok(limit) => limit,
        Err(mensaje) => {
            eprintln!("error: {mensaje}");
            return 2;
        }
    };
    let kind = option(args, "--kind");
    if let Some(kind) = &kind {
        if let Err(motivo) = validar_tipo(kind) {
            eprintln!("error: {motivo}");
            return 2;
        }
    }
    let store = match super::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match top(&store, kind.as_deref(), limit) {
        Ok(conteos) => {
            for (kind, conteo) in conteos {
                print_line(&format!("{kind}\t{conteo}"));
            }
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El número de `--top`: por defecto, diez.
fn limite(args: &[String]) -> Result<usize, String> {
    match option(args, "--top") {
        None => Ok(10),
        Some(valor) if valor.starts_with("--") => Ok(10),
        Some(valor) => valor
            .parse::<usize>()
            .map_err(|_| format!("--top no es un número: {valor}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una base de prueba, en un archivo temporal.
    ///
    /// Devuelve la base y la ruta: al terminar, la prueba borra el archivo.
    fn base(nombre: &str) -> (Store, std::path::PathBuf) {
        let path =
            std::env::temp_dir().join(format!("docs-requests-{nombre}-{}.db", crate::unique()));
        let store = Store::open(&path.to_string_lossy()).expect("no se pudo abrir la base");
        store.migrate().expect("no se pudo crear el esquema");
        (store, path)
    }

    /// Borra la base de prueba.
    fn limpiar(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn una_peticion_queda_registrada_y_el_top_cuenta_las_mas_frecuentes() {
        let (store, path) = base("top");
        let uno = add(&store, "consulta", "cuánto factura el mes", "persona").expect("alta");
        let dos = add(&store, "consulta", "qué hora es", "cag").expect("alta");
        let tres = add(&store, "investigacion", "comparar bases", "oas").expect("alta");
        assert_eq!(uno, 1);
        assert_eq!(dos, 2);
        assert_eq!(tres, 3);
        let conteos = top(&store, None, 10).expect("top");
        assert_eq!(conteos.len(), 2);
        assert_eq!(conteos[0], ("consulta".to_string(), 2));
        assert_eq!(conteos[1], ("investigacion".to_string(), 1));
        limpiar(&path);
    }

    #[test]
    fn un_tipo_desconocido_no_se_registra() {
        let (store, path) = base("tipo");
        let error = add(&store, "codigo", "algo", "persona").expect_err("no es un tipo");
        assert!(error.contains("tipo desconocido"), "{error}");
        let conteos = top(&store, None, 10).expect("top");
        assert!(conteos.is_empty());
        limpiar(&path);
    }

    #[test]
    fn un_actor_desconocido_es_error() {
        assert!(validar_actor("").is_ok());
        assert!(validar_actor("persona").is_ok());
        let error = validar_actor("agente").expect_err("no es un actor");
        assert!(error.contains("actor desconocido"), "{error}");
    }

    #[test]
    fn un_actor_desconocido_no_se_registra() {
        let (store, path) = base("actor");
        let error = add(&store, "consulta", "algo", "agente").expect_err("no es un actor");
        assert!(error.contains("actor desconocido"), "{error}");
        let conteos = top(&store, None, 10).expect("top");
        assert!(conteos.is_empty());
        limpiar(&path);
    }

    #[test]
    fn el_filtro_por_tipo_cuenta_solo_lo_de_ese_tipo() {
        let (store, path) = base("filtro");
        add(&store, "consulta", "a", "persona").expect("alta");
        add(&store, "consulta", "b", "persona").expect("alta");
        add(&store, "explicacion", "c", "oas").expect("alta");
        let conteos = top(&store, Some("consulta"), 10).expect("top");
        assert_eq!(conteos.len(), 1);
        assert_eq!(conteos[0], ("consulta".to_string(), 2));
        limpiar(&path);
    }

    #[test]
    fn el_resumen_corto_se_recorta() {
        let (store, path) = base("slug");
        let largo = "x".repeat(200);
        let id = add(&store, "consulta", &largo, "").expect("alta");
        let rows = store
            .query("SELECT slug FROM requests WHERE id = ?", &[Value::from(id)])
            .expect("no se pudo leer");
        assert_eq!(
            rows[0][0].as_str().unwrap_or_default().chars().count(),
            SLUG_MAX
        );
        limpiar(&path);
    }

    #[test]
    fn el_tope_por_defecto_es_diez() {
        assert_eq!(limite(&[]).expect("tope"), 10);
        assert_eq!(limite(&["--top".to_string()]).expect("tope"), 10);
        assert_eq!(
            limite(&["--top".to_string(), "3".to_string()]).expect("tope"),
            3
        );
        assert!(limite(&["--top".to_string(), "tres".to_string()]).is_err());
    }
}

#[cfg(test)]
mod tests_cli {
    use std::process::Command;

    /// Las marcas que separan la salida de la CLI del ruido del runner.
    const OUT_START: &str = "<<<docs-requests-out";
    const OUT_END: &str = "docs-requests-out>>>";
    const ERR_START: &str = "<<<docs-requests-err";
    const ERR_END: &str = "docs-requests-err>>>";

    /// La entrada de la CLI dentro del binario de prueba.
    ///
    /// Con la variable puesta, corre los comandos y sale con su código, sin
    /// el runner de por medio: la prueba pega contra el código de hoy.
    #[test]
    fn cli_entry() {
        let Ok(raw) = std::env::var("PRIM_DOCS_CLI") else {
            return;
        };
        let args: Vec<String> = if raw.is_empty() {
            Vec::new()
        } else {
            raw.split('\n').map(str::to_string).collect()
        };
        println!("{OUT_START}");
        eprintln!("{ERR_START}");
        let code = crate::run(&args);
        eprintln!("{ERR_END}");
        println!("{OUT_END}");
        std::process::exit(i32::from(code));
    }

    /// Corre `docs` con la base en un archivo temporal.
    fn docs(db: &str, args: &[&str]) -> (String, String, i32) {
        let output = Command::new(std::env::current_exe().expect("el test corre"))
            .args(["requests::tests_cli::cli_entry", "--exact", "--nocapture"])
            .env("PRIM_DOCS_CLI", args.join("\n"))
            .env("PRIM_DOCS_DSN", db)
            .output()
            .expect("el binario corre");
        (
            between(&String::from_utf8_lossy(&output.stdout), OUT_START, OUT_END),
            between(&String::from_utf8_lossy(&output.stderr), ERR_START, ERR_END),
            output.status.code().unwrap_or(-1),
        )
    }

    /// Lo que hay entre dos marcas.
    fn between(text: &str, start: &str, end: &str) -> String {
        let Some(rest) = text.split_once(start).map(|(_, rest)| rest) else {
            return String::new();
        };
        rest.split_once(end)
            .map(|(inside, _)| inside.to_string())
            .unwrap_or_default()
    }

    /// Una base nueva para cada prueba.
    fn db(nombre: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("docs_cli_req_{nombre}_{}", crate::unique()));
        std::fs::create_dir_all(&dir).expect("directorio");
        dir.join("docs.db")
    }

    #[test]
    fn el_binario_registra_la_peticion_y_el_top_la_cuenta() {
        let path = db("alta");
        let db = path.to_str().unwrap_or("docs.db");

        let (salida, error, codigo) = docs(
            db,
            &[
                "requests",
                "--add",
                "--kind",
                "consulta",
                "--slug",
                "cuánto factura el mes",
                "--actor",
                "persona",
            ],
        );
        assert_eq!(codigo, 0, "{error}");
        assert_eq!(salida.trim(), "1");

        let (_, error, codigo) = docs(db, &["requests", "--add", "--kind", "consulta"]);
        assert_eq!(codigo, 0, "{error}");

        let (salida, error, codigo) = docs(db, &["requests", "--top", "5"]);
        assert_eq!(codigo, 0, "{error}");
        assert_eq!(salida.trim(), "consulta\t2");
        let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
    }

    #[test]
    fn un_tipo_invalido_da_error_y_no_registra_nada() {
        let path = db("invalido");
        let db = path.to_str().unwrap_or("docs.db");

        let (salida, error, codigo) = docs(db, &["requests", "--add", "--kind", "codigo"]);
        assert_eq!(codigo, 2);
        assert!(error.contains("error: tipo desconocido"), "{error}");
        assert!(salida.trim().is_empty());

        let (salida, error, codigo) = docs(db, &["requests", "--top"]);
        assert_eq!(codigo, 0, "{error}");
        assert!(salida.trim().is_empty(), "{salida}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
    }

    #[test]
    fn el_filtro_por_tipo_cuenta_solo_lo_de_ese_tipo() {
        let path = db("filtro");
        let db = path.to_str().unwrap_or("docs.db");
        docs(db, &["requests", "--add", "--kind", "consulta"]);
        docs(db, &["requests", "--add", "--kind", "consulta"]);
        docs(db, &["requests", "--add", "--kind", "explicacion"]);

        let (salida, error, codigo) = docs(db, &["requests", "--top", "10", "--kind", "consulta"]);
        assert_eq!(codigo, 0, "{error}");
        assert_eq!(salida.trim(), "consulta\t2");
        let _ = std::fs::remove_dir_all(path.parent().unwrap_or(path.as_path()));
    }
}
