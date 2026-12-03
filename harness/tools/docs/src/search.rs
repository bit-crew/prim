//! La búsqueda: filtros relacionales, similitud y palabras.
//!
//! Los filtros y la similitud van en la misma consulta: el vector vive en la
//! misma tabla que los metadatos.

use crate::db::Store;
use serde_json::Value;

/// Los filtros de una búsqueda.
#[derive(Debug, Default, Clone)]
pub struct Filters {
    /// `company` o `project`.
    pub scope: Option<String>,
    /// El proyecto.
    pub project: Option<String>,
    /// Por dónde llegó.
    pub source: Option<String>,
    /// Desde cuándo (inclusive).
    pub since: Option<String>,
    /// Hasta cuándo (inclusive).
    pub until: Option<String>,
}

/// Un resultado de la búsqueda.
#[derive(Debug, Clone)]
pub struct Hit {
    /// El id del documento.
    pub id: String,
    /// La versión.
    pub version: i64,
    /// El título.
    pub title: String,
    /// El resumen.
    pub summary: String,
    /// El puntaje.
    pub score: f64,
}

/// Busca documentos vigentes.
pub fn search(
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
pub fn terms_of(query: &str) -> Vec<String> {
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
pub fn cosine(a: &[f32], b: &[f32]) -> f64 {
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
pub fn keyword_score(terms: &[String], text: &str) -> f64 {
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

#[cfg(test)]
mod tests {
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
