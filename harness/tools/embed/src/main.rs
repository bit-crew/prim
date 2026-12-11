//! `embed` — el embedder local: lee un texto y devuelve su vector.
//!
//! Corre un modelo ONNX en la máquina, sin red y sin servicio. El modelo y su
//! tokenizador los instala el harness en `~/.local/share/prim/harness/models/`.
//!
//! Contrato:
//! - El texto entra por stdin (o por `--file <ruta>`).
//! - Sale un array JSON de numeros: el vector.
//! - Con `--query` se aplica el prefijo de consulta del modelo (para buscar);
//!   sin el, es un documento.
//! - Codigo 0 con el vector en stdout, o 1 con una linea `error: ...` en
//!   stderr y nada en stdout.

use ort::session::Session;
use ort::value::Tensor;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

/// El prefijo de consulta del modelo (e5).
const QUERY_PREFIX: &str = "query: ";

/// El prefijo de documento del modelo (e5).
const PASSAGE_PREFIX: &str = "passage: ";

fn main() -> ExitCode {
    match run() {
        Ok(vector) => {
            println!("{}", serde_json::to_string(&vector).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Hace el trabajo: lee el texto, lo vectoriza y devuelve el vector.
fn run() -> Result<Vec<f32>, String> {
    let (query, file) = parse_args()?;
    let text = match file {
        Some(path) => std::fs::read_to_string(&path)
            .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?,
        None => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|e| format!("no se pudo leer la entrada estandar: {e}"))?;
            text
        }
    };
    embed(&text, query)
}

/// Vectoriza un texto con el modelo local.
fn embed(text: &str, query: bool) -> Result<Vec<f32>, String> {
    let dir = model_dir()?;
    let model = dir.join("model.onnx");
    let tokenizer_path = dir.join("tokenizer.json");
    if !model.is_file() {
        return Err(format!(
            "no esta el modelo en {} (lo instala el harness)",
            model.display()
        ));
    }

    let tokenizer = tokenizers::Tokenizer::from_file(&tokenizer_path)
        .map_err(|e| format!("no se pudo leer el tokenizador: {e}"))?;
    let prefixed = if query {
        format!("{QUERY_PREFIX}{text}")
    } else {
        format!("{PASSAGE_PREFIX}{text}")
    };
    let encoding = tokenizer
        .encode(prefixed, true)
        .map_err(|e| format!("no se pudo tokenizar: {e}"))?;
    // El modelo espera i64; el tokenizador entrega u32.
    let ids: Vec<i64> = encoding.get_ids().iter().map(|id| i64::from(*id)).collect();
    let mask: Vec<i64> = encoding
        .get_attention_mask()
        .iter()
        .map(|m| i64::from(*m))
        .collect();
    let types: Vec<i64> = encoding
        .get_type_ids()
        .iter()
        .map(|t| i64::from(*t))
        .collect();
    let length = ids.len() as i64;
    if length == 0 {
        return Err("el texto vacio no se vectoriza".to_string());
    }

    let environment = ort::init()
        .with_name("embed")
        .build()
        .map_err(|e| format!("no se pudo iniciar el runtime: {e}"))?;
    let mut session = Session::builder(&environment)
        .map_err(|e| format!("no se pudo crear la sesion: {e}"))?
        .commit_from_file(&model)
        .map_err(|e| format!("no se pudo abrir el modelo: {e}"))?;

    let input_ids =
        Tensor::from_array((vec![1i64, length], ids)).map_err(|e| format!("input_ids: {e}"))?;
    let attention_mask = Tensor::from_array((vec![1i64, length], mask))
        .map_err(|e| format!("attention_mask: {e}"))?;
    let token_type_ids = Tensor::from_array((vec![1i64, length], types))
        .map_err(|e| format!("token_type_ids: {e}"))?;

    let outputs = session
        .run(ort::inputs![
            "input_ids" => input_ids,
            "attention_mask" => attention_mask,
            "token_type_ids" => token_type_ids,
        ])
        .map_err(|e| format!("no se pudo correr el modelo: {e}"))?;

    let (shape, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("no se pudo leer la salida: {e}"))?;
    let vector =
        first_token(shape, data).ok_or("la salida del modelo no tiene la forma esperada")?;
    Ok(normalize(vector))
}

/// Los argumentos: si es una consulta y de donde sale el texto.
fn parse_args() -> Result<(bool, Option<PathBuf>), String> {
    let mut query = false;
    let mut file = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--query" => query = true,
            "--file" => {
                let path = args
                    .next()
                    .ok_or("--file necesita la ruta del archivo".to_string())?;
                file = Some(PathBuf::from(path));
            }
            "-h" | "--help" => {
                println!(
                    "embed — el embedder local.\n\nUso:\n  embed [--query] [--file <ruta>] < texto\n\n  --query   el texto es una consulta (lleva el prefijo del modelo)"
                );
                std::process::exit(0);
            }
            other => return Err(format!("argumento desconocido: {other}")),
        }
    }
    Ok((query, file))
}

/// Donde vive el modelo.
fn model_dir() -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("PRIM_EMBED_MODEL_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let home = std::env::var("HOME").map_err(|_| "no hay HOME".to_string())?;
    Ok(PathBuf::from(home).join(".local/share/prim/harness/models"))
}

/// El vector de la salida del modelo.
///
/// La salida es `[1, tokens, dim]`: se toma el primer token (el CLS), que es
/// el que usa e5. Si el modelo devolviera `[1, dim]`, se toma esa fila.
fn first_token(shape: &[i64], data: &[f32]) -> Option<Vec<f32>> {
    let dims = shape.len();
    let hidden = *shape.last()? as usize;
    match dims {
        3 => {
            let tokens = shape[1] as usize;
            if tokens == 0 {
                return None;
            }
            Some(data[..hidden.min(data.len())].to_vec())
        }
        2 => Some(data[..hidden.min(data.len())].to_vec()),
        _ => None,
    }
}

/// Normaliza el vector (longitud 1).
fn normalize(vector: Vec<f32>) -> Vec<f32> {
    let norm: f32 = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm == 0.0 {
        return vector;
    }
    vector.into_iter().map(|v| v / norm).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_prefix_is_only_for_queries() {
        assert!(QUERY_PREFIX.starts_with("query"));
        assert!(PASSAGE_PREFIX.starts_with("passage"));
    }

    #[test]
    fn takes_the_first_token_of_a_three_dimensional_output() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let vector = first_token(&[1, 2, 3], &data).expect("vector");
        assert_eq!(vector, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn takes_the_row_of_a_two_dimensional_output() {
        let data = vec![1.0, 2.0, 3.0, 4.0];
        let vector = first_token(&[1, 4], &data).expect("vector");
        assert_eq!(vector, vec![1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn an_unexpected_shape_is_none() {
        assert!(first_token(&[1], &[1.0]).is_none());
    }

    #[test]
    fn a_short_output_does_not_panic() {
        let vector = first_token(&[1, 2, 4], &[1.0, 2.0]).expect("vector");
        assert_eq!(vector, vec![1.0, 2.0]);
    }

    #[test]
    fn normalizes_to_length_one() {
        let vector = normalize(vec![3.0, 4.0]);
        assert!((vector[0] - 0.6).abs() < 1e-6);
        assert!((vector[1] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_zero_vector_does_not_divide_by_zero() {
        let vector = normalize(vec![0.0, 0.0]);
        assert_eq!(vector, vec![0.0, 0.0]);
    }
}
