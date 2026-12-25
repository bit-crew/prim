//! El conocimiento: los documentos que Prim ingiere, versiona, busca y sirve.
//!
//! El dominio vive acá y en ningún otro lugar: la ingesta (la extracción con
//! AnyDoc, el resumen y el `content_hash`), la versión (la tabla `documents`,
//! con `vigente` y `superseded_by`), la búsqueda (la similitud por embeddings
//! y la de palabras) y el render (el HTML con el theme).
//!
//! Dos motores quedan afuera, y el Core los invoca en vez de reimplementarlos:
//! el de embeddings (el binario `embed` o la API `PRIM_EMBED_URL`) y el
//! visual (el binario `visual`, que tiene el theme y el HTML).
//!
//! Las interfaces —el CLI `docs` y el MCP— llaman a este módulo: ninguna
//! reimplementa la lógica.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::store::{current_timestamp, file_hash, hash, unique, Store};
use super::tickets;

/// El ámbito transversal: el de la organización, sin proyecto.
pub const SCOPE_COMPANY: &str = "company";

// ---------------------------------------------------------------------------
// La ingesta: lo que llega con el documento.
// ---------------------------------------------------------------------------

/// Lo que llega con el documento.
///
/// El resumen lo escribe el agente, una vez: después sale de la base sin
/// tokens. El `source_ref` es lo que ata las versiones: el mismo mensaje con
/// otro archivo es una versión nueva del mismo documento.
#[derive(Debug, Clone)]
pub struct Ingesta {
    /// El archivo del que sale el contenido.
    pub archivo: String,
    /// El resumen: qué dice, en dos o tres frases.
    pub resumen: String,
    /// `company` (transversal) o `project`.
    pub scope: String,
    /// A qué proyecto pertenece.
    pub proyecto: String,
    /// El título.
    pub titulo: String,
    /// Quién lo mandó.
    pub emisor: String,
    /// Cuándo llegó.
    pub recibido: String,
    /// Por dónde llegó: `discord`, `email`, `archivo`, `web`.
    pub origen: String,
    /// La referencia de origen: el id del mensaje, la url o la ruta.
    pub referencia: String,
    /// El idioma del documento.
    pub idioma: String,
    /// Quién hizo la ingesta.
    pub ingesta_por: String,
}

impl Ingesta {
    /// La ingesta de un archivo: los valores por defecto del canon.
    ///
    /// El título sale del nombre del archivo, el ámbito es el transversal y
    /// la referencia de origen es la ruta: sin otra cosa, el documento es
    /// nuevo y es de la organización.
    pub fn nueva(archivo: &str, resumen: &str) -> Ingesta {
        let path = PathBuf::from(archivo);
        Ingesta {
            archivo: archivo.to_string(),
            resumen: resumen.to_string(),
            scope: SCOPE_COMPANY.to_string(),
            proyecto: SCOPE_COMPANY.to_string(),
            titulo: path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| archivo.to_string()),
            emisor: String::new(),
            recibido: current_timestamp(),
            origen: "archivo".to_string(),
            referencia: archivo.to_string(),
            idioma: "es".to_string(),
            ingesta_por: "agent".to_string(),
        }
    }
}

/// Lo que pasó al ingerir.
#[derive(Debug, Clone, PartialEq)]
pub enum Resultado {
    /// El documento se guardó como una versión nueva.
    Guardado {
        /// El id del documento.
        id: String,
        /// La versión guardada.
        version: i64,
    },
    /// El contenido era el mismo: no se creó una versión.
    Duplicado {
        /// El id del documento.
        id: String,
        /// La versión que ya estaba.
        version: i64,
    },
}

// ---------------------------------------------------------------------------
// El documento: el vigente y sus versiones.
// ---------------------------------------------------------------------------

/// Un documento del corpus.
#[derive(Debug, Clone)]
pub struct Documento {
    /// El id: la identidad entre versiones.
    pub id: String,
    /// La versión.
    pub version: i64,
    /// Si es la versión que aplica.
    pub vigente: bool,
    /// El ámbito: `company` o `project`.
    pub scope: String,
    /// El proyecto.
    pub proyecto: String,
    /// El título.
    pub titulo: String,
    /// El resumen: lo escribió el agente.
    pub resumen: String,
    /// El contenido: el Markdown, que es la fuente de verdad.
    pub contenido: String,
    /// El hash del contenido: el dedupe de las versiones.
    pub content_hash: String,
    /// Por dónde llegó.
    pub origen: String,
    /// La referencia de origen.
    pub referencia: String,
    /// Cuándo llegó.
    pub recibido: String,
    /// Cuándo se ingirió.
    pub ingesta_at: String,
    /// Quién hizo la ingesta.
    pub ingesta_por: String,
}

