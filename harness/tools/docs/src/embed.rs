//! El embedding: un modelo local o una API, y el sello de con que se hizo.
//!
//! El vector de un documento se guarda con el modelo que lo produjo. Asi el
//! corpus sabe si sus vectores siguen siendo comparables: si el modelo cambia,
//! la busqueda deja de usar los vectores viejos (cae a palabras) y `docs
//! reembed` los rehace.

use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// De donde sale el embedding.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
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

impl Source {
    /// El sello del modelo: lo que se guarda con cada vector.
    pub fn model(&self) -> String {
        match self {
            Source::Api { model, .. } => model.clone(),
            Source::Local { model, .. } => model.clone(),
        }
    }
}

/// La fuente de embeddings, si hay alguna.
///
/// La API tiene prioridad (si esta configurada). Si no, se busca el modelo
/// local: el binario `embed` en el PATH o en el directorio del harness.
pub fn source() -> Option<Source> {
    if let (Ok(url), Ok(key)) = (
        std::env::var("PRIM_EMBED_URL"),
        std::env::var("PRIM_EMBED_KEY"),
    ) {
        let model = std::env::var("PRIM_EMBED_MODEL").ok()?;
        return Some(Source::Api { url, key, model });
    }
    let model = std::env::var("PRIM_EMBED_MODEL").ok()?;
    let path = find_local_embedder()?;
    Some(Source::Local { path, model })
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
pub fn embed_with(source: &Source, text: &str, query: bool) -> Option<Vec<f32>> {
    match source {
        Source::Api { url, key, model } => embed_api(url, key, model, text, query),
        Source::Local { path, .. } => embed_local(path, text, query),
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
fn embed_local(binary: &std::path::Path, text: &str, query: bool) -> Option<Vec<f32>> {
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
pub fn empty_vector() -> Value {
    Value::Array(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_configuration_there_is_no_embedding() {
        if source().is_none() {
            assert!(embed_with(
                &Source::Local {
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
        let source = Source::Local {
            path: PathBuf::from("/bin/embed"),
            model: "bge-small".to_string(),
        };
        assert_eq!(source.model(), "bge-small");
    }
}
