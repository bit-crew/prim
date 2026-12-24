//! Los esquemas: el de los documentos, el del modelo del core y la traza.
//!
//! El Core los aplica al abrir la base: el mismo esquema, el mismo DSN,
//! este código en un solo lugar.

use super::store::Store;

// ---------------------------------------------------------------------------
// El esquema: el de los documentos y el del modelo del core.
// ---------------------------------------------------------------------------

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

/// El esquema del modelo del core que usa el dominio.
///
/// Es el DDL canónico (`core/src/schema/ddl.sql`): las dimensiones, el
/// catálogo, las cuentas y los hechos. El Core no lo inventa: lo escribe.
pub const SCHEMA_CORE: &[&str] = &[
    r#"
-- Dimensiones: quién o qué es el hecho.
CREATE TABLE IF NOT EXISTS entities (
    entity_id    TEXT PRIMARY KEY,
    kind         TEXT NOT NULL,
    name         TEXT NOT NULL,
    feature_json TEXT,
    created_ts   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
"#,
    r#"
-- Vocabulario controlado: no hay strings libres en events.kind.
CREATE TABLE IF NOT EXISTS catalog (
    code         TEXT PRIMARY KEY,
    class        TEXT NOT NULL,
    is_financial INTEGER NOT NULL DEFAULT 0,
    label        TEXT NOT NULL
);
"#,
    r#"
-- El plan de cuentas: lo usan los hechos financieros.
CREATE TABLE IF NOT EXISTS accounts (
    code  TEXT PRIMARY KEY,
    name  TEXT NOT NULL,
    type  TEXT NOT NULL CHECK (type IN ('asset','liability','equity','income','expense'))
);
"#,
    r#"
-- Los hechos: una fila por transición. Append-only.
CREATE TABLE IF NOT EXISTS events (
    event_id    TEXT PRIMARY KEY,
    tx_id       TEXT NOT NULL,
    ts          TEXT NOT NULL,
    entity      TEXT NOT NULL REFERENCES entities(entity_id),
    kind        TEXT NOT NULL REFERENCES catalog(code),
    account     TEXT REFERENCES accounts(code),
    amount      INTEGER NOT NULL,
    unit        TEXT NOT NULL,
    feature_json TEXT,
    ref_doc     TEXT,
    project_id  TEXT NOT NULL,
    source      TEXT NOT NULL,
    void_of     TEXT
);
"#,
    "CREATE INDEX IF NOT EXISTS idx_events_kind_ts ON events(kind, ts);",
    "CREATE INDEX IF NOT EXISTS idx_events_tx ON events(tx_id);",
    "CREATE INDEX IF NOT EXISTS idx_events_project_ts ON events(project_id, ts);",
    "CREATE INDEX IF NOT EXISTS idx_events_entity_ts ON events(entity, ts);",
    "CREATE INDEX IF NOT EXISTS idx_events_account ON events(account);",
    r#"
-- La memoria compartida: el resumen y el contexto comun.
--
-- El ambito lo decide la sesion, no el cliente: `project:<id>` es lo
-- compartido del proyecto y `agent:<id>` lo privado de un agente.
CREATE TABLE IF NOT EXISTS memories (
    id         TEXT PRIMARY KEY,
    scope      TEXT NOT NULL,
    kind       TEXT NOT NULL,
    title      TEXT NOT NULL,
    content    TEXT NOT NULL,
    tags       TEXT NOT NULL DEFAULT '',
    source     TEXT NOT NULL DEFAULT '',
    author     TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#,
    "CREATE INDEX IF NOT EXISTS idx_memories_scope ON memories(scope);",
    r#"
-- La guarda del "tomar": una fila por ticket tomado.
--
-- No guarda estado: solo hace que dos takers no puedan tomar el mismo
-- ticket. La carrera la arbitra el motor (PRIMARY KEY) en una sola
-- sentencia, y funciona igual en SQLite y en Turso.
CREATE TABLE IF NOT EXISTS ticket_claims (
    ticket_id TEXT NOT NULL,
    assignee  TEXT NOT NULL,
    actor     TEXT NOT NULL,
    at        TEXT NOT NULL,
    PRIMARY KEY (ticket_id)
);
"#,
];

/// Aplica los esquemas: los documentos, el modelo del core y la traza.
///
/// Además siembra el catálogo del ciclo de vida del ticket y agrega la
/// columna del modelo si la base es vieja.
pub fn apply_schema(store: &Store) -> Result<(), String> {
    for statement in SCHEMA
        .iter()
        .chain(SCHEMA_CORE.iter())
        .chain(super::requests::SCHEMA_REQUESTS.iter())
    {
        store
            .execute(statement, &[])
            .map_err(|e| format!("no se pudo crear el esquema: {e}"))?;
    }
    // El modelo del core: el catálogo de los tickets y el aviso de las
    // tablas viejas, que no se usan pero tampoco se borran.
    for aviso in super::ticket_store::migrar(store)? {
        eprintln!("aviso: {aviso}");
    }
    // Una base vieja puede no tener la columna del modelo: se agrega.
    if store
        .query("SELECT embedding_model FROM documents LIMIT 1", &[])
        .is_err()
    {
        store
            .execute(
                "ALTER TABLE documents ADD COLUMN embedding_model TEXT NOT NULL DEFAULT ''",
                &[],
            )
            .map_err(|e| format!("no se pudo agregar la columna embedding_model: {e}"))?;
    }
    Ok(())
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
}