/// Un documento en la lista: lo mínimo para identificarlo.
#[derive(Debug, Clone)]
pub struct Resumen {
    /// El id.
    pub id: String,
    /// La versión.
    pub version: i64,
    /// El título.
    pub titulo: String,
    /// Cuándo llegó.
    pub recibido: String,
}

/// Un resultado de la búsqueda.
#[derive(Debug, Clone)]
pub struct Hit {
    /// El id del documento.
    pub id: String,
    /// La versión.
    pub version: i64,
    /// El título.
    pub titulo: String,
    /// El resumen.
    pub resumen: String,
    /// El puntaje.
    pub score: f64,
    /// El ámbito: `company` o `project`.
    pub scope: String,
    /// El proyecto.
    pub proyecto: String,
}

/// Los filtros de una búsqueda.
#[derive(Debug, Default, Clone)]
pub struct Filtros {
    /// `company` o `project`.
    pub scope: Option<String>,
    /// El proyecto.
    pub proyecto: Option<String>,
    /// Por dónde llegó.
    pub origen: Option<String>,
    /// Desde cuándo (inclusive).
    pub desde: Option<String>,
    /// Hasta cuándo (inclusive).
    pub hasta: Option<String>,
}

// ---------------------------------------------------------------------------
// La extracción y la guarda.
// ---------------------------------------------------------------------------

/// Extrae el Markdown del documento.
///
/// Un PDF escaneado no trae texto: AnyDoc lo dice (`NeedsOcr`) y el agente
/// tiene que leer las páginas con su modelo. Acá no se hace OCR.
pub fn extraer(path: &Path) -> Result<String, String> {
    crate::anydoc::to_markdown(path).map_err(|e| {
        let message = format!("{e:?}");
        if message.to_lowercase().contains("ocr") {
            format!(
                "{path:?} necesita OCR: pasale las páginas al agente (el harness no trae motor de OCR)"
            )
        } else {
            format!("no se pudo extraer {path:?}: {message}")
        }
    })
}

/// El id del documento: estable entre versiones.
pub fn id_de(referencia: &str) -> String {
    format!("doc-{}", &hash(referencia)[..12])
}

/// El tipo MIME, deducido de la extensión.
pub fn mime_de(archivo: &str) -> String {
    let extension = archivo.rsplit('.').next().unwrap_or("").to_lowercase();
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

/// Guarda el documento: deduplica, versiona y escribe la fila completa.
///
/// El `content_hash` es el dedupe: si el contenido vigente es el mismo, no se
/// crea una versión nueva. Si no, la versión que estaba vigente pasa a
/// histórica (`vigente = 0`, `superseded_by` con la nueva) y la nueva se
/// guarda.
pub async fn guardar(
    store: &Store,
    ingesta: &Ingesta,
    contenido: &str,
    embedding: &Value,
    modelo: &str,
) -> Result<Resultado, String> {
    let id = id_de(&ingesta.referencia);
    let content_hash = hash(contenido);
    let original_hash = file_hash(Path::new(&ingesta.archivo))?;

    if let Some((version, hash_vigente)) = version_vigente(store, &id).await? {
        if hash_vigente == content_hash {
            return Ok(Resultado::Duplicado { id, version });
        }
    }

    let version = ultima_version(store, &id).await? + 1;
    let now = current_timestamp();

    // La versión que estaba vigente pasa a histórica: va antes del insert, o
    // apagaría la versión nueva.
    store
        .execute(
            "UPDATE documents SET vigente = 0, superseded_by = ? WHERE id = ? AND vigente = 1",
            &[Value::from(version.to_string()), Value::from(id.clone())],
        )
        .await?;

    store.execute(
        "INSERT INTO documents (id, version, vigente, scope, project, title, sender, received_at, source, source_ref, url_original, mime, pages, language, content, summary, content_hash, embedding, embedding_model, superseded_by, ingested_at, ingested_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Value::from(id.clone()),
            Value::from(version),
            Value::from(1),
            Value::from(ingesta.scope.clone()),
            Value::from(ingesta.proyecto.clone()),
            Value::from(ingesta.titulo.clone()),
            Value::from(ingesta.emisor.clone()),
            Value::from(ingesta.recibido.clone()),
            Value::from(ingesta.origen.clone()),
            Value::from(ingesta.referencia.clone()),
            Value::from(format!("blob:sha256/{original_hash}")),
            Value::from(mime_de(&ingesta.archivo)),
            Value::from(0),
            Value::from(ingesta.idioma.clone()),
            Value::from(contenido),
            Value::from(ingesta.resumen.clone()),
            Value::from(content_hash),
            embedding.clone(),
            Value::from(modelo),
            Value::from(""),
            Value::from(now),
            Value::from(ingesta.ingesta_por.clone()),
        ],
    ).await?;

    Ok(Resultado::Guardado { id, version })
}

