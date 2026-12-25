//! El transporte local: JSON-RPC delimitado por líneas sobre stdin y stdout.
//!
//! stdout es solo para el JSON-RPC: los avisos van a stderr. El `initialize`
//! se avisa por stderr —el protocolo pide que stdout no lleve otra cosa que
//! el protocolo—, y lo mismo con cualquier otro mensaje.
//!
//! Es el transporte que sostiene el ida y vuelta de la elicitation: el
//! servidor escribe la pregunta al cliente y espera su respuesta, en el
//! mismo canal y en el orden del protocolo.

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
    let salida = std::io::stdout();
    let mut lector = BufReader::new(entrada.lock());
    let mut escritor = salida.lock();
    // El dispatcher es asíncrono y el bucle lee línea por línea: el binario
    // local no es el Worker, así que espera cada respuesta con el executor
    // mínimo.
    crate::bloquear(atender_con(&mut lector, &mut escritor, store, catalogo))
}

/// Atiende el protocolo con la entrada y la salida que se le pasan.
///
/// La entrada y la salida son parámetros para que el ida y vuelta se pueda
/// probar sin un proceso: lo que se lee y lo que se escribe.
async fn atender_con<R: BufRead, W: Write>(
    lector: &mut R,
    escritor: &mut W,
    store: &Store,
    catalogo: &Catalogo,
) -> Result<(), String> {
    let mut estado = mcp::Estado::nuevo();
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
        // La respuesta del cliente a una elicitation: no es una petición, es
        // la contestación a una pregunta que el Core ya hizo.
        if let Some(respuesta) = responder_elicitacion(&mut estado, store, texto, None).await {
            escribir(escritor, &respuesta)?;
            continue;
        }
        let peticion = match mcp::Peticion::desde_json(texto) {
            Ok(peticion) => peticion,
            Err((codigo, mensaje)) => {
                escribir(
                    escritor,
                    &mcp::Respuesta::error(Value::Null, codigo, &mensaje),
                )?;
                continue;
            }
        };
        if peticion.method == "initialize" {
            // El aviso va a stderr: stdout es solo del protocolo.
            eprintln!(
                "prim-mcp: initialize (protocolo {})",
                mcp::VERSION_PROTOCOLO
            );
        }
        match mcp::despachar_con_estado(&mut estado, store, catalogo, &peticion).await {
            mcp::Despliegue::Respuesta(respuesta) => {
                if respuesta.hay_respuesta() {
                    escribir(escritor, &respuesta)?;
                }
            }
            mcp::Despliegue::Pregunta(pregunta) => {
                // La pregunta al cliente: la petición de elicitation sale por
                // el mismo canal, y se espera su respuesta.
                escribir_peticion(escritor, &pregunta.peticion)?;
                if let Some(respuesta) =
                    esperar_elicitacion(lector, &mut estado, store, &pregunta).await
                {
                    escribir(escritor, &respuesta)?;
                }
            }
        }
    }
    Ok(())
}

/// La respuesta del cliente a una elicitation, si la línea lo es.
///
/// La respuesta trae el id de la pregunta a la que contesta: si no hay una
/// pregunta esperando ese id, la línea es otra cosa.
async fn responder_elicitacion(
    estado: &mut mcp::Estado,
    store: &Store,
    texto: &str,
    esperado: Option<&Value>,
) -> Option<mcp::Respuesta> {
    let valor: Value = serde_json::from_str(texto).ok()?;
    if valor.get("method").is_some() {
        // Es una petición del cliente, no una respuesta.
        return None;
    }
    let id = valor.get("id")?;
    if let Some(esperado) = esperado {
        if id != esperado {
            // Es la respuesta de otra pregunta: no es la de esta.
            return None;
        }
    }
    let resultado = valor.get("result").cloned().unwrap_or(Value::Null);
    mcp::responder_elicitacion(estado, store, id, &resultado).await
}

/// Espera la respuesta del cliente a la pregunta que se hizo.
///
/// Se leen líneas hasta que llega la respuesta con el id de la pregunta.
/// Las que no son —otra petición del cliente, una notificación— se pasan por
/// alto: el orden del protocolo las trae después.
async fn esperar_elicitacion<R: BufRead>(
    lector: &mut R,
    estado: &mut mcp::Estado,
    store: &Store,
    pregunta: &mcp::Pregunta,
) -> Option<mcp::Respuesta> {
    let mut linea = String::new();
    loop {
        linea.clear();
        let leidas = lector.read_line(&mut linea).ok()?;
        if leidas == 0 {
            // El cliente se fue: no hay respuesta y el ticket no se movió.
            return None;
        }
        let texto = linea.trim();
        if texto.is_empty() {
            continue;
        }
        if let Some(respuesta) =
            responder_elicitacion(estado, store, texto, pregunta.peticion.id.as_ref()).await
        {
            return Some(respuesta);
        }
    }
}

/// Escribe la respuesta: una línea de JSON, y nada más.
fn escribir(escritor: &mut impl Write, respuesta: &mcp::Respuesta) -> Result<(), String> {
    let texto = serde_json::to_string(&respuesta.a_json())
        .map_err(|e| format!("no se pudo serializar la respuesta: {e}"))?;
    writeln!(escritor, "{texto}").map_err(|e| format!("no se pudo escribir la respuesta: {e}"))?;
    escritor
        .flush()
        .map_err(|e| format!("no se pudo escribir la respuesta: {e}"))
}

