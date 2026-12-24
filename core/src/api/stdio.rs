//! El transporte local: JSON-RPC delimitado por líneas sobre stdin y stdout.
//!
//! stdout es solo para el JSON-RPC: los avisos van a stderr. El `initialize`
//! se avisa por stderr —el protocolo pide que stdout no lleve otra cosa que
//! el protocolo—, y lo mismo con cualquier otro mensaje.

use std::io::{BufRead, BufReader, Write};

use serde_json::Value;

use super::mcp;
use super::skills::Catalogo;
use crate::domain::store::Store;

/// Atiende el protocolo por la entrada y la salida estándar.
///
/// Cada línea es una petición; cada respuesta es una línea. Las
/// notificaciones —las peticiones sin `id`— se procesan y no se responden.
pub fn atender(store: &Store, catalogo: &Catalogo) -> Result<(), String> {
    let entrada = std::io::stdin();
    let mut lector = BufReader::new(entrada.lock());
    let mut linea = String::new();
    loop {
        linea.clear();
        let leidas = lector
            .read_line(&mut linea)
            .map_err(|e| format!("no se pudo leer la entrada: {e}"))?;
        if leidas == 0 {
            break;
        }
        let texto = linea.trim();
        if texto.is_empty() {
            continue;
        }
        let respuesta = match mcp::Peticion::desde_json(texto) {
            Ok(peticion) => {
                if peticion.method == "initialize" {
                    // El aviso va a stderr: stdout es solo del protocolo.
                    eprintln!(
                        "prim-mcp: initialize (protocolo {})",
                        mcp::VERSION_PROTOCOLO
                    );
                }
                mcp::despachar(store, catalogo, &peticion)
            }
            Err((codigo, mensaje)) => mcp::Respuesta::error(Value::Null, codigo, &mensaje),
        };
        if respuesta.hay_respuesta() {
            escribir(&respuesta)?;
        }
    }
    Ok(())
}

/// Escribe la respuesta: una línea de JSON, y nada más.
fn escribir(respuesta: &mcp::Respuesta) -> Result<(), String> {
    let texto = serde_json::to_string(&respuesta.a_json())
        .map_err(|e| format!("no se pudo serializar la respuesta: {e}"))?;
    let mut salida = std::io::stdout().lock();
    writeln!(salida, "{texto}").map_err(|e| format!("no se pudo escribir la respuesta: {e}"))?;
    salida
        .flush()
        .map_err(|e| format!("no se pudo escribir la respuesta: {e}"))
}
