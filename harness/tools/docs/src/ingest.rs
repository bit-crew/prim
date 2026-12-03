//! La ingesta: extraer, deduplicar, versionar y guardar.
//!
//! Toda fila se llena completa. Lo único que cambia entre versiones es si
//! está vigente.

use crate::db::Store;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Lo que llega con el documento.
pub struct Ingest {
    /// El archivo a extraer.
    pub file: String,
    /// El resumen, que calcula el agente (una vez).
    pub summary: String,
    /// `company` (transversal) o `project`.
    pub scope: String,
    /// A qué proyecto pertenece.
    pub project: String,
    /// El título.
    pub title: String,
    /// Quién lo mandó.
    pub sender: String,
    /// Cuándo llegó.
    pub received_at: String,
    /// Por dónde llegó: `discord`, `email`, `archivo`, `web`.
    pub source: String,
    /// La referencia de origen: el id del mensaje, la url o la ruta.
    pub source_ref: String,
    /// El idioma del documento.
    pub language: String,
    /// Quién hizo la ingesta.
    pub ingested_by: String,
}

/// Lo que pasó al ingerir.
#[derive(Debug, PartialEq)]
pub enum Outcome {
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
pub fn extract(path: &Path) -> Result<String, String> {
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
pub fn hash(content: &str) -> String {
    hex(&Sha256::digest(content.as_bytes()))
}

/// El hash de un archivo: la clave del blob (content-addressed).
pub fn file_hash(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("no se pudo leer {path:?}: {e}"))?;
    Ok(hex(&Sha256::digest(&bytes)))
}

/// El id del documento: estable entre versiones.
pub fn document_id(source_ref: &str) -> String {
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
pub fn store_document(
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
pub fn current_timestamp() -> String {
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

#[cfg(test)]
mod tests {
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