/// Escribe la pregunta al cliente: la petición de elicitation.
///
/// Es una línea de JSON, como cualquier otra del protocolo: la petición va
/// del servidor al cliente y la respuesta vuelve por el mismo canal.
fn escribir_peticion(escritor: &mut impl Write, peticion: &mcp::Peticion) -> Result<(), String> {
    let texto = serde_json::to_string(&peticion.a_json())
        .map_err(|e| format!("no se pudo serializar la pregunta: {e}"))?;
    writeln!(escritor, "{texto}").map_err(|e| format!("no se pudo escribir la pregunta: {e}"))?;
    escritor
        .flush()
        .map_err(|e| format!("no se pudo escribir la pregunta: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::skills::Catalogo;
    use crate::domain::ticket_store;
    use serde_json::json;

    /// El contrato del ticket de prueba.
    const CONTRATO: &str = "# Agregar el comando de tickets\n\nCriterio: el comando existe.\n";

    /// Una base temporal, con su carpeta: se borra cuando se cae.
    struct BaseTemporal {
        /// La base.
        store: Store,
        /// La carpeta donde vive.
        carpeta: std::path::PathBuf,
    }

    impl BaseTemporal {
        /// La base nueva, con su esquema listo.
        fn nueva(nombre: &str) -> BaseTemporal {
            let carpeta = std::env::temp_dir().join(format!(
                "prim-mcp-stdio-{nombre}-{}",
                crate::domain::store::unique()
            ));
            std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
            let ruta = carpeta.join("docs.db");
            let store = Store::open(&ruta.to_string_lossy()).expect("no se pudo abrir la base");
            crate::bloquear(store.migrate()).expect("no se pudo crear el esquema");
            BaseTemporal { store, carpeta }
        }
    }

    impl Drop for BaseTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.carpeta);
        }
    }

    /// El roster mínimo: Ana es la PO del proyecto.
    async fn roster(store: &Store) {
        crate::bloquear(ticket_store::upsert_persona(
            store,
            "111",
            "Ana",
            "developer",
            Some("core"),
        ))
        .expect("no se pudo escribir la persona");
        crate::bloquear(ticket_store::upsert_proyecto(
            store,
            "alpha",
            "Alfa",
            Some("111"),
            None,
        ))
        .expect("no se pudo escribir el proyecto");
    }

    #[test]
    fn el_transporte_stdio_hace_el_ida_y_vuelta_de_la_aprobacion() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("aprobacion");
            let catalogo = Catalogo::embebido();
            roster(&base.store).await;
            let hash = crate::domain::store::hash(CONTRATO);

            // El cliente habla: declara la capacidad, abre el ticket, pide la
            // aprobación y contesta la pregunta.
            let entrada = [
                json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {
                        "_meta": {
                            mcp::CLAVE_CAPACIDADES_CLIENTE: {
                                "elicitation": {"mode": mcp::MODO_ELICITACION},
                                "session": {"identity": "111"},
                            }
                        }
                    }
                }),
                json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "tools/call",
                    "params": {
                        "name": "ticket.open",
                        "arguments": {
                            "title": "Agregar el comando de tickets",
                            "contract": CONTRATO,
                            "kind": "codigo",
                            "executor": "cag",
                            "project": "alpha",
                            "role": "developer",
                        }
                    }
                }),
                json!({
                    "jsonrpc": "2.0",
                    "id": 3,
                    "method": "tools/call",
                    "params": {
                        "name": "ticket.approve",
                        "arguments": {"id": "T-001"}
                    }
                }),
                json!({
                    "jsonrpc": "2.0",
                    "id": "elic-1",
                    "result": {
                        "action": "accept",
                        "content": {
                            "ticket_id": "T-001",
                            "contract_version": 1,
                            "contract_hash": hash,
                            "approved_by": "111",
                            "confirmed": true,
                        }
                    }
                }),
            ]
            .iter()
            .map(|linea| linea.to_string())
            .collect::<Vec<String>>()
            .join("\n");

            let mut lector = BufReader::new(entrada.as_bytes());
            let mut salida: Vec<u8> = Vec::new();
            crate::bloquear(atender_con(
                &mut lector,
                &mut salida,
                &base.store,
                &catalogo,
            ))
            .expect("atiende");

            let texto = String::from_utf8(salida).expect("utf8");
            let lineas: Vec<Value> = texto
                .lines()
                .map(|linea| serde_json::from_str(linea).expect("json"))
                .collect();
            assert_eq!(lineas.len(), 4, "{texto}");
            // La tercera línea es la pregunta al cliente.
            let pregunta = &lineas[2];
            assert_eq!(
                pregunta.get("method").and_then(Value::as_str),
                Some("elicitation/create")
            );
            assert_eq!(pregunta.get("id").and_then(Value::as_str), Some("elic-1"));
            // Y la cuarta es el resultado de la tool call, ya con el ticket
            // aprobado y la identidad de quien aprobó.
            let contenido = lineas[3].get("result").expect("el resultado");
            let estructurado = contenido.get("structuredContent").expect("el contenido");
            assert_eq!(
                estructurado.get("state").and_then(Value::as_str),
                Some("APPROVED")
            );
            assert_eq!(
                estructurado.get("approved_by").and_then(Value::as_str),
                Some("111")
            );
            // Y el ticket quedó aprobado, con el aprobador en el evento.
            let ticket = crate::bloquear(ticket_store::get(&base.store, "T-001"))
                .expect("lee")
                .expect("está");
            assert_eq!(ticket.state, "APPROVED");
            let eventos = crate::bloquear(ticket_store::eventos_de(&base.store, "ticket:T-001"))
                .expect("lee");
            let evento = eventos
                .iter()
                .find(|evento| evento.kind == "ticket_approved")
                .expect("el evento");
            assert_eq!(evento.actor_id, "111");
        })
    }
}
