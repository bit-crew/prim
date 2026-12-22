//! `docs` — los documentos: se ingieren, se versionan y se sirven.
//!
//! La base es SQLite local por defecto y Turso cuando hay core: el mismo
//! esquema, el mismo DSN.
//!
//! Contrato de salida: igual que el resto de las herramientas del harness.
//! Todo bien, código 0. Errores, código 1 con una línea `error: ` por problema.
//!
//! Los comandos, arriba. El resto vive en este archivo —la base, el embedding,
//! la ingesta, los trabajos y la búsqueda— y en dos módulos: los tickets, que
//! son el contrato entre el OAS y el CAG, y su base.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

mod requests;
mod ticket_store;
mod tickets;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(run(&args))
}

/// Los comandos: el mismo flujo, con los argumentos ya separados.
fn run(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        Some("ingest") => command_ingest(&args[1..]),
        Some("extract") => command_extract(&args[1..]),
        Some("get") => command_get(&args[1..]),
        Some("search") => command_search(&args[1..]),
        Some("list") => command_list(&args[1..]),
        Some("render") => command_render(&args[1..]),
        Some("reembed") => command_reembed(&args[1..]),
        Some("investigar") => command_investigar(&args[1..]),
        Some("jobs") => command_jobs(&args[1..]),
        Some("job") => command_job(&args[1..]),
        Some("ticket") => tickets::command_ticket(&args[1..]),
        Some("tickets") => tickets::command_tickets(&args[1..]),
        Some("person") => tickets::command_person(&args[1..]),
        Some("project") => tickets::command_project(&args[1..]),
        Some("team") => tickets::command_team(&args[1..]),
        Some("requests") => requests::command_requests(&args[1..]),
        Some("dsn") => command_dsn(),
        Some("-h") | Some("--help") | None => {
            print_usage();
            0
        }
        Some(other) => {
            eprintln!("error: comando desconocido: {other}");
            print_usage();
            2
        }
    }
}

/// El destino de la base: el DSN del entorno o el archivo local.
fn dsn() -> String {
    std::env::var("PRIM_DOCS_DSN").unwrap_or_else(|_| {
        let home = dirs_home().unwrap_or_else(|| PathBuf::from("."));
        home.join(".local/share/prim/harness/docs.db")
            .to_string_lossy()
            .to_string()
    })
}

