//! La base: SQLite local o Turso, con el mismo esquema.
//!
//! El store es la puerta de escritura del dominio: lo usan los tickets, el
//! roster y la traza de peticiones. Es una abstracción mínima: un archivo
//! SQLite local por defecto, Turso por su API HTTP cuando el DSN lo dice.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use super::schema;

// ---------------------------------------------------------------------------
// La base: SQLite local o Turso, con el mismo esquema.
// ---------------------------------------------------------------------------

/// La base de los documentos.
pub enum Store {
    /// Un archivo SQLite local.
    Sqlite(rusqlite::Connection),
    /// Turso, por su API HTTP.
    Turso {
        /// La base, sin el esquema `libsql://`.
        base: String,
        /// El token de autenticación.
        token: String,
    },
}

impl Store {
    /// Abre la base que dice el DSN.
    ///
    /// `libsql://` (o `https://`) es Turso; cualquier otra cosa es un archivo
    /// SQLite. El token de Turso sale de `PRIM_DOCS_TOKEN` o de
    /// `TURSO_AUTH_TOKEN`.
    pub fn open(dsn: &str) -> Result<Store, String> {
        if dsn.starts_with("libsql://") || dsn.starts_with("https://") {
            let base = dsn
                .trim_start_matches("libsql://")
                .trim_start_matches("https://")
                .trim_end_matches('/')
                .to_string();
            let token = std::env::var("PRIM_DOCS_TOKEN")
                .or_else(|_| std::env::var("TURSO_AUTH_TOKEN"))
                .map_err(|_| "falta el token de Turso (PRIM_DOCS_TOKEN)".to_string())?;
            return Ok(Store::Turso { base, token });
        }
        let path = dsn.trim_start_matches("file:");
        let connection = rusqlite::Connection::open(path)
            .map_err(|e| format!("no se pudo abrir {path}: {e}"))?;
        Ok(Store::Sqlite(connection))
    }

    /// Crea la tabla si no esta y agrega las columnas nuevas.
    pub fn migrate(&self) -> Result<(), String> {
        schema::apply_schema(self)
    }

    /// Corre una consulta y devuelve las filas.
    pub fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>, String> {
        match self {
            Store::Sqlite(connection) => {
                let mut statement = connection
                    .prepare(sql)
                    .map_err(|e| format!("consulta inválida: {e}"))?;
                let mut rows = statement
                    .query(rusqlite::params_from_iter(params.iter().map(to_sqlite)))
                    .map_err(|e| format!("no se pudo consultar: {e}"))?;
                let mut out = Vec::new();
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    let count = row.as_ref().column_count();
                    let mut values = Vec::with_capacity(count);
                    for index in 0..count {
                        values.push(from_sqlite(row.get_ref(index).map_err(|e| e.to_string())?));
                    }
                    out.push(values);
                }
                Ok(out)
            }
            Store::Turso { base, token } => turso_query(base, token, sql, params),
        }
    }

    /// Corre una sentencia que no devuelve filas.
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<(), String> {
        match self {
            Store::Sqlite(connection) => connection
                .execute(
                    sql,
                    rusqlite::params_from_iter(params.iter().map(to_sqlite)),
                )
                .map(|_| ())
                .map_err(|e| format!("no se pudo escribir: {e}")),
            Store::Turso { base, token } => turso_query(base, token, sql, params).map(|_| ()),
        }
    }
}

/// Abre la base del DSN y deja el esquema listo.
pub fn open() -> Result<Store, String> {
    let store = Store::open(&dsn())?;
    schema::apply_schema(&store)?;
    Ok(store)
}