/// La versión vigente de un documento, si la hay.
async fn version_vigente(store: &Store, id: &str) -> Result<Option<(i64, String)>, String> {
    let rows = store
        .query(
            "SELECT version, content_hash FROM documents WHERE id = ? AND vigente = 1",
            &[Value::from(id)],
        )
        .await?;
    Ok(rows.first().map(|row| {
        (
            row[0].as_i64().unwrap_or_default(),
            row[1].as_str().unwrap_or_default().to_string(),
        )
    }))
}

/// La última versión de un documento.
async fn ultima_version(store: &Store, id: &str) -> Result<i64, String> {
    let rows = store
        .query(
            "SELECT MAX(version) FROM documents WHERE id = ?",
            &[Value::from(id)],
        )
        .await?;
    Ok(rows.first().and_then(|row| row[0].as_i64()).unwrap_or(0))
}

// ---------------------------------------------------------------------------
// La lectura: el documento, su versión y la lista.
// ---------------------------------------------------------------------------

/// Un campo de un documento: el vigente, o una versión.
///
/// El campo lo pide el cliente (`summary`, `content`, `title`): lo que se
/// devuelve es su valor, tal cual.
pub async fn campo(
    store: &Store,
    id: &str,
    version: Option<i64>,
    campo: &str,
) -> Result<Option<String>, String> {
    let sql = match version {
        Some(_) => format!(
            "SELECT {campo} FROM documents WHERE id = ? AND version = ? ORDER BY version DESC LIMIT 1"
        ),
        None => format!("SELECT {campo} FROM documents WHERE id = ? AND vigente = 1 LIMIT 1"),
    };
    let params = match version {
        Some(version) => vec![Value::from(id.to_string()), Value::from(version)],
        None => vec![Value::from(id.to_string())],
    };
    let rows = store.query(&sql, &params).await?;
    Ok(rows
        .first()
        .map(|row| row[0].as_str().unwrap_or_default().to_string()))
}

/// El documento: el vigente, o una versión.
pub async fn documento(
    store: &Store,
    id: &str,
    version: Option<i64>,
) -> Result<Option<Documento>, String> {
    let columnas = "id, version, vigente, scope, project, title, summary, content, content_hash, source, source_ref, received_at, ingested_at, ingested_by";
    let sql = match version {
        Some(_) => format!(
            "SELECT {columnas} FROM documents WHERE id = ? AND version = ? ORDER BY version DESC LIMIT 1"
        ),
        None => format!("SELECT {columnas} FROM documents WHERE id = ? AND vigente = 1 LIMIT 1"),
    };
    let params = match version {
        Some(version) => vec![Value::from(id.to_string()), Value::from(version)],
        None => vec![Value::from(id.to_string())],
    };
    let rows = store.query(&sql, &params).await?;
    Ok(rows.first().map(|row| Documento {
        id: row[0].as_str().unwrap_or_default().to_string(),
        version: row[1].as_i64().unwrap_or_default(),
        vigente: row[2].as_i64().unwrap_or_default() != 0,
        scope: row[3].as_str().unwrap_or_default().to_string(),
        proyecto: row[4].as_str().unwrap_or_default().to_string(),
        titulo: row[5].as_str().unwrap_or_default().to_string(),
        resumen: row[6].as_str().unwrap_or_default().to_string(),
        contenido: row[7].as_str().unwrap_or_default().to_string(),
        content_hash: row[8].as_str().unwrap_or_default().to_string(),
        origen: row[9].as_str().unwrap_or_default().to_string(),
        referencia: row[10].as_str().unwrap_or_default().to_string(),
        recibido: row[11].as_str().unwrap_or_default().to_string(),
        ingesta_at: row[12].as_str().unwrap_or_default().to_string(),
        ingesta_por: row[13].as_str().unwrap_or_default().to_string(),
    }))
}