/// Imprime una línea sin panicar si el pipe se cierra (`| head`).
fn print_line(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

/// El HOME del usuario.
fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Abre la base y deja el esquema listo.
fn open() -> Result<Store, String> {
    let store = Store::open(&dsn())?;
    store.migrate()?;
    Ok(store)
}

/// El valor de una opción (`--clave valor`).
fn option(args: &[String], key: &str) -> Option<String> {
    let index = args.iter().position(|a| a == key)?;
    args.get(index + 1).cloned()
}

/// Ingiere un documento.
fn command_ingest(args: &[String]) -> u8 {
    let Some(file) = args.first().cloned() else {
        eprintln!("error: falta el archivo");
        return 2;
    };
    let Some(summary) = option(args, "--summary") else {
        eprintln!("error: falta --summary (el resumen lo calcula el agente)");
        return 2;
    };
    let path = PathBuf::from(&file);
    if !path.is_file() {
        eprintln!("error: no existe: {file}");
        return 1;
    }

    let content = match extract(&path) {
        Ok(content) => content,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };

    let source_ref = option(args, "--source-ref").unwrap_or_else(|| file.clone());
    let ingest = Ingest {
        file: file.clone(),
        summary,
        scope: option(args, "--scope").unwrap_or_else(|| "company".into()),
        project: option(args, "--project").unwrap_or_else(|| "company".into()),
        title: option(args, "--title").unwrap_or_else(|| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| file.clone())
        }),
        sender: option(args, "--sender").unwrap_or_default(),
        received_at: option(args, "--received-at").unwrap_or_else(current_timestamp),
        source: option(args, "--source").unwrap_or_else(|| "archivo".into()),
        source_ref,
        language: option(args, "--language").unwrap_or_else(|| "es".into()),
        ingested_by: option(args, "--ingested-by").unwrap_or_else(|| "agent".into()),
    };

    let source = embed_source();
    let model = source.as_ref().map(|s| s.model()).unwrap_or_default();
    let embedding = match source.as_ref().and_then(|s| embed_with(s, &content, false)) {
        Some(vector) => Value::Array(vector.into_iter().map(Value::from).collect()),
        None => {
            eprintln!("aviso: sin embeddings; el documento se guarda sin vector");
            empty_vector()
        }
    };

    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match store_document(&store, &ingest, &content, &embedding, &model) {
        Ok(Outcome::Stored { id, version }) => {
            println!("{id} v{version}");
            0
        }
        Ok(Outcome::Duplicate { id, version }) => {
            println!("{id} v{version} (sin cambios)");
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Extrae el texto de un documento y lo deja en la salida.
///
/// Es el paso previo: el agente lee el Markdown y escribe el resumen.
fn command_extract(args: &[String]) -> u8 {
    let Some(file) = args.first().cloned() else {
        eprintln!("error: falta el archivo");
        return 2;
    };
    let path = PathBuf::from(&file);
    match extract(&path) {
        Ok(content) => {
            use std::io::Write;
            let _ = write!(std::io::stdout().lock(), "{content}");
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Trae un documento.
fn command_get(args: &[String]) -> u8 {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del documento");
        return 2;
    };
    let field = option(args, "--field").unwrap_or_else(|| "summary".into());
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let sql = match option(args, "--version") {
        Some(_) => format!(
            "SELECT {field} FROM documents WHERE id = ? AND version = ? ORDER BY version DESC LIMIT 1"
        ),
        None => format!("SELECT {field} FROM documents WHERE id = ? AND vigente = 1 LIMIT 1"),
    };
    let params = match option(args, "--version") {
        Some(version) => vec![
            Value::from(id.clone()),
            Value::from(version.parse::<i64>().unwrap_or_default()),
        ],
        None => vec![Value::from(id.clone())],
    };
    match store.query(&sql, &params) {
        Ok(rows) => match rows.first() {
            Some(row) => {
                println!("{}", row[0].as_str().unwrap_or_default());
                0
            }
            None => {
                eprintln!("error: no está el documento {id}");
                1
            }
        },
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Busca documentos.
fn command_search(args: &[String]) -> u8 {
    let Some(query) = args.first().cloned() else {
        eprintln!("error: falta la consulta");
        return 2;
    };
    let filters = Filters {
        scope: option(args, "--scope"),
        project: option(args, "--project"),
        source: option(args, "--source"),
        since: option(args, "--since"),
        until: option(args, "--until"),
    };
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(10);
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let source = embed_source();
    let model = source.as_ref().map(|s| s.model()).unwrap_or_default();
    let embedding = source.as_ref().and_then(|s| embed_with(s, &query, true));
    match search(
        &store,
        &query,
        &filters,
        limit,
        embedding.as_deref(),
        &model,
    ) {
        Ok(hits) => {
            for hit in hits {
                print_line(&format!(
                    "{:.3}\t{}\tv{}\t{}\t{}",
                    hit.score, hit.id, hit.version, hit.title, hit.summary
                ));
            }
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Lista los documentos vigentes.
fn command_list(args: &[String]) -> u8 {
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let mut clauses = vec!["vigente = 1".to_string()];
    let mut params: Vec<Value> = Vec::new();
    if let Some(project) = option(args, "--project") {
        clauses.push("project = ?".to_string());
        params.push(Value::from(project));
    }
    if let Some(scope) = option(args, "--scope") {
        clauses.push("scope = ?".to_string());
        params.push(Value::from(scope));
    }
    let sql = format!(
        "SELECT id, version, title, received_at FROM documents WHERE {} ORDER BY received_at DESC LIMIT {limit}",
        clauses.join(" AND ")
    );
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match store.query(&sql, &params) {
        Ok(rows) => {
            for row in rows {
                print_line(&format!(
                    "{}\tv{}\t{}\t{}",
                    row[0].as_str().unwrap_or_default(),
                    row[1].as_i64().unwrap_or_default(),
                    row[3].as_str().unwrap_or_default(),
                    row[2].as_str().unwrap_or_default()
                ));
            }
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Devuelve el documento como HTML con el theme.
fn command_render(args: &[String]) -> u8 {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del documento");
        return 2;
    };
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let rows = match store.query(
        "SELECT title, content FROM documents WHERE id = ? AND vigente = 1 LIMIT 1",
        &[Value::from(id.clone())],
    ) {
        Ok(rows) => rows,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let Some(row) = rows.first() else {
        eprintln!("error: no está el documento {id}");
        return 1;
    };
    let title = row[0].as_str().unwrap_or_default().to_string();
    let content = row[1].as_str().unwrap_or_default().to_string();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, _) = visual::theme::Theme::resolve(&cwd);
    print!(
        "{}",
        visual::doc::markdown_to_html(&content, &theme, &title)
    );
    0
}

/// Rehace los vectores que no son del modelo actual.
///
/// Solo toca las filas cuyo vector es de otro modelo (o no hay): una llamada
/// por documento y se puede correr de nuevo.
fn command_reembed(_args: &[String]) -> u8 {
    let Some(source) = embed_source() else {
        eprintln!("error: no hay embeddings configurados (PRIM_EMBED_* o el modelo local)");
        return 1;
    };
    let model = source.model();
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let rows = match store.query(
        "SELECT id, version, content FROM documents WHERE embedding_model <> ? OR embedding_model = ''",
        &[Value::from(model.clone())],
    ) {
        Ok(rows) => rows,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if rows.is_empty() {
        println!("todos los vectores son del modelo {model}");
        return 0;
    }
    let mut done = 0;
    for row in rows {
        let id = row[0].as_str().unwrap_or_default().to_string();
        let version = row[1].as_i64().unwrap_or_default();
        let content = row[2].as_str().unwrap_or_default().to_string();
        let Some(vector) = embed_with(&source, &content, false) else {
            eprintln!("error: no se pudo vectorizar {id} v{version} (continuo)");
            continue;
        };
        let value = Value::Array(vector.into_iter().map(Value::from).collect());
        if let Err(message) = store.execute(
            "UPDATE documents SET embedding = ?, embedding_model = ? WHERE id = ? AND version = ?",
            &[
                value,
                Value::from(model.clone()),
                Value::from(id.clone()),
                Value::from(version),
            ],
        ) {
            eprintln!("error: {message}");
            continue;
        }
        done += 1;
    }
    println!("{done} vectores rehechos con {model}");
    0
}

/// Delega una investigación al OAS y devuelve el id del trabajo.
///
/// El turno sigue: el pedido queda registrado y el OAS lo toma, lo resuelve y
/// lo cierra con el resumen. Quien lo pidió lo encuentra con `docs job <id>`.
fn command_investigar(args: &[String]) -> u8 {
    let Some(question) = args.first().cloned() else {
        eprintln!("error: falta la pregunta");
        return 2;
    };
    let requested_by = option(args, "--por").unwrap_or_else(|| "desconocido".into());
    let channel = option(args, "--canal").unwrap_or_else(|| "mcp".into());
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match create(&store, "investigar", &question, &requested_by, &channel) {
        Ok(id) => {
            println!("{id}");
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Los trabajos: los pendientes primero, y el filtro por estado si se pide.
fn command_jobs(args: &[String]) -> u8 {
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let status = option(args, "--status");
    match list(&store, status.as_deref(), limit) {
        Ok(list) => {
            for job in list {
                print_line(&format!(
                    "{}\t{}\t{}\t{}\t{}",
                    job.id, job.kind, job.status, job.created_at, job.question
                ));
            }
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El estado de un trabajo: y las tres acciones del ciclo de vida.
///
/// Tomar (`--take`), cerrar (`--close`) y fallar (`--fail`) son excluyentes:
/// un trabajo se toma una vez y se cierra una vez.
fn command_job(args: &[String]) -> u8 {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del trabajo");
        return 2;
    };
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };

    let do_take = args.iter().any(|a| a == "--take");
    let do_close = args.iter().any(|a| a == "--close");
    let do_fail = args.iter().any(|a| a == "--fail");
    if [do_take, do_close, do_fail]
        .iter()
        .filter(|on| **on)
        .count()
        > 1
    {
        eprintln!("error: solo una acción por trabajo (--take, --close o --fail)");
        return 2;
    }

    let outcome = if do_take {
        take(&store, &id).map(|()| "tomado".to_string())
    } else if do_close {
        match option(args, "--summary") {
            Some(summary) => close(
                &store,
                &id,
                &summary,
                &option(args, "--documents").unwrap_or_default(),
            )
            .map(|()| "cerrado".to_string()),
            None => {
                eprintln!(
                    "error: cerrar un trabajo necesita --summary (el resumen es el resultado)"
                );
                return 2;
            }
        }
    } else if do_fail {
        match option(args, "--reason") {
            Some(reason) => fail(&store, &id, &reason).map(|()| "fallo".to_string()),
            None => {
                eprintln!("error: fallar un trabajo necesita --reason (el motivo)");
                return 2;
            }
        }
    } else {
        match get(&store, &id) {
            Ok(Some(job)) => {
                println!("estado: {}", job.status);
                println!("tipo: {}", job.kind);
                println!("pedido por: {} ({})", job.requested_by, job.channel);
                println!("pregunta: {}", job.question);
                if !job.summary.is_empty() {
                    println!("resumen: {}", job.summary);
                }
                if !job.document_ids.is_empty() {
                    println!("documentos: {}", job.document_ids);
                }
                if !job.finished_at.is_empty() {
                    println!("cerrado: {}", job.finished_at);
                }
                return 0;
            }
            Ok(None) => {
                eprintln!("error: no está el trabajo {id}");
                return 1;
            }
            Err(message) => {
                eprintln!("error: {message}");
                return 1;
            }
        }
    };

    match outcome {
        Ok(verb) => {
            println!("{id}: {verb}");
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Muestra dónde está la base.
fn command_dsn() -> u8 {
    println!("{}", dsn());
    0
}

/// Imprime cómo se usa el binario.
fn print_usage() {
    eprintln!(
        "docs — los documentos: se ingieren, se versionan y se sirven.

Uso:
  docs ingest <archivo> --summary \"...\" [--id] [--scope] [--project]
                 [--title] [--sender] [--received-at] [--source]
                 [--source-ref] [--language]
  docs extract <archivo>
  docs get <id> [--version n] [--field summary|content|title]
  docs search <consulta> [--scope] [--project] [--source] [--since]
                   [--until] [--limit n]
  docs list [--project] [--scope] [--limit n]
  docs render <id>
  docs reembed
  docs investigar <pregunta> [--por <quien>] [--canal <canal>]
  docs jobs [--status <estado>] [--limit n]
  docs job <id>
  docs job <id> --take
  docs job <id> --close --summary \"...\" [--documents \"id1,id2\"]
  docs job <id> --fail --reason \"...\"
  docs tickets [--state <estado>] [--executor <e>] [--project <p>] [--role <r>]
               [--assignee <discord_id>] [--actor <rol>] [--as <discord_id>]
               [--limit n]
  docs ticket create --file <ruta> --title \"...\" --kind <tipo>
                      --executor <oas|cag|persona> --project <proyecto>
                      --role <rol> [--risk r] [--origin o] [--reversible si|no]
                      [--blocks <T-001>] [--actor <rol>] [--as <discord_id>]
  docs ticket <id> [--actor <rol>] [--as <discord_id>]
  docs ticket <id> --field contract|state|hash|blockers|blocks|events|assignee|project|role|verdict
  docs ticket <id> --transition <estado> --actor <oas|cag|persona|auto>
                   [--as <discord_id>] [--note \"...\"]
  docs ticket <id> --version --file <ruta> --actor oas [--note \"...\"]
  docs ticket <id> --comment --actor <a> [--as <discord_id>] --note \"...\"
  docs ticket <id> --block --actor <a> [--as <discord_id>] --note \"...\" [--total]
  docs ticket <id> --resolve-block <id-evento> --actor <a>
  docs ticket <id> --verdict <aprobado|aprobado con reparos|rechazado> --actor <a>
                   [--as <discord_id>] [--note \"...\"]
  docs ticket <id> --merge --into <T-002> --actor oas [--note \"...\"]
  docs ticket <id> --blocked-by <T-009> [--actor <a>] [--note \"...\"]
  docs ticket <id> --unblocks <T-009> --actor oas [--note \"...\"]
  docs ticket <id> --verify [--hash <h>]
  docs person add --id <discord_id> --name <nombre> --role <rol> [--team <equipo>]
  docs project add --id <proyecto> --name <nombre> [--po <discord_id>]
                    [--channel <discord_channel_id>]
  docs project member --project <p> --person <discord_id> [--remove]
  docs team add --id <equipo> --name <nombre> [--lead <discord_id>]
  docs team member --team <t> --person <discord_id> [--remove]
  docs requests --add --kind <tipo> [--slug \"...\"] [--actor <a>]
  docs requests --top n [--kind <tipo>]
  docs dsn

La base: SQLite local por defecto, Turso con PRIM_DOCS_DSN. El destino
por defecto es ~/.local/share/prim/harness/docs.db."
    );
}

// ---------------------------------------------------------------------------
// La base: SQLite local o Turso, con el mismo esquema.
// ---------------------------------------------------------------------------

/// El esquema de la tabla de documentos.
///
/// `id` es la identidad del documento entre versiones; la clave primaria es
/// `(id, version)`. `vigente` marca la versión que aplica.
const SCHEMA: &[&str] = &[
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
enum Store {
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
    fn open(dsn: &str) -> Result<Store, String> {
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
    fn migrate(&self) -> Result<(), String> {
        for statement in SCHEMA
            .iter()
            .chain(ticket_store::SCHEMA_CORE.iter())
            .chain(requests::SCHEMA_REQUESTS.iter())
        {
            self.execute(statement, &[])
                .map_err(|e| format!("no se pudo crear el esquema: {e}"))?;
        }
        // El modelo del core: el catálogo de los tickets y el aviso de las
        // tablas viejas, que no se usan pero tampoco se borran.
        for aviso in ticket_store::migrar(self)? {
            eprintln!("aviso: {aviso}");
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
    fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>, String> {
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
    fn execute(&self, sql: &str, params: &[Value]) -> Result<(), String> {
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

// ---------------------------------------------------------------------------
// El embedding: un modelo local o una API, y el sello de con que se hizo.
// ---------------------------------------------------------------------------

/// De donde sale el embedding.
#[derive(Debug, Clone, PartialEq)]
enum EmbedSource {
    /// Una API compatible con `/embeddings`.
    Api {
        /// La base de la API.
        url: String,
        /// La clave.
        key: String,
        /// El modelo.
        model: String,
    },
    /// Un modelo local: un binario que lee el texto y devuelve el vector.
    Local {
        /// El binario.
        path: PathBuf,
        /// El nombre del modelo (el sello que queda en el corpus).
        model: String,
    },
}

impl EmbedSource {
    /// El sello del modelo: lo que se guarda con cada vector.
    fn model(&self) -> String {
        match self {
            EmbedSource::Api { model, .. } => model.clone(),
            EmbedSource::Local { model, .. } => model.clone(),
        }
    }
}

/// La fuente de embeddings, si hay alguna.
///
/// La API tiene prioridad (si esta configurada). Si no, se busca el modelo
/// local: el binario `embed` en el PATH o en el directorio del harness.
fn embed_source() -> Option<EmbedSource> {
    if let (Ok(url), Ok(key)) = (
        std::env::var("PRIM_EMBED_URL"),
        std::env::var("PRIM_EMBED_KEY"),
    ) {
        let model = std::env::var("PRIM_EMBED_MODEL").ok()?;
        return Some(EmbedSource::Api { url, key, model });
    }
    let model = std::env::var("PRIM_EMBED_MODEL").ok()?;
    let path = find_local_embedder()?;
    Some(EmbedSource::Local { path, model })
}

/// Donde puede estar el binario del modelo local.
fn find_local_embedder() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join("embed"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let harness = PathBuf::from(home).join(".local/share/prim/harness");
        candidates.push(harness.join("bin/embed"));
    }
    candidates.into_iter().find(|path| path.is_file())
}

/// El vector de un texto con una fuente concreta.
///
/// `query` distingue una consulta de un documento: el embedder local lo sabe
/// (el flag `--query`), y la API lo recibe por el prefijo que se configure.
fn embed_with(source: &EmbedSource, text: &str, query: bool) -> Option<Vec<f32>> {
    match source {
        EmbedSource::Api { url, key, model } => embed_api(url, key, model, text, query),
        EmbedSource::Local { path, .. } => embed_local(path, text, query),
    }
}

/// El vector contra una API compatible con `/embeddings`.
fn embed_api(url: &str, key: &str, model: &str, text: &str, query: bool) -> Option<Vec<f32>> {
    let prefix = if query {
        std::env::var("PRIM_EMBED_PREFIX_QUERY").unwrap_or_default()
    } else {
        std::env::var("PRIM_EMBED_PREFIX_DOCUMENT").unwrap_or_default()
    };
    let request = serde_json::json!({ "model": model, "input": format!("{prefix}{text}") });
    let response = ureq::post(&format!("{}/embeddings", url.trim_end_matches('/')))
        .header("Authorization", &format!("Bearer {key}"))
        .send_json(request)
        .ok()?;
    let body: Value = response.into_body().read_json().ok()?;
    let vector = body
        .get("data")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|item| item.get("embedding"))
        .and_then(Value::as_array)?;
    Some(
        vector
            .iter()
            .filter_map(Value::as_f64)
            .map(|v| v as f32)
            .collect(),
    )
}

/// El vector contra el modelo local: el binario lee el texto y devuelve el
/// vector como un array JSON.
fn embed_local(binary: &Path, text: &str, query: bool) -> Option<Vec<f32>> {
    let mut command = Command::new(binary);
    if query {
        command.arg("--query");
    }
    let mut child = command
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    {
        let mut stdin = child.stdin.take()?;
        use std::io::Write;
        let _ = stdin.write_all(text.as_bytes());
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value: Value = serde_json::from_slice(&output.stdout).ok()?;
    let vector = value.as_array()?;
    Some(
        vector
            .iter()
            .filter_map(Value::as_f64)
            .map(|v| v as f32)
            .collect(),
    )
}

/// El vector vacio: el documento se guarda igual, pero no se busca por sentido.
fn empty_vector() -> Value {
    Value::Array(Vec::new())
}

// ---------------------------------------------------------------------------
// La ingesta: extraer, deduplicar, versionar y guardar.
// ---------------------------------------------------------------------------

/// Lo que llega con el documento.
struct Ingest {
    /// El archivo a extraer.
    file: String,
    /// El resumen, que calcula el agente (una vez).
    summary: String,
    /// `company` (transversal) o `project`.
    scope: String,
    /// A qué proyecto pertenece.
    project: String,
    /// El título.
    title: String,
    /// Quién lo mandó.
    sender: String,
    /// Cuándo llegó.
    received_at: String,
    /// Por dónde llegó: `discord`, `email`, `archivo`, `web`.
    source: String,
    /// La referencia de origen: el id del mensaje, la url o la ruta.
    source_ref: String,
    /// El idioma del documento.
    language: String,
    /// Quién hizo la ingesta.
    ingested_by: String,
}

/// Lo que pasó al ingerir.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// El documento se guardó como una versión nueva.
    Stored {
        /// El id del documento.
        id: String,
        /// La versión guardada.
        version: i64,
    },
    /// El contenido era el mismo: no se creó una versión.
    Duplicate {
        /// El id del documento.
        id: String,
        /// La versión que ya estaba.
        version: i64,
    },
}

/// Extrae el Markdown del documento.
///
/// Un PDF escaneado no trae texto: AnyDoc lo dice (`NeedsOcr`) y el agente
/// tiene que leer las páginas con su modelo. Acá no se hace OCR.
fn extract(path: &Path) -> Result<String, String> {
    anydoc::to_markdown(path).map_err(|e| {
        let message = format!("{e:?}");
        if message.to_lowercase().contains("ocr") {
            format!("{path:?} necesita OCR: pasale las páginas al agente (el harness no trae motor de OCR)")
        } else {
            format!("no se pudo extraer {path:?}: {message}")
        }
    })
}

/// El hash del contenido: el dedupe de las versiones.
fn hash(content: &str) -> String {
    hex(&Sha256::digest(content.as_bytes()))
}

/// El hash de un archivo: la clave del blob (content-addressed).
fn file_hash(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("no se pudo leer {path:?}: {e}"))?;
    Ok(hex(&Sha256::digest(&bytes)))
}

/// El id del documento: estable entre versiones.
fn document_id(source_ref: &str) -> String {
    format!("doc-{}", &hash(source_ref)[..12])
}

/// La versión vigente de un documento, si la hay.
fn vigente_version(store: &Store, id: &str) -> Result<Option<(i64, String)>, String> {
    let rows = store.query(
        "SELECT version, content_hash FROM documents WHERE id = ? AND vigente = 1",
        &[Value::from(id)],
    )?;
    Ok(rows.first().map(|row| {
        (
            row[0].as_i64().unwrap_or_default(),
            row[1].as_str().unwrap_or_default().to_string(),
        )
    }))
}

/// La última versión de un documento.
fn last_version(store: &Store, id: &str) -> Result<i64, String> {
    let rows = store.query(
        "SELECT MAX(version) FROM documents WHERE id = ?",
        &[Value::from(id)],
    )?;
    Ok(rows.first().and_then(|row| row[0].as_i64()).unwrap_or(0))
}

/// Guarda el documento: deduplica, versiona y escribe la fila completa.
fn store_document(
    store: &Store,
    ingest: &Ingest,
    content: &str,
    embedding: &Value,
    model: &str,
) -> Result<Outcome, String> {
    let id = document_id(&ingest.source_ref);
    let content_hash = hash(content);
    let original_hash = file_hash(Path::new(&ingest.file))?;

    if let Some((version, current_hash)) = vigente_version(store, &id)? {
        if current_hash == content_hash {
            return Ok(Outcome::Duplicate { id, version });
        }
    }

    let version = last_version(store, &id)? + 1;
    let now = current_timestamp();

    // La versión que estaba vigente pasa a histórica: va antes del insert, o
    // apagaría la versión nueva.
    store.execute(
        "UPDATE documents SET vigente = 0, superseded_by = ? WHERE id = ? AND vigente = 1",
        &[Value::from(version.to_string()), Value::from(id.clone())],
    )?;

    store.execute(
        "INSERT INTO documents (id, version, vigente, scope, project, title, sender, received_at, source, source_ref, url_original, mime, pages, language, content, summary, content_hash, embedding, embedding_model, superseded_by, ingested_at, ingested_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Value::from(id.clone()),
            Value::from(version),
            Value::from(1),
            Value::from(ingest.scope.clone()),
            Value::from(ingest.project.clone()),
            Value::from(ingest.title.clone()),
            Value::from(ingest.sender.clone()),
            Value::from(ingest.received_at.clone()),
            Value::from(ingest.source.clone()),
            Value::from(ingest.source_ref.clone()),
            Value::from(format!("blob:sha256/{original_hash}")),
            Value::from(mime_of(&ingest.file)),
            Value::from(0),
            Value::from(ingest.language.clone()),
            Value::from(content),
            Value::from(ingest.summary.clone()),
            Value::from(content_hash),
            embedding.clone(),
            Value::from(model),
            Value::from(""),
            Value::from(now),
            Value::from(ingest.ingested_by.clone()),
        ],
    )?;

    Ok(Outcome::Stored { id, version })
}

/// El tipo MIME, deducido de la extensión.
fn mime_of(file: &str) -> String {
    let extension = file.rsplit('.').next().unwrap_or("").to_lowercase();
    match extension.as_str() {
        "pdf" => "application/pdf",
        "docx" | "doc" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "pptx" | "ppt" => {
            "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        }
        "xlsx" | "xls" | "csv" => "text/csv",
        "md" => "text/markdown",
        "html" => "text/html",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
    .to_string()
}

/// La fecha y hora de ahora, en ISO.
fn current_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    format!("{seconds}")
}

/// El hash en hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Los trabajos: pedidos que alguien deja y el OAS toma, resuelve y cierra.
// ---------------------------------------------------------------------------

/// El trabajo está pendiente: nadie lo tomó.
const PENDIENTE: &str = "pendiente";
/// El trabajo lo está haciendo alguien.
const CORRIENDO: &str = "corriendo";
/// El trabajo está hecho: tiene resumen.
const HECHO: &str = "hecho";
/// El trabajo no se pudo hacer: el motivo está en el resumen.
const FALLO: &str = "fallo";

/// Un trabajo.
#[derive(Debug, Clone)]
struct Job {
    /// El identificador.
    id: String,
    /// Qué tipo de trabajo es.
    kind: String,
    /// La pregunta o el pedido.
    question: String,
    /// En qué estado está.
    status: String,
    /// Quién lo pidió.
    requested_by: String,
    /// Por dónde llegó: `mcp`, `discord`, `email`.
    channel: String,
    /// El resumen (o el motivo, si falló).
    summary: String,
    /// Los documentos que salieron de él.
    document_ids: String,
    /// Cuándo se creó.
    created_at: String,
    /// Cuándo se cerró.
    finished_at: String,
}

/// Crea un trabajo pendiente y devuelve su id.
///
/// El id lleva los nanos: dos pedidos iguales en el mismo segundo son dos
/// trabajos, no uno con id repetido.
fn create(
    store: &Store,
    kind: &str,
    question: &str,
    requested_by: &str,
    channel: &str,
) -> Result<String, String> {
    let now = timestamp();
    let salt = unique();
    let id = format!(
        "job-{}",
        &hash(&format!("{kind}{question}{now}{salt}"))[..12]
    );
    store.execute(
        "INSERT INTO jobs (id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at) VALUES (?, ?, ?, ?, ?, ?, '', '', ?, '')",
        &[
            Value::from(id.clone()),
            Value::from(kind),
            Value::from(question),
            Value::from(PENDIENTE),
            Value::from(requested_by),
            Value::from(channel),
            Value::from(now),
        ],
    )?;
    Ok(id)
}

/// Los trabajos, del más viejo al más nuevo.
///
/// Con `status` se filtran; sin filtro salen todos.
fn list(store: &Store, status: Option<&str>, limit: usize) -> Result<Vec<Job>, String> {
    let mut clauses = Vec::new();
    let mut params: Vec<Value> = Vec::new();
    if let Some(status) = status {
        clauses.push("status = ?".to_string());
        params.push(Value::from(status));
    }
    let where_clause = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };
    let sql = format!(
        "SELECT id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at FROM jobs{where_clause} ORDER BY created_at ASC LIMIT {limit}"
    );
    Ok(store
        .query(&sql, &params)?
        .iter()
        .map(|row| Job {
            id: row[0].as_str().unwrap_or_default().to_string(),
            kind: row[1].as_str().unwrap_or_default().to_string(),
            question: row[2].as_str().unwrap_or_default().to_string(),
            status: row[3].as_str().unwrap_or_default().to_string(),
            requested_by: row[4].as_str().unwrap_or_default().to_string(),
            channel: row[5].as_str().unwrap_or_default().to_string(),
            summary: row[6].as_str().unwrap_or_default().to_string(),
            document_ids: row[7].as_str().unwrap_or_default().to_string(),
            created_at: row[8].as_str().unwrap_or_default().to_string(),
            finished_at: row[9].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

/// Un trabajo por su id.
fn get(store: &Store, id: &str) -> Result<Option<Job>, String> {
    let rows = store.query(
        "SELECT id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at FROM jobs WHERE id = ?",
        &[Value::from(id)],
    )?;
    Ok(rows.first().map(|row| Job {
        id: row[0].as_str().unwrap_or_default().to_string(),
        kind: row[1].as_str().unwrap_or_default().to_string(),
        question: row[2].as_str().unwrap_or_default().to_string(),
        status: row[3].as_str().unwrap_or_default().to_string(),
        requested_by: row[4].as_str().unwrap_or_default().to_string(),
        channel: row[5].as_str().unwrap_or_default().to_string(),
        summary: row[6].as_str().unwrap_or_default().to_string(),
        document_ids: row[7].as_str().unwrap_or_default().to_string(),
        created_at: row[8].as_str().unwrap_or_default().to_string(),
        finished_at: row[9].as_str().unwrap_or_default().to_string(),
    }))
}

/// El OAS toma el trabajo: queda corriendo.
///
/// Solo un trabajo pendiente se puede tomar.
fn take(store: &Store, id: &str) -> Result<(), String> {
    let job = get(store, id)?.ok_or_else(|| format!("no está el trabajo {id}"))?;
    if job.status != PENDIENTE {
        return Err(format!(
            "el trabajo {id} no está pendiente (está {})",
            job.status
        ));
    }
    store.execute(
        "UPDATE jobs SET status = ? WHERE id = ?",
        &[Value::from(CORRIENDO), Value::from(id)],
    )?;
    Ok(())
}

/// El OAS cierra el trabajo: queda hecho, con su resumen y sus documentos.
///
/// Un trabajo ya cerrado no se vuelve a cerrar.
fn close(store: &Store, id: &str, summary: &str, document_ids: &str) -> Result<(), String> {
    finish(store, id, HECHO, summary, document_ids)
}

/// El trabajo no se pudo hacer: queda en fallo, con el motivo.
fn fail(store: &Store, id: &str, reason: &str) -> Result<(), String> {
    finish(store, id, FALLO, reason, "")
}

/// Cierra el trabajo con un estado final.
fn finish(
    store: &Store,
    id: &str,
    status: &str,
    summary: &str,
    document_ids: &str,
) -> Result<(), String> {
    let job = get(store, id)?.ok_or_else(|| format!("no está el trabajo {id}"))?;
    if job.status == HECHO || job.status == FALLO {
        return Err(format!(
            "el trabajo {id} ya está cerrado (está {})",
            job.status
        ));
    }
    store.execute(
        "UPDATE jobs SET status = ?, summary = ?, document_ids = ?, finished_at = ? WHERE id = ?",
        &[
            Value::from(status),
            Value::from(summary),
            Value::from(document_ids),
            Value::from(timestamp()),
            Value::from(id),
        ],
    )?;
    Ok(())
}

/// La hora de ahora, en ISO-8601 UTC con milisegundos.
///
/// Formato de longitud fija: el orden lexicografico es el orden del tiempo, y
/// dos trabajos del mismo milisegundo no se confunden.
fn timestamp() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    iso8601(millis)
}

/// Un instante en milisegundos, en ISO-8601 UTC (`2026-12-04T10:28:25.123Z`).
fn iso8601(millis: u64) -> String {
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
fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// La búsqueda: filtros relacionales, similitud y palabras.
// ---------------------------------------------------------------------------

/// Los filtros de una búsqueda.
#[derive(Debug, Default, Clone)]
struct Filters {
    /// `company` o `project`.
    scope: Option<String>,
    /// El proyecto.
    project: Option<String>,
    /// Por dónde llegó.
    source: Option<String>,
    /// Desde cuándo (inclusive).
    since: Option<String>,
    /// Hasta cuándo (inclusive).
    until: Option<String>,
}

/// Un resultado de la búsqueda.
#[derive(Debug, Clone)]
struct Hit {
    /// El id del documento.
    id: String,
    /// La versión.
    version: i64,
    /// El título.
    title: String,
    /// El resumen.
    summary: String,
    /// El puntaje.
    score: f64,
}

/// Busca documentos vigentes.
fn search(
    store: &Store,
    query: &str,
    filters: &Filters,
    limit: usize,
    embedding: Option<&[f32]>,
    model: &str,
) -> Result<Vec<Hit>, String> {
    let mut clauses = vec!["vigente = 1".to_string()];
    let mut params: Vec<Value> = Vec::new();
    if let Some(scope) = &filters.scope {
        clauses.push("scope = ?".to_string());
        params.push(Value::from(scope.clone()));
    }
    if let Some(project) = &filters.project {
        clauses.push("project = ?".to_string());
        params.push(Value::from(project.clone()));
    }
    if let Some(source) = &filters.source {
        clauses.push("source = ?".to_string());
        params.push(Value::from(source.clone()));
    }
    if let Some(since) = &filters.since {
        clauses.push("received_at >= ?".to_string());
        params.push(Value::from(since.clone()));
    }
    if let Some(until) = &filters.until {
        clauses.push("received_at <= ?".to_string());
        params.push(Value::from(until.clone()));
    }
    let sql = format!(
        "SELECT id, version, title, summary, content, embedding, embedding_model FROM documents WHERE {}",
        clauses.join(" AND ")
    );
    let rows = store.query(&sql, &params)?;

    let terms = terms_of(query);
    let mut hits: Vec<Hit> = Vec::new();
    for row in rows {
        let title = row[2].as_str().unwrap_or_default().to_string();
        let summary = row[3].as_str().unwrap_or_default().to_string();
        let content = row[4].as_str().unwrap_or_default().to_string();
        // El vector solo cuenta si lo hizo el modelo actual: si el modelo
        // cambio, el documento se busca por palabras hasta que se rehagan.
        let same_model = row[6].as_str().unwrap_or_default() == model;
        let document_vector = if same_model { vector_of(&row[5]) } else { None };
        let semantic = match (embedding, document_vector.as_ref()) {
            (Some(query_vector), Some(document_vector)) => cosine(query_vector, document_vector),
            _ => 0.0,
        };
        let keyword = keyword_score(&terms, &format!("{title} {summary} {content}"));
        let score = if embedding.is_some() && document_vector.is_some() {
            0.7 * semantic + 0.3 * keyword
        } else {
            keyword
        };
        if score <= 0.0 && !terms.is_empty() {
            continue;
        }
        hits.push(Hit {
            id: row[0].as_str().unwrap_or_default().to_string(),
            version: row[1].as_i64().unwrap_or_default(),
            title,
            summary,
            score,
        });
    }
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits.truncate(limit);
    Ok(hits)
}

/// Las palabras de una consulta: las que tienen algo que decir.
fn terms_of(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() > 2)
        .map(|word| word.to_string())
        .collect()
}

/// El vector de una fila, si tiene.
fn vector_of(value: &Value) -> Option<Vec<f32>> {
    let array = value.as_array()?;
    if array.is_empty() {
        return None;
    }
    Some(
        array
            .iter()
            .filter_map(Value::as_f64)
            .map(|v| v as f32)
            .collect(),
    )
}

/// La similitud del coseno entre dos vectores.
fn cosine(a: &[f32], b: &[f32]) -> f64 {
    let size = a.len().min(b.len());
    if size == 0 {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut norm_a = 0.0_f64;
    let mut norm_b = 0.0_f64;
    for index in 0..size {
        dot += f64::from(a[index]) * f64::from(b[index]);
        norm_a += f64::from(a[index]).powi(2);
        norm_b += f64::from(b[index]).powi(2);
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    dot / (norm_a.sqrt() * norm_b.sqrt())
}

/// Cuántas palabras de la consulta aparecen en el texto.
fn keyword_score(terms: &[String], text: &str) -> f64 {
    if terms.is_empty() {
        return 0.0;
    }
    let text = text.to_lowercase();
    let found = terms
        .iter()
        .filter(|term| text.contains(term.as_str()))
        .count();
    found as f64 / terms.len() as f64
}

// ---------------------------------------------------------------------------
// Las pruebas.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests_base {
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

#[cfg(test)]
mod tests_embedding {
    use super::*;

    #[test]
    fn without_configuration_there_is_no_embedding() {
        if embed_source().is_none() {
            assert!(embed_with(
                &EmbedSource::Local {
                    path: PathBuf::from("/nope"),
                    model: "x".into()
                },
                "hola",
                false
            )
            .is_none());
        }
    }

    #[test]
    fn the_empty_vector_is_an_empty_array() {
        assert_eq!(empty_vector(), Value::Array(Vec::new()));
    }

    #[test]
    fn the_model_is_the_seal_of_the_vectors() {
        let source = EmbedSource::Local {
            path: PathBuf::from("/bin/embed"),
            model: "bge-small".to_string(),
        };
        assert_eq!(source.model(), "bge-small");
    }
}

#[cfg(test)]
mod tests_ingesta {
    use super::*;

    #[test]
    fn the_hash_is_stable() {
        assert_eq!(hash("hola"), hash("hola"));
        assert_ne!(hash("hola"), hash("chau"));
        assert_eq!(hash("hola").len(), 64);
    }

    #[test]
    fn the_id_is_stable_between_versions() {
        let id = document_id("mensaje-42");
        assert_eq!(id, document_id("mensaje-42"));
        assert_ne!(id, document_id("mensaje-43"));
        assert!(id.starts_with("doc-"));
    }

    #[test]
    fn the_mime_comes_from_the_extension() {
        assert_eq!(mime_of("a.pdf"), "application/pdf");
        assert_eq!(mime_of("a.md"), "text/markdown");
    }
}

#[cfg(test)]
mod tests_busqueda {
    use super::*;

    #[test]
    fn the_terms_are_the_meaningful_words() {
        let terms = terms_of("la venta de la casa en 2026");
        assert!(terms.contains(&"venta".to_string()));
        assert!(terms.contains(&"casa".to_string()));
        assert!(!terms.contains(&"la".to_string()));
    }

    #[test]
    fn the_cosine_of_the_same_vector_is_one() {
        let vector = vec![0.5_f32, 0.5];
        assert!((cosine(&vector, &vector) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_cosine_of_orthogonal_vectors_is_zero() {
        let a = vec![1.0_f32, 0.0];
        let b = vec![0.0_f32, 1.0];
        assert!(cosine(&a, &b).abs() < 1e-6);
    }

    #[test]
    fn the_keyword_score_counts_the_matches() {
        let terms = terms_of("venta casa");
        assert!((keyword_score(&terms, "la venta de la casa") - 1.0).abs() < 1e-6);
        assert!(keyword_score(&terms, "otra cosa") < 0.01);
    }
}

#[cfg(test)]
mod tests_trabajos {
    use super::*;

    /// Los escenarios del ciclo de vida: (nombre, estado inicial, operación,
    /// estado final esperado).
    const CICLO: &[(&str, &str, &str, &str)] = &[
        ("tomar", PENDIENTE, "tomar", CORRIENDO),
        ("cerrar sin tomar", PENDIENTE, "cerrar", HECHO),
        ("cerrar después de tomar", CORRIENDO, "cerrar", HECHO),
        ("fallar sin tomar", PENDIENTE, "fallar", FALLO),
        ("fallar después de tomar", CORRIENDO, "fallar", FALLO),
    ];

    /// Una base propia para cada prueba, con el esquema listo.
    fn test_db(name: &str) -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("docs_jobs_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directorio");
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        store.migrate().expect("esquema");
        (store, dir)
    }

    /// Deja un trabajo en el estado inicial del escenario.
    fn job_en(store: &Store, status: &str) -> String {
        let id = create(store, "investigar", "¿qué más?", "cag", "mcp").expect("crea");
        if status == CORRIENDO {
            take(store, &id).expect("toma");
        }
        id
    }

    #[test]
    fn un_trabajo_nace_pendiente_con_quien_lo_pidio() {
        let (store, dir) = test_db("nace");
        let id = create(&store, "investigar", "qué es X", "cag", "mcp").expect("crea");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.status, PENDIENTE);
        assert_eq!(job.question, "qué es X");
        assert_eq!(job.requested_by, "cag");
        assert_eq!(job.channel, "mcp");
        assert_eq!(job.summary, "");
        assert_eq!(job.finished_at, "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dos_pedidos_iguales_son_dos_trabajos() {
        let (store, dir) = test_db("iguales");
        let uno = create(&store, "investigar", "qué es X", "cag", "mcp").expect("crea");
        let otro = create(&store, "investigar", "qué es X", "cag", "mcp").expect("crea");
        assert_ne!(uno, otro);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn los_trabajos_se_listan_y_se_filtran_por_estado() {
        let (store, dir) = test_db("lista");
        let pendiente = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        let hecho = create(&store, "investigar", "b", "cag", "mcp").expect("crea");
        close(&store, &hecho, "el resumen", "doc-1").expect("cierra");
        let todos = list(&store, None, 10).expect("lista");
        assert_eq!(todos.len(), 2);
        let hechos = list(&store, Some(HECHO), 10).expect("lista");
        assert_eq!(hechos.len(), 1);
        assert_eq!(hechos[0].id, hecho);
        let pendientes = list(&store, Some(PENDIENTE), 10).expect("lista");
        assert_eq!(pendientes.len(), 1);
        assert_eq!(pendientes[0].id, pendiente);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_ciclo_de_vida_cambia_el_estado_como_corresponde() {
        for (name, inicial, operacion, esperado) in CICLO {
            let (store, dir) = test_db(name);
            let id = job_en(&store, inicial);
            let resultado = match *operacion {
                "tomar" => take(&store, &id),
                "cerrar" => close(&store, &id, "el resumen", "doc-1"),
                _ => fail(&store, &id, "no se pudo"),
            };
            assert!(resultado.is_ok(), "{name}: {resultado:?}");
            let job = get(&store, &id).expect("lee").expect("existe");
            assert_eq!(job.status, *esperado, "{name}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn cerrar_deja_el_resumen_los_documentos_y_la_hora() {
        let (store, dir) = test_db("cierra");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        take(&store, &id).expect("toma");
        close(&store, &id, "el resumen", "doc-1,doc-2").expect("cierra");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.status, HECHO);
        assert_eq!(job.summary, "el resumen");
        assert_eq!(job.document_ids, "doc-1,doc-2");
        assert!(!job.finished_at.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fallar_deja_el_motivo() {
        let (store, dir) = test_db("falla");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        fail(&store, &id, "no hay red").expect("falla");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.status, FALLO);
        assert_eq!(job.summary, "no hay red");
        assert!(!job.finished_at.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trabajo_cerrado_no_se_cierra_dos_veces() {
        let (store, dir) = test_db("recierra");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        close(&store, &id, "el resumen", "").expect("cierra");
        let error = close(&store, &id, "otro resumen", "").expect_err("no se puede");
        assert!(error.contains("ya está cerrado"), "{error}");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.summary, "el resumen");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trabajo_ya_tomado_no_se_toma_dos_veces() {
        let (store, dir) = test_db("retoma");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        take(&store, &id).expect("toma");
        let error = take(&store, &id).expect_err("no se puede");
        assert!(error.contains("no está pendiente"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trabajo_que_no_existe_da_error() {
        let (store, dir) = test_db("fantasma");
        let error = get(&store, "job-nada").expect("lee");
        assert!(error.is_none());
        let error = take(&store, "job-nada").expect_err("no se puede tomar");
        assert!(error.contains("no está el trabajo"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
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

#[cfg(test)]
mod tests_cli {
    use super::*;
    use std::process::Command;

    /// El resultado de una llamada al binario.
    struct Run {
        stdout: String,
        stderr: String,
        code: i32,
    }

    /// Las marcas que separan la salida de la CLI del ruido del runner.
    const OUT_START: &str = "<<<docs-cli-out";
    const OUT_END: &str = "docs-cli-out>>>";
    const ERR_START: &str = "<<<docs-cli-err";
    const ERR_END: &str = "docs-cli-err>>>";

    /// La entrada de la CLI dentro del binario de prueba.
    ///
    /// El binario que arma `cargo test` es este mismo código: con la variable
    /// puesta, corre los comandos y sale con su código, sin el runner de por
    /// medio. Así la prueba pega contra el código de hoy, no contra un binario
    /// viejo que quedó en `target/`.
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
        let code = run(&args);
        eprintln!("{ERR_END}");
        println!("{OUT_END}");
        std::process::exit(i32::from(code));
    }

    /// Corre `docs` con la base en un archivo temporal.
    fn docs(db: &str, args: &[&str]) -> Run {
        let output = Command::new(std::env::current_exe().expect("el test corre"))
            .args(["tests_cli::cli_entry", "--exact", "--nocapture"])
            .env("PRIM_DOCS_CLI", args.join("\n"))
            .env("PRIM_DOCS_DSN", db)
            .output()
            .expect("el binario corre");
        Run {
            stdout: between(&String::from_utf8_lossy(&output.stdout), OUT_START, OUT_END),
            stderr: between(&String::from_utf8_lossy(&output.stderr), ERR_START, ERR_END),
            code: output.status.code().unwrap_or(-1),
        }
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
}
