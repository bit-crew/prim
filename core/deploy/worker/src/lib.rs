//! El modulo wasm del Core: el adaptador de la plataforma del Worker.
//!
//! El Worker habla MCP con el mismo codigo que el binario (D9): el nucleo
//! del protocolo y del dominio esta en `prim-core`, y aca esta solo la
//! costura con el runtime —el `fetch` que entra, la respuesta que sale— y la
//! lectura de las variables de entorno del Worker.
//!
//! Las variables no salen del ambiente del proceso (en el Worker no hay): las
//! pasa el shim (`core/deploy/src/worker.js`), que las lee de los bindings.

use std::sync::OnceLock;

use prim_core::api::{mcp, skills};
use prim_core::domain::store::Store;
use wasm_bindgen::prelude::*;

/// El catalogo del canon: se arma una vez y se comparte.
fn catalogo() -> &'static skills::Catalogo {
    static CATALOGO: OnceLock<skills::Catalogo> = OnceLock::new();
    CATALOGO.get_or_init(skills::Catalogo::embebido)
}

/// La base del Core, con el DSN y el token que pasan los bindings.
///
/// El DSN tiene que ser de Turso: en el Worker no hay motor local.
fn base(dsn: &str, token: &str) -> Result<Store, String> {
    let dsn = dsn.trim();
    if dsn.is_empty() {
        return Err("falta el DSN de la base (PRIM_DOCS_DSN)".to_string());
    }
    let base = dsn
        .trim_start_matches("libsql://")
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .to_string();
    if token.trim().is_empty() {
        return Err("falta el token de la base (PRIM_DOCS_TOKEN)".to_string());
    }
    Ok(Store::Turso {
        base,
        token: token.trim().to_string(),
    })
}

/// Atiende una peticion MCP y devuelve la respuesta.
///
/// El shim la llama con el cuerpo de la peticion y con los bindings: lo que
/// sale es el cuerpo de la respuesta, en JSON.
#[wasm_bindgen]
pub fn mcp_responder(peticion: &str, dsn: &str, token: &str) -> String {
    let store = match base(dsn, token) {
        Ok(store) => store,
        Err(mensaje) => return error_json(&mensaje),
    };
    let peticion = match mcp::Peticion::desde_json(peticion) {
        Ok(peticion) => peticion,
        Err((codigo, mensaje)) => {
            return serde_json::json!({
                "jsonrpc": "2.0",
                "id": serde_json::Value::Null,
                "error": {"code": codigo, "message": mensaje},
            })
            .to_string();
        }
    };
    let respuesta = mcp::despachar(&store, catalogo(), &peticion);
    if !respuesta.hay_respuesta() {
        // Una notificacion no se responde: el shim contesta 202.
        return String::new();
    }
    respuesta.a_json().to_string()
}

/// El error de la peticion, en JSON: el shim lo devuelve como error HTTP.
fn error_json(mensaje: &str) -> String {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": serde_json::Value::Null,
        "error": {"code": mcp::ERROR_INTERNO, "message": mensaje},
    })
    .to_string()
}
