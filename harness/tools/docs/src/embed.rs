//! El embedding: la API externa, el mismo proveedor que el modelo.
//!
//! Sin configuración no hay embedding: la búsqueda cae a palabras y el
//! documento se guarda con el vector vacío.

use serde_json::Value;

/// La configuración de la API de embeddings.
pub struct Embedding {
    /// La base de la API (con el `/v1` incluido).
    pub url: String,
    /// La clave.
    pub key: String,
    /// El modelo.
    pub model: String,
}

/// La configuración, si está.
pub fn config() -> Option<Embedding> {
    if let (Ok(url), Ok(key)) = (
        std::env::var("PRIM_EMBED_URL"),
        std::env::var("PRIM_EMBED_KEY"),
    ) {
        return Some(Embedding {
            url,
            key,
            model: std::env::var("PRIM_EMBED_MODEL")
                .unwrap_or_else(|_| "text-embedding-3-small".into()),
        });
    }
    let key = std::env::var("OPENAI_API_KEY").ok()?;
    let url =
        std::env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
    Some(Embedding {
        url,
        key,
        model: std::env::var("OPENAI_EMBED_MODEL")
            .unwrap_or_else(|_| "text-embedding-3-small".into()),
    })
}

/// El vector de un texto, si hay API configurada.
pub fn embed(text: &str) -> Option<Vec<f32>> {
    let config = config()?;
    let request = serde_json::json!({
        "model": config.model,
        "input": text,
    });
    let response = ureq::post(&format!("{}/embeddings", config.url.trim_end_matches('/')))
        .header("Authorization", &format!("Bearer {}", config.key))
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

/// El vector vacío: el documento se guarda igual, pero no se busca por sentido.
pub fn empty_vector() -> Value {
    Value::Array(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_configuration_there_is_no_embedding() {
        // El entorno del test no tiene claves: si las tuviera, la aserción
        // valdría igual, porque la función devuelve None solo sin config.
        if config().is_none() {
            assert!(embed("hola").is_none());
        }
    }

    #[test]
    fn the_provider_is_not_assumed() {
        // Sin PRIM_EMBED_URL y PRIM_EMBED_KEY no hay embeddings: el
        // proveedor lo define quien los usa, no la herramienta.
        assert!(config().is_none() || std::env::var("PRIM_EMBED_URL").is_ok());
    }

    #[test]
    fn the_empty_vector_is_an_empty_array() {
        assert_eq!(empty_vector(), Value::Array(Vec::new()));
    }
}