/// Una consulta contra Turso, por su API de pipeline.
pub fn turso_query(
    base: &str,
    token: &str,
    sql: &str,
    params: &[Value],
) -> Result<Vec<Vec<Value>>, String> {
    let request = serde_json::json!({
        "baton": Value::Null,
        "requests": [
            {"type": "execute", "stmt": {"sql": sql, "args": params}},
            {"type": "close"}
        ]
    });
    let response = ureq::post(&format!("https://{base}/v2/pipeline"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(request)
        .map_err(|e| format!("no se pudo hablar con Turso: {e}"))?;
    let body: Value = response
        .into_body()
        .read_json()
        .map_err(|e| format!("respuesta inválida de Turso: {e}"))?;
    // Turso puede mandar el error de la sentencia arriba de todo.
    if let Some(error) = body.get("error") {
        let mensaje = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error desconocido");
        return Err(format!("no se pudo escribir: {mensaje}"));
    }
    let mut rows = Vec::new();
    for result in body
        .get("results")
        .and_then(Value::as_array)
        .ok_or("Turso no devolvió resultados")?
    {
        // Una sentencia que falla tiene que salir como error: si no, una
        // escritura rechazada por el motor parece una escritura hecha.
        if let Some(error) = result.get("error") {
            let mensaje = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("error desconocido");
            return Err(format!("no se pudo escribir: {mensaje}"));
        }
        let Some(payload) = result.get("response").and_then(|r| r.get("result")) else {
            continue;
        };
        let Some(items) = payload.get("rows").and_then(Value::as_array) else {
            continue;
        };
        for row in items {
            let values = row.as_array().cloned().unwrap_or_default();
            rows.push(values);
        }
    }
    Ok(rows)
}

/// Un valor JSON para SQLite.
pub fn to_sqlite(value: &Value) -> rusqlite::types::Value {
    match value {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(i64::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => rusqlite::types::Value::Integer(i),
            None => rusqlite::types::Value::Real(n.as_f64().unwrap_or_default()),
        },
        Value::String(s) => rusqlite::types::Value::Text(s.clone()),
        other => rusqlite::types::Value::Text(other.to_string()),
    }
}

/// Un valor de SQLite para JSON.
pub fn from_sqlite(value: rusqlite::types::ValueRef<'_>) -> Value {
    match value {
        rusqlite::types::ValueRef::Null => Value::Null,
        rusqlite::types::ValueRef::Integer(i) => Value::from(i),
        rusqlite::types::ValueRef::Real(f) => Value::from(f),
        rusqlite::types::ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t)),
        rusqlite::types::ValueRef::Blob(b) => Value::from(b.to_vec()),
    }
}

// ---------------------------------------------------------------------------
// Los helpers: el DSN, las opciones y el tiempo.
// ---------------------------------------------------------------------------

/// El destino de la base: el DSN del entorno o el archivo local.
pub fn dsn() -> String {
    std::env::var("PRIM_DOCS_DSN").unwrap_or_else(|_| {
        let home = dirs_home().unwrap_or_else(|| PathBuf::from("."));
        home.join(".local/share/prim/harness/docs.db")
            .to_string_lossy()
            .to_string()
    })
}

/// Imprime una línea sin panicar si el pipe se cierra (`| head`).
pub fn print_line(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

/// El HOME del usuario.
pub fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// El valor de una opción (`--clave valor`).
pub fn option(args: &[String], key: &str) -> Option<String> {
    let index = args.iter().position(|a| a == key)?;
    args.get(index + 1).cloned()
}

/// El hash del contenido: el dedupe de las versiones.
pub fn hash(content: &str) -> String {
    hex(&Sha256::digest(content.as_bytes()))
}

/// El hash de un archivo: la clave del blob (content-addressed).
pub fn file_hash(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("no se pudo leer {path:?}: {e}"))?;
    Ok(hex(&Sha256::digest(&bytes)))
}

/// El hash en hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// La fecha y hora de ahora, en ISO.
pub fn current_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    format!("{seconds}")
}

/// La hora de ahora, en ISO-8601 UTC con milisegundos.
///
/// Formato de longitud fija: el orden lexicografico es el orden del tiempo, y
/// dos trabajos del mismo milisegundo no se confunden.
pub fn timestamp() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    iso8601(millis)
}

