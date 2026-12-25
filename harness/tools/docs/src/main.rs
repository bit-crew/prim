//! `docs` — los documentos: se ingieren, se versionan y se sirven.
//!
//! La base es SQLite local por defecto y Turso cuando hay core: el mismo
//! esquema, el mismo DSN.
//!
//! Contrato de salida: igual que el resto de las herramientas del harness.
//! Todo bien, código 0. Errores, código 1 con una línea `error: ` por problema.
//!
//! Este binario es un cliente del Core (`prim-core`): el dominio —la base,
//! los documentos, el roster, los tickets y la traza— vive en el Core, que es
//! el dueño de la lógica. Acá quedan los comandos y los trabajos.

use prim_core::domain::conocimiento;
use prim_core::domain::requests;
use prim_core::domain::roster;
use prim_core::domain::store::{dsn, hash, option, print_line, timestamp, unique, Store};
use prim_core::domain::tickets;
use serde_json::Value;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // El dominio es asíncrono —el Worker no tiene I/O síncrono— y el binario
    // local es secuencial: el executor mínimo lo sostiene.
    ExitCode::from(prim_core::bloquear(run(&args)))
}

/// Los comandos: el mismo flujo, con los argumentos ya separados.
async fn run(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        Some("ingest") => command_ingest(&args[1..]).await,
        Some("extract") => command_extract(&args[1..]),
        Some("get") => command_get(&args[1..]).await,
        Some("search") => command_search(&args[1..]).await,
        Some("list") => command_list(&args[1..]).await,
        Some("render") => command_render(&args[1..]).await,
        Some("reembed") => command_reembed(&args[1..]).await,
        Some("investigar") => command_investigar(&args[1..]).await,
        Some("jobs") => command_jobs(&args[1..]).await,
        Some("job") => command_job(&args[1..]).await,
        Some("ticket") => tickets::command_ticket(&args[1..]).await,
        Some("tickets") => tickets::command_tickets(&args[1..]).await,
        Some("person") => roster::command_person(&args[1..]).await,
        Some("project") => roster::command_project(&args[1..]).await,
        Some("team") => roster::command_team(&args[1..]).await,
        Some("requests") => requests::command_requests(&args[1..]).await,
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

/// Abre la base y deja el esquema listo.
///
/// Los esquemas los aplica el Core: el binario solo pide la base.
async fn open() -> Result<Store, String> {
    prim_core::domain::store::open().await
}

/// Ingiere un documento.
async fn command_ingest(args: &[String]) -> u8 {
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

    let content = match conocimiento::extraer(&path) {
        Ok(content) => content,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };

    // Lo que llega con el documento: los valores por defecto son los del
    // canon, y cada bandera los pisa.
    let mut ingest = conocimiento::Ingesta::nueva(&file, &summary);
    if let Some(scope) = option(args, "--scope") {
        ingest.scope = scope;
    }
    if let Some(project) = option(args, "--project") {
        ingest.proyecto = project;
    }
    if let Some(title) = option(args, "--title") {
        ingest.titulo = title;
    }
    if let Some(sender) = option(args, "--sender") {
        ingest.emisor = sender;
    }
    if let Some(received_at) = option(args, "--received-at") {
        ingest.recibido = received_at;
    }
    if let Some(source) = option(args, "--source") {
        ingest.origen = source;
    }
    if let Some(source_ref) = option(args, "--source-ref") {
        ingest.referencia = source_ref;
    }
    if let Some(language) = option(args, "--language") {
        ingest.idioma = language;
    }
    if let Some(ingested_by) = option(args, "--ingested-by") {
        ingest.ingesta_por = ingested_by;
    }

    let source = conocimiento::fuente();
    let model = source.as_ref().map(|s| s.model()).unwrap_or_default();
    let embedding = match source.as_ref() {
        Some(s) => match conocimiento::vector(s, &content, false).await {
            Some(vector) => conocimiento::vector_como_valor(&vector),
            None => {
                eprintln!("aviso: sin embeddings; el documento se guarda sin vector");
                conocimiento::vector_vacio()
            }
        },
        None => {
            eprintln!("aviso: sin embeddings; el documento se guarda sin vector");
            conocimiento::vector_vacio()
        }
    };

    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match conocimiento::guardar(&store, &ingest, &content, &embedding, &model).await {
        Ok(conocimiento::Resultado::Guardado { id, version }) => {
            println!("{id} v{version}");
            0
        }
        Ok(conocimiento::Resultado::Duplicado { id, version }) => {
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
    match conocimiento::extraer(&path) {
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
async fn command_get(args: &[String]) -> u8 {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del documento");
        return 2;
    };
    let field = option(args, "--field").unwrap_or_else(|| "summary".into());
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let version = option(args, "--version").map(|value| value.parse::<i64>().unwrap_or_default());
    match conocimiento::campo(&store, &id, version, &field).await {
        Ok(Some(value)) => {
            println!("{value}");
            0
        }
        Ok(None) => {
            eprintln!("error: no está el documento {id}");
            1
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Busca documentos.
async fn command_search(args: &[String]) -> u8 {
    let Some(query) = args.first().cloned() else {
        eprintln!("error: falta la consulta");
        return 2;
    };
    let filters = conocimiento::Filtros {
        scope: option(args, "--scope"),
        proyecto: option(args, "--project"),
        origen: option(args, "--source"),
        desde: option(args, "--since"),
        hasta: option(args, "--until"),
    };
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(10);
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let source = conocimiento::fuente();
    let model = source.as_ref().map(|s| s.model()).unwrap_or_default();
    let embedding = match source.as_ref() {
        Some(s) => conocimiento::vector(s, &query, true).await,
        None => None,
    };
    match conocimiento::buscar(
        &store,
        &query,
        &filters,
        limit,
        embedding.as_deref(),
        &model,
    )
    .await
    {
        Ok(hits) => {
            for hit in hits {
                print_line(&format!(
                    "{:.3}\t{}\tv{}\t{}\t{}",
                    hit.score, hit.id, hit.version, hit.titulo, hit.resumen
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
async fn command_list(args: &[String]) -> u8 {
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let project = option(args, "--project");
    let scope = option(args, "--scope");
    match conocimiento::listar(&store, project.as_deref(), scope.as_deref(), limit).await {
        Ok(lista) => {
            for documento in lista {
                print_line(&format!(
                    "{}\tv{}\t{}\t{}",
                    documento.id, documento.version, documento.recibido, documento.titulo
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
async fn command_render(args: &[String]) -> u8 {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del documento");
        return 2;
    };
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let html = match conocimiento::renderizar_con(&store, &id, |contenido, titulo| {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let (theme, _) = visual::theme::Theme::resolve(&cwd);
        Ok(visual::doc::markdown_to_html(contenido, &theme, titulo))
    })
    .await
    {
        Ok(html) => html,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    print!("{html}");
    0
}

/// Rehace los vectores que no son del modelo actual.
///
/// Solo toca las filas cuyo vector es de otro modelo (o no hay): una llamada
/// por documento y se puede correr de nuevo.
async fn command_reembed(_args: &[String]) -> u8 {
    let Some(source) = conocimiento::fuente() else {
        eprintln!("error: no hay embeddings configurados (PRIM_EMBED_* o el modelo local)");
        return 1;
    };
    let model = source.model();
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let reembed = match conocimiento::reembed(&store, &source).await {
        Ok(reembed) => reembed,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if reembed.hechos == 0 && reembed.fallidos.is_empty() {
        println!("todos los vectores son del modelo {model}");
        return 0;
    }
    for (id, version, motivo) in &reembed.fallidos {
        if motivo.is_empty() {
            eprintln!("error: no se pudo vectorizar {id} v{version} (continuo)");
        } else {
            eprintln!("error: {motivo}");
        }
    }
    println!("{} vectores rehechos con {model}", reembed.hechos);
    0
}

/// Delega una investigación al OAS y devuelve el id del trabajo.
///
/// El turno sigue: el pedido queda registrado y el OAS lo toma, lo resuelve y
/// lo cierra con el resumen. Quien lo pidió lo encuentra con `docs job <id>`.
async fn command_investigar(args: &[String]) -> u8 {
    let Some(question) = args.first().cloned() else {
        eprintln!("error: falta la pregunta");
        return 2;
    };
    let requested_by = option(args, "--por").unwrap_or_else(|| "desconocido".into());
    let channel = option(args, "--canal").unwrap_or_else(|| "mcp".into());
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match create(&store, "investigar", &question, &requested_by, &channel).await {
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
async fn command_jobs(args: &[String]) -> u8 {
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let store = match open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let status = option(args, "--status");
    match list(&store, status.as_deref(), limit).await {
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
async fn command_job(args: &[String]) -> u8 {
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del trabajo");
        return 2;
    };
    let store = match open().await {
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
        take(&store, &id).await.map(|()| "tomado".to_string())
    } else if do_close {
        match option(args, "--summary") {
            Some(summary) => close(
                &store,
                &id,
                &summary,
                &option(args, "--documents").unwrap_or_default(),
            )
            .await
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
            Some(reason) => fail(&store, &id, &reason)
                .await
                .map(|()| "fallo".to_string()),
            None => {
                eprintln!("error: fallar un trabajo necesita --reason (el motivo)");
                return 2;
            }
        }
    } else {
        match get(&store, &id).await {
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
async fn create(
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
    ).await?;
    Ok(id)
}

/// Los trabajos, del más viejo al más nuevo.
///
/// Con `status` se filtran; sin filtro salen todos.
async fn list(store: &Store, status: Option<&str>, limit: usize) -> Result<Vec<Job>, String> {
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
        .query(&sql, &params)
        .await?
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
async fn get(store: &Store, id: &str) -> Result<Option<Job>, String> {
    let rows = store.query(
        "SELECT id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at FROM jobs WHERE id = ?",
        &[Value::from(id)],
    ).await?;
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
async fn take(store: &Store, id: &str) -> Result<(), String> {
    let job = get(store, id)
        .await?
        .ok_or_else(|| format!("no está el trabajo {id}"))?;
    if job.status != PENDIENTE {
        return Err(format!(
            "el trabajo {id} no está pendiente (está {})",
            job.status
        ));
    }
    store
        .execute(
            "UPDATE jobs SET status = ? WHERE id = ?",
            &[Value::from(CORRIENDO), Value::from(id)],
        )
        .await?;
    Ok(())
}

/// El OAS cierra el trabajo: queda hecho, con su resumen y sus documentos.
///
/// Un trabajo ya cerrado no se vuelve a cerrar.
async fn close(store: &Store, id: &str, summary: &str, document_ids: &str) -> Result<(), String> {
    finish(store, id, HECHO, summary, document_ids).await
}

/// El trabajo no se pudo hacer: queda en fallo, con el motivo.
async fn fail(store: &Store, id: &str, reason: &str) -> Result<(), String> {
    finish(store, id, FALLO, reason, "").await
}

/// Cierra el trabajo con un estado final.
async fn finish(
    store: &Store,
    id: &str,
    status: &str,
    summary: &str,
    document_ids: &str,
) -> Result<(), String> {
    let job = get(store, id)
        .await?
        .ok_or_else(|| format!("no está el trabajo {id}"))?;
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
    ).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Las pruebas.
// ---------------------------------------------------------------------------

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
    async fn test_db(name: &str) -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("docs_jobs_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directorio");
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        store.migrate().await.expect("esquema");
        (store, dir)
    }

    /// Deja un trabajo en el estado inicial del escenario.
    async fn job_en(store: &Store, status: &str) -> String {
        let id = create(store, "investigar", "¿qué más?", "cag", "mcp")
            .await
            .expect("crea");
        if status == CORRIENDO {
            take(store, &id).await.expect("toma");
        }
        id
    }

    #[test]
    fn un_trabajo_nace_pendiente_con_quien_lo_pidio() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("nace").await;
            let id = create(&store, "investigar", "qué es X", "cag", "mcp")
                .await
                .expect("crea");
            let job = get(&store, &id).await.expect("lee").expect("existe");
            assert_eq!(job.status, PENDIENTE);
            assert_eq!(job.question, "qué es X");
            assert_eq!(job.requested_by, "cag");
            assert_eq!(job.channel, "mcp");
            assert_eq!(job.summary, "");
            assert_eq!(job.finished_at, "");
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn dos_pedidos_iguales_son_dos_trabajos() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("iguales").await;
            let uno = create(&store, "investigar", "qué es X", "cag", "mcp")
                .await
                .expect("crea");
            let otro = create(&store, "investigar", "qué es X", "cag", "mcp")
                .await
                .expect("crea");
            assert_ne!(uno, otro);
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn los_trabajos_se_listan_y_se_filtran_por_estado() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("lista").await;
            let pendiente = create(&store, "investigar", "a", "cag", "mcp")
                .await
                .expect("crea");
            let hecho = create(&store, "investigar", "b", "cag", "mcp")
                .await
                .expect("crea");
            close(&store, &hecho, "el resumen", "doc-1")
                .await
                .expect("cierra");
            let todos = list(&store, None, 10).await.expect("lista");
            assert_eq!(todos.len(), 2);
            let hechos = list(&store, Some(HECHO), 10).await.expect("lista");
            assert_eq!(hechos.len(), 1);
            assert_eq!(hechos[0].id, hecho);
            let pendientes = list(&store, Some(PENDIENTE), 10).await.expect("lista");
            assert_eq!(pendientes.len(), 1);
            assert_eq!(pendientes[0].id, pendiente);
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn el_ciclo_de_vida_cambia_el_estado_como_corresponde() {
        prim_core::bloquear(async {
            for (name, inicial, operacion, esperado) in CICLO {
                let (store, dir) = test_db(name).await;
                let id = job_en(&store, inicial).await;
                let resultado = match *operacion {
                    "tomar" => take(&store, &id).await,
                    "cerrar" => close(&store, &id, "el resumen", "doc-1").await,
                    _ => fail(&store, &id, "no se pudo").await,
                };
                assert!(resultado.is_ok(), "{name}: {resultado:?}");
                let job = get(&store, &id).await.expect("lee").expect("existe");
                assert_eq!(job.status, *esperado, "{name}");
                let _ = std::fs::remove_dir_all(&dir);
            }
        })
    }

    #[test]
    fn cerrar_deja_el_resumen_los_documentos_y_la_hora() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("cierra").await;
            let id = create(&store, "investigar", "a", "cag", "mcp")
                .await
                .expect("crea");
            take(&store, &id).await.expect("toma");
            close(&store, &id, "el resumen", "doc-1,doc-2")
                .await
                .expect("cierra");
            let job = get(&store, &id).await.expect("lee").expect("existe");
            assert_eq!(job.status, HECHO);
            assert_eq!(job.summary, "el resumen");
            assert_eq!(job.document_ids, "doc-1,doc-2");
            assert!(!job.finished_at.is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn fallar_deja_el_motivo() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("falla").await;
            let id = create(&store, "investigar", "a", "cag", "mcp")
                .await
                .expect("crea");
            fail(&store, &id, "no hay red").await.expect("falla");
            let job = get(&store, &id).await.expect("lee").expect("existe");
            assert_eq!(job.status, FALLO);
            assert_eq!(job.summary, "no hay red");
            assert!(!job.finished_at.is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn un_trabajo_cerrado_no_se_cierra_dos_veces() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("recierra").await;
            let id = create(&store, "investigar", "a", "cag", "mcp")
                .await
                .expect("crea");
            close(&store, &id, "el resumen", "").await.expect("cierra");
            let error = close(&store, &id, "otro resumen", "")
                .await
                .expect_err("no se puede");
            assert!(error.contains("ya está cerrado"), "{error}");
            let job = get(&store, &id).await.expect("lee").expect("existe");
            assert_eq!(job.summary, "el resumen");
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn un_trabajo_ya_tomado_no_se_toma_dos_veces() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("retoma").await;
            let id = create(&store, "investigar", "a", "cag", "mcp")
                .await
                .expect("crea");
            take(&store, &id).await.expect("toma");
            let error = take(&store, &id).await.expect_err("no se puede");
            assert!(error.contains("no está pendiente"), "{error}");
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    #[test]
    fn un_trabajo_que_no_existe_da_error() {
        prim_core::bloquear(async {
            let (store, dir) = test_db("fantasma").await;
            let error = get(&store, "job-nada").await.expect("lee");
            assert!(error.is_none());
            let error = take(&store, "job-nada")
                .await
                .expect_err("no se puede tomar");
            assert!(error.contains("no está el trabajo"), "{error}");
            let _ = std::fs::remove_dir_all(&dir);
        })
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
        let code = prim_core::bloquear(run(&args));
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

    /// Un documento que AnyDoc sabe leer: un CSV.
    fn documento(carpeta: &std::path::Path, contenido: &str) -> String {
        let ruta = carpeta.join("nota.csv");
        std::fs::write(&ruta, contenido).expect("no se pudo escribir el documento");
        ruta.to_string_lossy().to_string()
    }

    #[test]
    fn la_ingesta_devuelve_el_id_y_la_version() {
        let path = db("ingesta");
        let db = path.to_str().unwrap_or("docs.db");
        let carpeta = path.parent().unwrap_or(std::path::Path::new("."));
        let archivo = documento(carpeta, "titulo,texto\nNota,La venta de la casa\n");

        let run = docs(
            db,
            &[
                "ingest",
                &archivo,
                "--summary",
                "La venta de la casa.",
                "--source-ref",
                "mensaje-42",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
        let id = run.stdout.trim().to_string();
        assert!(id.starts_with("doc-"), "{id}");
        assert!(id.ends_with(" v1"), "{id}");

        // El mismo contenido: no se crea una versión.
        let run = docs(
            db,
            &[
                "ingest",
                &archivo,
                "--summary",
                "La venta de la casa.",
                "--source-ref",
                "mensaje-42",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            run.stdout.trim().ends_with(" v1 (sin cambios)"),
            "{}",
            run.stdout
        );

        // Otro contenido con la misma referencia: una versión nueva.
        let archivo = documento(carpeta, "titulo,texto\nNota,La venta del local\n");
        let run = docs(
            db,
            &[
                "ingest",
                &archivo,
                "--summary",
                "La venta del local.",
                "--source-ref",
                "mensaje-42",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(run.stdout.trim().ends_with(" v2"), "{}", run.stdout);
        let _ = std::fs::remove_dir_all(carpeta);
    }

    #[test]
    fn la_busqueda_devuelve_el_documento() {
        let path = db("busqueda");
        let db = path.to_str().unwrap_or("docs.db");
        let carpeta = path.parent().unwrap_or(std::path::Path::new("."));
        let archivo = documento(carpeta, "titulo,texto\nNota,La venta de la casa\n");
        let run = docs(
            db,
            &["ingest", &archivo, "--summary", "La venta de la casa."],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
        let id = run
            .stdout
            .trim()
            .split(' ')
            .next()
            .unwrap_or("")
            .to_string();

        // La línea: el puntaje, el id, la versión, el título y el resumen.
        let run = docs(db, &["search", "venta"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        let campos: Vec<&str> = run.stdout.trim().split('\t').collect();
        assert_eq!(campos.len(), 5, "{}", run.stdout);
        assert_eq!(campos[1], id, "{}", run.stdout);
        assert_eq!(campos[2], "v1", "{}", run.stdout);

        // Y el documento se trae con su resumen.
        let run = docs(db, &["get", &id]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stdout.trim(), "La venta de la casa.");

        // Uno que no está: error.
        let run = docs(db, &["get", "doc-nada"]);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr.contains("no está el documento doc-nada"),
            "{}",
            run.stderr
        );
        let _ = std::fs::remove_dir_all(carpeta);
    }

    #[test]
    fn el_render_devuelve_el_html_del_documento() {
        let path = db("render");
        let db = path.to_str().unwrap_or("docs.db");
        let carpeta = path.parent().unwrap_or(std::path::Path::new("."));
        let archivo = documento(carpeta, "titulo,texto\nNota,La venta de la casa\n");
        let run = docs(
            db,
            &["ingest", &archivo, "--summary", "La venta de la casa."],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
        let id = run
            .stdout
            .trim()
            .split(' ')
            .next()
            .unwrap_or("")
            .to_string();

        let run = docs(db, &["render", &id]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(run.stdout.contains("<html"), "{}", run.stdout);
        assert!(run.stdout.contains("La venta de la casa"), "{}", run.stdout);

        // Uno que no está: error.
        let run = docs(db, &["render", "doc-nada"]);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr.contains("no está el documento doc-nada"),
            "{}",
            run.stderr
        );
        let _ = std::fs::remove_dir_all(carpeta);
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

// ---------------------------------------------------------------------------
// La traza de peticiones: el comando desde el binario.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests_cli_requests {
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
        let code = prim_core::bloquear(crate::run(&args));
        eprintln!("{ERR_END}");
        println!("{OUT_END}");
        std::process::exit(i32::from(code));
    }

    /// Corre `docs` con la base en un archivo temporal.
    fn docs(db: &str, args: &[&str]) -> (String, String, i32) {
        let output = Command::new(std::env::current_exe().expect("el test corre"))
            .args(["tests_cli_requests::cli_entry", "--exact", "--nocapture"])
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
        let dir = std::env::temp_dir().join(format!(
            "docs_cli_req_{nombre}_{}",
            prim_core::domain::store::unique()
        ));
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
