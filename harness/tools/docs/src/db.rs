//! La base de los documentos: SQLite local o Turso, con el mismo esquema.
//!
//! El destino se elige con el DSN: una ruta de archivo (o `file:`) es SQLite
//! local; `libsql://` es Turso. El esquema y las consultas son los mismos, así
//! que cambiar de destino es cambiar la dirección.

use serde_json::Value;

/// El esquema de la tabla de documentos.
///
/// `id` es la identidad del documento entre versiones; la clave primaria es
/// `(id, version)`. `vigente` marca la versión que aplica.
pub const SCHEMA: &[&str] = &[
    r#"
CREATE TABLE IF NOT EXISTS documents (
  id            TEXT    NOT NULL,
  version       INTEGER NOT NULL,
  vigente       INTEGER NOT NULL,
  scope         TEXT    NOT NULL,
  project       TEXT    NOT NULL,
  title         TEXT    NOT NULL,
  sender        TEXT    NOT NULL,
  received_at   TEXT    NOT NULL,
  source        TEXT    NOT NULL,
  source_ref    TEXT    NOT NULL,
  url_original  TEXT    NOT NULL,
  mime          TEXT    NOT NULL,
  pages         INTEGER NOT NULL,
  language      TEXT    NOT NULL,
  content       TEXT    NOT NULL,
  summary       TEXT    NOT NULL,
  content_hash  TEXT    NOT NULL,
  embedding     TEXT    NOT NULL,
  embedding_model TEXT  NOT NULL,
  superseded_by TEXT    NOT NULL,
  ingested_at   TEXT    NOT NULL,
  ingested_by   TEXT    NOT NULL,
  PRIMARY KEY (id, version)
);
"#,
    r#"
-- Pedidos de trabajo: una delegacion (del CAG o de una persona) que el OAS
-- toma, resuelve y cierra con su resumen.
CREATE TABLE IF NOT EXISTS jobs (
  id            TEXT    NOT NULL,
  kind          TEXT    NOT NULL,
  question      TEXT    NOT NULL,
  status        TEXT    NOT NULL,
  requested_by  TEXT    NOT NULL,
  channel       TEXT    NOT NULL,
  summary       TEXT    NOT NULL DEFAULT '',
  document_ids  TEXT    NOT NULL DEFAULT '',
  created_at    TEXT    NOT NULL,
  finished_at   TEXT    NOT NULL DEFAULT '',
  PRIMARY KEY (id)
);
"#,
];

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
        for statement in SCHEMA {
            self.execute(statement, &[])
                .map_err(|e| format!("no se pudo crear el esquema: {e}"))?;
        }
        // Una base vieja puede no tener la columna del modelo: se agrega.
        if self
            .query("SELECT embedding_model FROM documents LIMIT 1", &[])
            .is_err()
        {
            self.execute(
                "ALTER TABLE documents ADD COLUMN embedding_model TEXT NOT NULL DEFAULT ''",
                &[],
            )
            .map_err(|e| format!("no se pudo agregar la columna embedding_model: {e}"))?;
        }
        Ok(())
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

/// Una consulta contra Turso, por su API de pipeline.
fn turso_query(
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
    let mut rows = Vec::new();
    for result in body
        .get("results")
        .and_then(Value::as_array)
        .ok_or("Turso no devolvió resultados")?
    {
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
fn to_sqlite(value: &Value) -> rusqlite::types::Value {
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
fn from_sqlite(value: rusqlite::types::ValueRef<'_>) -> Value {
    match value {
        rusqlite::types::ValueRef::Null => Value::Null,
        rusqlite::types::ValueRef::Integer(i) => Value::from(i),
        rusqlite::types::ValueRef::Real(f) => Value::from(f),
        rusqlite::types::ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t)),
        rusqlite::types::ValueRef::Blob(b) => Value::from(b.to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schema_has_the_versioning_columns() {
        for column in [
            "id",
            "version",
            "vigente",
            "superseded_by",
            "content_hash",
            "content",
            "summary",
            "embedding",
        ] {
            assert!(
                SCHEMA.iter().any(|statement| statement.contains(column)),
                "falta la columna {column}"
            );
        }
    }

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
}