/// Un instante en milisegundos, en ISO-8601 UTC (`2026-12-04T10:28:25.123Z`).
pub fn iso8601(millis: u64) -> String {
    let seconds = millis / 1000;
    let rest = (millis % 1000) as u32;
    let days = (seconds / 86_400) as i64;
    let within_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{rest:03}Z",
        within_day / 3600,
        (within_day % 3600) / 60,
        within_day % 60
    )
}

/// La fecha civil de un dia desde 1970-01-01.
///
/// El algoritmo de Howard Hinnant: primero los dias de la era, luego el dia
/// del ano, y el mes sale del dia del ano.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_part + 2) / 5 + 1) as u32;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Un sufijo que no se repite: los nanos del reloj.
pub fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_file_opens_as_sqlite() {
        let dir = std::env::temp_dir().join(format!("docs_db_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        store.migrate().expect("esquema");
        let rows = store
            .query("SELECT COUNT(*) FROM documents", &[])
            .expect("consulta");
        assert_eq!(rows.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_base_without_the_model_column_is_migrated() {
        let dir = std::env::temp_dir().join(format!("docs_db_m_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("docs.db");
        {
            let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
            store.migrate().expect("esquema");
            // Se simula una base vieja: sin la columna del modelo.
            store.execute("DROP TABLE documents", &[]).expect("drop");
            store
                .execute(
                    "CREATE TABLE documents (id TEXT NOT NULL, version INTEGER NOT NULL, embedding TEXT NOT NULL)",
                    &[],
                )
                .expect("tabla vieja");
        }
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        store.migrate().expect("migracion");
        let rows = store
            .query("SELECT embedding_model FROM documents LIMIT 1", &[])
            .expect("consulta");
        assert!(rows.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn values_survive_the_round_trip() {
        let dir = std::env::temp_dir().join(format!("docs_db_v_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        store.migrate().expect("esquema");
        store
            .execute(
                "INSERT INTO documents (id, version, vigente, scope, project, title, sender, received_at, source, source_ref, url_original, mime, pages, language, content, summary, content_hash, embedding, embedding_model, superseded_by, ingested_at, ingested_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                &[
                    Value::from("a"),
                    Value::from(1),
                    Value::from(1),
                    Value::from("company"),
                    Value::from("company"),
                    Value::from("Título"),
                    Value::from("ana"),
                    Value::from("2026-11-29"),
                    Value::from("discord"),
                    Value::from("m1"),
                    Value::from("blob:sha"),
                    Value::from("application/pdf"),
                    Value::from(3),
                    Value::from("es"),
                    Value::from("contenido"),
                    Value::from("resumen"),
                    Value::from("hash"),
                    Value::from("[]"),
                    Value::from(""),
                    Value::from(""),
                    Value::from("2026-11-29"),
                    Value::from("agent"),
                ],
            )
            .expect("inserción");
        let rows = store
            .query(
                "SELECT title, pages FROM documents WHERE id = ?",
                &[Value::from("a")],
            )
            .expect("consulta");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], Value::from("Título"));
        assert_eq!(rows[0][1], Value::from(3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_hash_is_stable() {
        assert_eq!(hash("hola"), hash("hola"));
        assert_ne!(hash("hola"), hash("chau"));
        assert_eq!(hash("hola").len(), 64);
    }

    #[test]
    fn la_hora_va_en_iso_y_ordena_por_tiempo() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso8601(1_000), "1970-01-01T00:00:01.000Z");
        // Un salto de dia, de mes y de año.
        assert_eq!(iso8601(86_400_000), "1970-01-02T00:00:00.000Z");
        assert_eq!(iso8601(1_767_225_600_000), "2026-01-01T00:00:00.000Z");
        // El formato tiene longitud fija: el orden del texto es el del tiempo.
        assert_eq!(iso8601(1).len(), iso8601(1_767_225_600_000).len());
        assert!(iso8601(1) < iso8601(2));
    }
}
