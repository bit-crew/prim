//! `docs` — los documentos: se ingieren, se versionan y se sirven.
//!
//! La base es SQLite local por defecto y Turso cuando hay core: el mismo
//! esquema, el mismo DSN.
//!
//! Contrato de salida: igual que el resto de las herramientas del harness.
//! Todo bien, código 0. Errores, código 1 con una línea `error: ` por problema.

mod db;
mod embed;
mod ingest;
mod jobs;
mod search;

use db::Store;
use ingest::Ingest;
use search::Filters;
use serde_json::Value;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
        Some("dsn") => command_dsn(),
        Some("-h") | Some("--help") | None => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: comando desconocido: {other}");
            print_usage();
            ExitCode::from(2)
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
fn command_ingest(args: &[String]) -> ExitCode {
    let Some(file) = args.first().cloned() else {
        eprintln!("error: falta el archivo");
        return ExitCode::from(2);
    };
    let Some(summary) = option(args, "--summary") else {
        eprintln!("error: falta --summary (el resumen lo calcula el agente)");
        return ExitCode::from(2);
    };
    let path = PathBuf::from(&file);
    if !path.is_file() {
        eprintln!("error: no existe: {file}");
        return ExitCode::FAILURE;
    }

    let content = match ingest::extract(&path) {
        Ok(content) => content,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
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
        received_at: option(args, "--received-at").unwrap_or_else(ingest::current_timestamp),
        source: option(args, "--source").unwrap_or_else(|| "archivo".into()),
        source_ref,
        language: option(args, "--language").unwrap_or_else(|| "es".into()),
        ingested_by: option(args, "--ingested-by").unwrap_or_else(|| "agent".into()),
    };

    let source = embed::source();
    let model = source.as_ref().map(|s| s.model()).unwrap_or_default();
    let embedding = match source
        .as_ref()
        .and_then(|s| embed::embed_with(s, &content, false))
    {
        Some(vector) => Value::Array(vector.into_iter().map(Value::from).collect()),
        None => {
            eprintln!("aviso: sin embeddings; el documento se guarda sin vector");
            embed::empty_vector()
        }
    };

    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    match ingest::store_document(&store, &ingest, &content, &embedding, &model) {
        Ok(ingest::Outcome::Stored { id, version }) => {
            println!("{id} v{version}");
            ExitCode::SUCCESS
        }
        Ok(ingest::Outcome::Duplicate { id, version }) => {
            println!("{id} v{version} (sin cambios)");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Extrae el texto de un documento y lo deja en la salida.
///
/// Es el paso previo: el agente lee el Markdown y escribe el resumen.
fn command_extract(args: &[String]) -> ExitCode {
    let Some(file) = args.first().cloned() else {
        eprintln!("error: falta el archivo");
        return ExitCode::from(2);
    };
    let path = PathBuf::from(&file);
    match ingest::extract(&path) {
        Ok(content) => {
            use std::io::Write;
            let _ = write!(std::io::stdout().lock(), "{content}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Trae un documento.
fn command_get(args: &[String]) -> ExitCode {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del documento");
        return ExitCode::from(2);
    };
    let field = option(args, "--field").unwrap_or_else(|| "summary".into());
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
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
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("error: no está el documento {id}");
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Busca documentos.
fn command_search(args: &[String]) -> ExitCode {
    let Some(query) = args.first().cloned() else {
        eprintln!("error: falta la consulta");
        return ExitCode::from(2);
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
            return ExitCode::FAILURE;
        }
    };
    let source = embed::source();
    let model = source.as_ref().map(|s| s.model()).unwrap_or_default();
    let embedding = source
        .as_ref()
        .and_then(|s| embed::embed_with(s, &query, true));
    match search::search(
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
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Lista los documentos vigentes.
fn command_list(args: &[String]) -> ExitCode {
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
            return ExitCode::FAILURE;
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
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Devuelve el documento como HTML con el theme.
fn command_render(args: &[String]) -> ExitCode {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del documento");
        return ExitCode::from(2);
    };
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let rows = match store.query(
        "SELECT title, content FROM documents WHERE id = ? AND vigente = 1 LIMIT 1",
        &[Value::from(id.clone())],
    ) {
        Ok(rows) => rows,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let Some(row) = rows.first() else {
        eprintln!("error: no está el documento {id}");
        return ExitCode::FAILURE;
    };
    let title = row[0].as_str().unwrap_or_default().to_string();
    let content = row[1].as_str().unwrap_or_default().to_string();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, _) = visual::theme::Theme::resolve(&cwd);
    print!(
        "{}",
        visual::doc::markdown_to_html(&content, &theme, &title)
    );
    ExitCode::SUCCESS
}

/// Rehace los vectores que no son del modelo actual.
///
/// Solo toca las filas cuyo vector es de otro modelo (o no hay): una llamada
/// por documento y se puede correr de nuevo.
fn command_reembed(_args: &[String]) -> ExitCode {
    let Some(source) = embed::source() else {
        eprintln!("error: no hay embeddings configurados (PRIM_EMBED_* o el modelo local)");
        return ExitCode::FAILURE;
    };
    let model = source.model();
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let rows = match store.query(
        "SELECT id, version, content FROM documents WHERE embedding_model <> ? OR embedding_model = ''",
        &[Value::from(model.clone())],
    ) {
        Ok(rows) => rows,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    if rows.is_empty() {
        println!("todos los vectores son del modelo {model}");
        return ExitCode::SUCCESS;
    }
    let mut done = 0;
    for row in rows {
        let id = row[0].as_str().unwrap_or_default().to_string();
        let version = row[1].as_i64().unwrap_or_default();
        let content = row[2].as_str().unwrap_or_default().to_string();
        let Some(vector) = embed::embed_with(&source, &content, false) else {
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
    ExitCode::SUCCESS
}

/// Delega una investigación al OAS y devuelve el id del trabajo.
///
/// El turno sigue: el pedido queda registrado y el OAS lo toma, lo resuelve y
/// lo cierra con el resumen. Quien lo pidió lo encuentra con `docs job <id>`.
fn command_investigar(args: &[String]) -> ExitCode {
    let Some(question) = args.first().cloned() else {
        eprintln!("error: falta la pregunta");
        return ExitCode::from(2);
    };
    let requested_by = option(args, "--por").unwrap_or_else(|| "desconocido".into());
    let channel = option(args, "--canal").unwrap_or_else(|| "mcp".into());
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    match jobs::create(&store, "investigar", &question, &requested_by, &channel) {
        Ok(id) => {
            println!("{id}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Los trabajos: los pendientes primero, y el filtro por estado si se pide.
fn command_jobs(args: &[String]) -> ExitCode {
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let status = option(args, "--status");
    match jobs::list(&store, status.as_deref(), limit) {
        Ok(list) => {
            for job in list {
                print_line(&format!(
                    "{}\t{}\t{}\t{}\t{}",
                    job.id, job.kind, job.status, job.created_at, job.question
                ));
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// El estado de un trabajo: y las tres acciones del ciclo de vida.
///
/// Tomar (`--take`), cerrar (`--close`) y fallar (`--fail`) son excluyentes:
/// un trabajo se toma una vez y se cierra una vez.
fn command_job(args: &[String]) -> ExitCode {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del trabajo");
        return ExitCode::from(2);
    };
    let store = match open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };

    let take = args.iter().any(|a| a == "--take");
    let close = args.iter().any(|a| a == "--close");
    let fail = args.iter().any(|a| a == "--fail");
    if [take, close, fail].iter().filter(|on| **on).count() > 1 {
        eprintln!("error: solo una acción por trabajo (--take, --close o --fail)");
        return ExitCode::from(2);
    }

    let outcome = if take {
        jobs::take(&store, &id).map(|()| "tomado".to_string())
    } else if close {
        match option(args, "--summary") {
            Some(summary) => jobs::close(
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
                return ExitCode::from(2);
            }
        }
    } else if fail {
        match option(args, "--reason") {
            Some(reason) => jobs::fail(&store, &id, &reason).map(|()| "fallo".to_string()),
            None => {
                eprintln!("error: fallar un trabajo necesita --reason (el motivo)");
                return ExitCode::from(2);
            }
        }
    } else {
        match jobs::get(&store, &id) {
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
                return ExitCode::SUCCESS;
            }
            Ok(None) => {
                eprintln!("error: no está el trabajo {id}");
                return ExitCode::FAILURE;
            }
            Err(message) => {
                eprintln!("error: {message}");
                return ExitCode::FAILURE;
            }
        }
    };

    match outcome {
        Ok(verb) => {
            println!("{id}: {verb}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Muestra dónde está la base.
fn command_dsn() -> ExitCode {
    println!("{}", dsn());
    ExitCode::SUCCESS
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
  docs dsn

La base: SQLite local por defecto, Turso con PRIM_DOCS_DSN. El destino
por defecto es ~/.local/share/prim/harness/docs.db."
    );
}