/// Los documentos vigentes, de los más nuevos a los más viejos.
pub async fn listar(
    store: &Store,
    proyecto: Option<&str>,
    scope: Option<&str>,
    limite: usize,
) -> Result<Vec<Resumen>, String> {
    let mut clauses = vec!["vigente = 1".to_string()];
    let mut params: Vec<Value> = Vec::new();
    if let Some(proyecto) = proyecto {
        clauses.push("project = ?".to_string());
        params.push(Value::from(proyecto));
    }
    if let Some(scope) = scope {
        clauses.push("scope = ?".to_string());
        params.push(Value::from(scope));
    }
    let sql = format!(
        "SELECT id, version, title, received_at FROM documents WHERE {} ORDER BY received_at DESC LIMIT {limite}",
        clauses.join(" AND ")
    );
    let rows = store.query(&sql, &params).await?;
    Ok(rows
        .iter()
        .map(|row| Resumen {
            id: row[0].as_str().unwrap_or_default().to_string(),
            version: row[1].as_i64().unwrap_or_default(),
            titulo: row[2].as_str().unwrap_or_default().to_string(),
            recibido: row[3].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// La búsqueda: filtros relacionales, similitud y palabras.
// ---------------------------------------------------------------------------

/// Busca documentos vigentes.
///
/// La búsqueda tiene dos caminos: la similitud (el coseno del vector, si el
/// modelo del documento es el de la consulta) y las palabras (cuántas de las
/// palabras de la consulta aparecen en el texto). Con las dos, la similitud
/// pesa más; con una sola, esa.
pub async fn buscar(
    store: &Store,
    consulta: &str,
    filtros: &Filtros,
    limite: usize,
    embedding: Option<&[f32]>,
    modelo: &str,
) -> Result<Vec<Hit>, String> {
    let mut clauses = vec!["vigente = 1".to_string()];
    let mut params: Vec<Value> = Vec::new();
    if let Some(scope) = &filtros.scope {
        clauses.push("scope = ?".to_string());
        params.push(Value::from(scope.clone()));
    }
    if let Some(proyecto) = &filtros.proyecto {
        clauses.push("project = ?".to_string());
        params.push(Value::from(proyecto.clone()));
    }
    if let Some(origen) = &filtros.origen {
        clauses.push("source = ?".to_string());
        params.push(Value::from(origen.clone()));
    }
    if let Some(desde) = &filtros.desde {
        clauses.push("received_at >= ?".to_string());
        params.push(Value::from(desde.clone()));
    }
    if let Some(hasta) = &filtros.hasta {
        clauses.push("received_at <= ?".to_string());
        params.push(Value::from(hasta.clone()));
    }
    let sql = format!(
        "SELECT id, version, title, summary, content, embedding, embedding_model, scope, project FROM documents WHERE {}",
        clauses.join(" AND ")
    );
    let rows = store.query(&sql, &params).await?;

    let terms = terms_of(consulta);
    let mut hits: Vec<Hit> = Vec::new();
    for row in rows {
        let titulo = row[2].as_str().unwrap_or_default().to_string();
        let resumen = row[3].as_str().unwrap_or_default().to_string();
        let contenido = row[4].as_str().unwrap_or_default().to_string();
        // El vector solo cuenta si lo hizo el modelo actual: si el modelo
        // cambio, el documento se busca por palabras hasta que se rehagan.
        let mismo_modelo = row[6].as_str().unwrap_or_default() == modelo;
        let vector_documento = if mismo_modelo {
            vector_de(&row[5])
        } else {
            None
        };
        let semantico = match (embedding, vector_documento.as_ref()) {
            (Some(vector_consulta), Some(vector_documento)) => {
                cosine(vector_consulta, vector_documento)
            }
            _ => 0.0,
        };
        let palabras = keyword_score(&terms, &format!("{titulo} {resumen} {contenido}"));
        let score = if embedding.is_some() && vector_documento.is_some() {
            0.7 * semantico + 0.3 * palabras
        } else {
            palabras
        };
        if score <= 0.0 && !terms.is_empty() {
            continue;
        }
        hits.push(Hit {
            id: row[0].as_str().unwrap_or_default().to_string(),
            version: row[1].as_i64().unwrap_or_default(),
            titulo,
            resumen,
            score,
            scope: row[7].as_str().unwrap_or_default().to_string(),
            proyecto: row[8].as_str().unwrap_or_default().to_string(),
        });
    }
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits.truncate(limite);
    Ok(hits)
}

/// Las palabras de una consulta: las que tienen algo que decir.
fn terms_of(consulta: &str) -> Vec<String> {
    consulta
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|palabra| palabra.len() > 2)
        .map(|palabra| palabra.to_string())
        .collect()
}

/// El vector de una fila, si tiene.
fn vector_de(value: &Value) -> Option<Vec<f32>> {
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
fn keyword_score(terms: &[String], texto: &str) -> f64 {
    if terms.is_empty() {
        return 0.0;
    }
    let texto = texto.to_lowercase();
    let encontrados = terms
        .iter()
        .filter(|term| texto.contains(term.as_str()))
        .count();
    encontrados as f64 / terms.len() as f64
}

// ---------------------------------------------------------------------------
// El ámbito: qué puede ver quien llama.
// ---------------------------------------------------------------------------

/// Si quien llama puede ver el documento.
///
/// El OAS ve todo: es quien cura el conocimiento. Una persona ve lo
/// transversal y lo de los proyectos donde está. El agente de código ve
/// todo: es el que ejecuta los tickets de todos.
pub fn puede_ver(ctx: &tickets::Contexto, scope: &str, proyecto: &str) -> bool {
    match ctx.actor.role.as_str() {
        "oas" | "auto" | "cag" => true,
        "persona" => scope == SCOPE_COMPANY || ctx.en_proyecto(proyecto),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// El render: el HTML con el theme.
// ---------------------------------------------------------------------------

/// El render de un documento: el HTML con el theme.
///
/// El theme y el HTML los hace el motor visual: el Core no los reimplementa.
pub async fn renderizar(store: &Store, id: &str) -> Result<String, String> {
    renderizar_con(store, id, render_visual).await
}

/// El render con el motor que trae la interfaz.
///
/// La interfaz que tiene el motor visual embebido lo usa: el HTML es el
/// mismo y no depende de que el binario esté instalado.
pub async fn renderizar_con<F>(store: &Store, id: &str, render: F) -> Result<String, String>
where
    F: Fn(&str, &str) -> Result<String, String>,
{
    let Some(documento) = documento(store, id, None).await? else {
        return Err(format!("no está el documento {id}"));
    };
    render(&documento.contenido, &documento.titulo)
}

/// El HTML con el theme: el binario `visual`, que es quien tiene el theme.
///
/// El binario resuelve el theme desde el directorio de trabajo —el del
/// proyecto, o el de la empresa— y convierte el Markdown.
pub fn render_visual(contenido: &str, titulo: &str) -> Result<String, String> {
    let Some(binario) = binario_visual() else {
        return Err(
            "no se encontró el binario `visual` (el motor del theme): no se puede renderizar"
                .to_string(),
        );
    };
    let carpeta = std::env::temp_dir().join(format!("prim-render-{}", unique()));
    std::fs::create_dir_all(&carpeta)
        .map_err(|e| format!("no se pudo crear la carpeta del render: {e}"))?;
    let markdown = carpeta.join("documento.md");
    let html = carpeta.join("documento.html");
    std::fs::write(&markdown, contenido)
        .map_err(|e| format!("no se pudo escribir el documento del render: {e}"))?;
    let salida = Command::new(&binario)
        .arg("md")
        .arg(&markdown)
        .arg("-o")
        .arg(&html)
        .arg("--title")
        .arg(titulo)
        .output();
    let html = match salida {
        Ok(salida) if salida.status.success() => std::fs::read_to_string(&html).ok(),
        Ok(salida) => {
            let _ = std::fs::remove_dir_all(&carpeta);
            let error = String::from_utf8_lossy(&salida.stderr).trim().to_string();
            return Err(format!("no se pudo renderizar el documento: {error}"));
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&carpeta);
            return Err(format!("no se pudo correr el motor visual: {e}"));
        }
    };
    let _ = std::fs::remove_dir_all(&carpeta);
    html.ok_or_else(|| "no se pudo leer el HTML del render".to_string())
}

/// El binario del motor visual: el que está al lado del ejecutable, el PATH
/// o el del harness.
///
/// El que está al lado gana: el HTML tiene que salir del motor de la misma
/// versión que el que trae el binario. Después, el PATH y el directorio del
/// harness.
fn binario_visual() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(carpeta) = exe.parent() {
            let candidatos = [carpeta.join("visual"), carpeta.join("../visual")];
            for candidato in candidatos {
                if candidato.is_file() {
                    return Some(candidato);
                }
            }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidato = dir.join("visual");
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    let home = super::store::dirs_home()?;
    let candidato = home.join(".local/share/prim/harness/bin/visual");
    candidato.is_file().then_some(candidato)
}

// ---------------------------------------------------------------------------
// El embedding: el motor de afuera.
// ---------------------------------------------------------------------------

/// De dónde sale el embedding.
#[derive(Debug, Clone, PartialEq)]
pub enum Fuente {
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

impl Fuente {
    /// El sello del modelo: lo que se guarda con cada vector.
    pub fn model(&self) -> String {
        match self {
            Fuente::Api { model, .. } => model.clone(),
            Fuente::Local { model, .. } => model.clone(),
        }
    }
}

/// La fuente de embeddings, si hay alguna.
///
/// La API tiene prioridad (si está configurada). Si no, se busca el modelo
/// local: el binario `embed` en el PATH, al lado del ejecutable o en el
/// directorio del harness.
pub fn fuente() -> Option<Fuente> {
    if let (Ok(url), Ok(key)) = (
        std::env::var("PRIM_EMBED_URL"),
        std::env::var("PRIM_EMBED_KEY"),
    ) {
        let model = std::env::var("PRIM_EMBED_MODEL").ok()?;
        return Some(Fuente::Api { url, key, model });
    }
    let model = std::env::var("PRIM_EMBED_MODEL").ok()?;
    let path = binario_embed()?;
    Some(Fuente::Local { path, model })
}

/// El binario del modelo local.
fn binario_embed() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidato = dir.join("embed");
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(carpeta) = exe.parent() {
            let candidatos = [carpeta.join("embed"), carpeta.join("../embed")];
            for candidato in candidatos {
                if candidato.is_file() {
                    return Some(candidato);
                }
            }
        }
    }
    let home = super::store::dirs_home()?;
    let candidato = home.join(".local/share/prim/harness/bin/embed");
    candidato.is_file().then_some(candidato)
}

/// El vector de un texto con una fuente concreta.
///
/// `consulta` distingue una consulta de un documento: el embedder local lo
/// sabe (el flag `--query`), y la API lo recibe por el prefijo que se
/// configure.
pub async fn vector(fuente: &Fuente, texto: &str, consulta: bool) -> Option<Vec<f32>> {
    match fuente {
        Fuente::Api { url, key, model } => vector_api(url, key, model, texto, consulta).await,
        Fuente::Local { path, .. } => vector_local(path, texto, consulta),
    }
}

/// El vector contra una API compatible con `/embeddings`.
async fn vector_api(
    url: &str,
    key: &str,
    model: &str,
    texto: &str,
    consulta: bool,
) -> Option<Vec<f32>> {
    let prefix = if consulta {
        std::env::var("PRIM_EMBED_PREFIX_QUERY").unwrap_or_default()
    } else {
        std::env::var("PRIM_EMBED_PREFIX_DOCUMENT").unwrap_or_default()
    };
    let request = serde_json::json!({ "model": model, "input": format!("{prefix}{texto}") });
    // La peticion sale por el cliente del runtime: en el binario es `ureq`,
    // en el Worker es la Fetch API.
    let url = format!("{}/embeddings", url.trim_end_matches('/'));
    let respuesta = super::store::cliente()
        .pedir(super::store::PeticionHttp {
            metodo: "POST",
            url: &url,
            cabeceras: vec![("Authorization", format!("Bearer {key}"))],
            cuerpo: Some(&request),
        })
        .await
        .ok()?;
    if !(200..300).contains(&respuesta.estado) {
        return None;
    }
    let body: Value = serde_json::from_str(&respuesta.cuerpo).ok()?;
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
fn vector_local(binary: &Path, texto: &str, consulta: bool) -> Option<Vec<f32>> {
    let mut command = Command::new(binary);
    if consulta {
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
        let _ = stdin.write_all(texto.as_bytes());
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

/// El vector vacío: el documento se guarda igual, pero no se busca por
/// sentido.
pub fn vector_vacio() -> Value {
    Value::Array(Vec::new())
}

/// El vector, como el valor que se guarda en la base.
pub fn vector_como_valor(vector: &[f32]) -> Value {
    Value::Array(vector.iter().copied().map(Value::from).collect())
}

// ---------------------------------------------------------------------------
// Los vectores que no son del modelo actual.
// ---------------------------------------------------------------------------

/// Lo que pasó al rehacer los vectores.
#[derive(Debug, Default)]
pub struct Reembed {
    /// Cuántos vectores se rehícen.
    pub hechos: usize,
    /// Los que no se pudieron rehacer: el id, la versión y el motivo.
    pub fallidos: Vec<(String, i64, String)>,
}

/// Rehace los vectores que no son del modelo actual.
///
/// Solo toca las filas cuyo vector es de otro modelo (o no hay): una llamada
/// por documento y se puede correr de nuevo.
pub async fn reembed(store: &Store, fuente: &Fuente) -> Result<Reembed, String> {
    let modelo = fuente.model();
    let rows = store.query(
        "SELECT id, version, content FROM documents WHERE embedding_model <> ? OR embedding_model = ''",
        &[Value::from(modelo.clone())],
    ).await?;
    let mut resultado = Reembed::default();
    for row in rows {
        let id = row[0].as_str().unwrap_or_default().to_string();
        let version = row[1].as_i64().unwrap_or_default();
        let contenido = row[2].as_str().unwrap_or_default().to_string();
        let Some(vector) = vector(fuente, &contenido, false).await else {
            resultado.fallidos.push((id, version, String::new()));
            continue;
        };
        let value = vector_como_valor(&vector);
        if let Err(mensaje) = store.execute(
            "UPDATE documents SET embedding = ?, embedding_model = ? WHERE id = ? AND version = ?",
            &[
                value,
                Value::from(modelo.clone()),
                Value::from(id.clone()),
                Value::from(version),
            ],
        ).await {
            resultado.fallidos.push((id, version, mensaje));
            continue;
        }
        resultado.hechos += 1;
    }
    Ok(resultado)
}

// ---------------------------------------------------------------------------
// Las pruebas.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Una base nueva, con su carpeta: se borra cuando se cae.
    struct BaseTemporal {
        /// La base.
        store: Store,
        /// La carpeta donde vive.
        carpeta: PathBuf,
    }

    impl BaseTemporal {
        /// La base nueva, con el esquema listo.
        async fn nueva(nombre: &str) -> BaseTemporal {
            let carpeta =
                std::env::temp_dir().join(format!("prim-conocimiento-{nombre}-{}", unique()));
            std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
            let ruta = carpeta.join("docs.db");
            let store = Store::open(&ruta.to_string_lossy()).expect("no se pudo abrir la base");
            store.migrate().await.expect("no se pudo crear el esquema");
            BaseTemporal { store, carpeta }
        }
    }

    impl Drop for BaseTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.carpeta);
        }
    }

    /// Un archivo de texto, para la ingesta.
    fn archivo(base: &BaseTemporal, nombre: &str, contenido: &str) -> String {
        let ruta = base.carpeta.join(nombre);
        std::fs::write(&ruta, contenido).expect("no se pudo escribir el archivo");
        ruta.to_string_lossy().to_string()
    }

    /// La ingesta de un archivo, con sus valores por defecto.
    fn ingesta(archivo: &str) -> Ingesta {
        Ingesta::nueva(archivo, "el resumen")
    }

    #[test]
    fn el_id_es_estable_entre_versiones() {
        let id = id_de("mensaje-42");
        assert_eq!(id, id_de("mensaje-42"));
        assert_ne!(id, id_de("mensaje-43"));
        assert!(id.starts_with("doc-"));
    }

    #[test]
    fn el_mime_sale_de_la_extension() {
        assert_eq!(mime_de("a.pdf"), "application/pdf");
        assert_eq!(mime_de("a.md"), "text/markdown");
    }

    #[test]
    fn la_ingesta_trae_los_valores_por_defecto() {
        let ingesta = Ingesta::nueva("/tmp/informe.pdf", "el resumen");
        assert_eq!(ingesta.scope, SCOPE_COMPANY);
        assert_eq!(ingesta.proyecto, SCOPE_COMPANY);
        assert_eq!(ingesta.titulo, "informe");
        assert_eq!(ingesta.referencia, "/tmp/informe.pdf");
        assert_eq!(ingesta.idioma, "es");
        assert!(!ingesta.recibido.is_empty());
    }

    #[test]
    fn el_mismo_contenido_no_crea_una_version() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("duplicado").await;
            let ruta = archivo(&base, "nota.md", "el contenido");
            let ingesta = ingesta(&ruta);
            let primero = guardar(&base.store, &ingesta, "el contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            let segundo = guardar(&base.store, &ingesta, "el contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            assert_eq!(
                primero,
                Resultado::Guardado {
                    id: id_de(&ruta),
                    version: 1
                }
            );
            assert_eq!(
                segundo,
                Resultado::Duplicado {
                    id: id_de(&ruta),
                    version: 1
                }
            );
        })
    }

    #[test]
    fn un_contenido_nuevo_es_una_version_nueva() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("version").await;
            let ruta = archivo(&base, "nota.md", "el contenido");
            let ingesta = ingesta(&ruta);
            guardar(&base.store, &ingesta, "el contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            let segunda = guardar(&base.store, &ingesta, "otro contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            assert_eq!(
                segunda,
                Resultado::Guardado {
                    id: id_de(&ruta),
                    version: 2
                }
            );
            // Y la versión nueva es la vigente: la anterior quedó histórica.
            let documento = documento(&base.store, &id_de(&ruta), None)
                .await
                .expect("lee")
                .expect("está");
            assert!(documento.vigente);
            assert_eq!(documento.version, 2);
            assert_eq!(documento.contenido, "otro contenido");
        })
    }

    #[test]
    fn el_buscador_encuentra_por_palabras() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("busqueda").await;
            let ruta = archivo(&base, "nota.md", "la venta de la casa en 2026");
            let ingesta = ingesta(&ruta);
            guardar(
                &base.store,
                &ingesta,
                "la venta de la casa en 2026",
                &vector_vacio(),
                "",
            )
            .await
            .expect("guarda");
            let hits = buscar(&base.store, "venta casa", &Filtros::default(), 10, None, "")
                .await
                .expect("busca");
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].id, id_de(&ruta));
            assert!(hits[0].score > 0.0);
            // Una consulta que no matchea: nada.
            let hits = buscar(&base.store, "perro", &Filtros::default(), 10, None, "")
                .await
                .expect("busca");
            assert!(hits.is_empty());
        })
    }

    #[test]
    fn el_campo_de_un_documento_es_su_valor() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("campo").await;
            let ruta = archivo(&base, "nota.md", "el contenido");
            let ingesta = ingesta(&ruta);
            guardar(&base.store, &ingesta, "el contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            let resumen = campo(&base.store, &id_de(&ruta), None, "summary")
                .await
                .expect("lee");
            assert_eq!(resumen, Some("el resumen".to_string()));
            let contenido = campo(&base.store, &id_de(&ruta), Some(1), "content")
                .await
                .expect("lee");
            assert_eq!(contenido, Some("el contenido".to_string()));
            assert_eq!(
                campo(&base.store, "doc-nada", None, "summary")
                    .await
                    .expect("lee"),
                None
            );
        })
    }

    #[test]
    fn la_lista_solo_trae_los_vigentes() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("lista").await;
            let ruta = archivo(&base, "nota.md", "el contenido");
            let ingesta = ingesta(&ruta);
            guardar(&base.store, &ingesta, "el contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            guardar(&base.store, &ingesta, "otro contenido", &vector_vacio(), "")
                .await
                .expect("guarda");
            let lista = listar(&base.store, None, None, 20).await.expect("lista");
            assert_eq!(lista.len(), 1);
            assert_eq!(lista[0].version, 2);
        })
    }

    #[test]
    fn el_termino_son_las_palabras_que_dicen_algo() {
        let terms = terms_of("la venta de la casa en 2026");
        assert!(terms.contains(&"venta".to_string()));
        assert!(terms.contains(&"casa".to_string()));
        assert!(!terms.contains(&"la".to_string()));
    }

    #[test]
    fn el_coseno_de_un_vector_contigo_es_uno() {
        let vector = vec![0.5_f32, 0.5];
        assert!((cosine(&vector, &vector) - 1.0).abs() < 1e-6);
        let a = vec![1.0_f32, 0.0];
        let b = vec![0.0_f32, 1.0];
        assert!(cosine(&a, &b).abs() < 1e-6);
    }

    #[test]
    fn el_puntaje_de_palabras_cuenta_los_encuentros() {
        let terms = terms_of("venta casa");
        assert!((keyword_score(&terms, "la venta de la casa") - 1.0).abs() < 1e-6);
        assert!(keyword_score(&terms, "otra cosa") < 0.01);
    }

    #[test]
    fn el_vector_vacio_es_un_array_vacio() {
        assert_eq!(vector_vacio(), Value::Array(Vec::new()));
        assert_eq!(
            vector_como_valor(&[0.5, 1.0]),
            Value::Array(vec![Value::from(0.5), Value::from(1.0)])
        );
    }

    #[test]
    fn el_sello_de_la_fuente_es_el_modelo() {
        let fuente = Fuente::Local {
            path: PathBuf::from("/bin/embed"),
            model: "bge-small".to_string(),
        };
        assert_eq!(fuente.model(), "bge-small");
    }

    #[test]
    fn sin_configuracion_no_hay_embeddings() {
        crate::bloquear(async {
            if fuente().is_none() {
                assert!(vector(
                    &Fuente::Local {
                        path: PathBuf::from("/nope"),
                        model: "x".into(),
                    },
                    "hola",
                    false
                )
                .await
                .is_none());
            }
        })
    }
}
