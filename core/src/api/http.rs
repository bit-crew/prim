//! El transporte HTTP: HTTP/1.1 mínimo sobre `std::net`.
//!
//! Escucha solo en `127.0.0.1` y atiende `POST /mcp` con
//! `Content-Type: application/json`. El cuerpo va en `Content-Length` y la
//! respuesta es `application/json`. Nada más: ni TLS, ni proxy, ni HEAD.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use serde_json::{json, Value};

use super::mcp;
use super::skills::Catalogo;
use crate::domain::store::Store;

/// La ruta que atiende el servidor.
pub const RUTA: &str = "/mcp";

/// Escucha en el puerto dado: el socket, ya atado.
///
/// El puerto `0` deja que el sistema elija uno; el puerto real está en la
/// dirección del socket.
pub fn escuchar(puerto: u16) -> Result<TcpListener, String> {
    TcpListener::bind(("127.0.0.1", puerto))
        .map_err(|e| format!("no se pudo escuchar en 127.0.0.1:{puerto}: {e}"))
}

/// Atiende las peticiones del socket, hasta que se cierra.
pub fn atender(store: &Store, catalogo: &Catalogo, escucha: TcpListener) -> Result<(), String> {
    for flujo in escucha.incoming() {
        let mut flujo = flujo.map_err(|e| format!("no se pudo aceptar la conexión: {e}"))?;
        match leer_peticion(&mut flujo) {
            Ok(peticion) => {
                // El dispatcher es asíncrono: el servidor de prueba corre
                // una petición por vez y espera su respuesta.
                let respuesta = crate::bloquear(responder(store, catalogo, &peticion));
                flujo
                    .write_all(respuesta.as_bytes())
                    .map_err(|e| format!("no se pudo escribir la respuesta: {e}"))?;
                let _ = flujo.flush();
            }
            Err(mensaje) => {
                // La petición no se pudo leer: se contesta el error y se
                // cierra la conexión.
                let respuesta =
                    respuesta_http(400, "Bad Request", &json!({"error": mensaje}).to_string());
                let _ = flujo.write_all(respuesta.as_bytes());
                let _ = flujo.flush();
            }
        }
    }
    Ok(())
}

/// Una petición HTTP: lo que hace falta para atenderla.
#[derive(Debug, Clone, Default)]
struct PeticionHttp {
    /// El método: solo se atiende `POST`.
    metodo: String,
    /// La ruta: solo se atiende `/mcp`.
    ruta: String,
    /// El tipo de medio del cuerpo.
    content_type: String,
    /// El cuerpo.
    cuerpo: String,
}

/// Lee la petición: la cabeza, las cabeceras y el cuerpo.
fn leer_peticion(flujo: &mut TcpStream) -> Result<PeticionHttp, String> {
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 1024];
    // La cabeza termina en una línea vacía.
    let (cabeza, resto) = loop {
        let leidos = flujo
            .read(&mut chunk)
            .map_err(|e| format!("no se pudo leer la petición: {e}"))?;
        if leidos == 0 {
            return Err("la conexión se cerró antes de la petición".to_string());
        }
        buffer.extend_from_slice(&chunk[..leidos]);
        if let Some(pos) = buscar(&buffer, b"\r\n\r\n") {
            break (buffer[..pos].to_vec(), buffer[pos + 4..].to_vec());
        }
        if buffer.len() > 64 * 1024 {
            return Err("la petición es demasiado grande".to_string());
        }
    };

    let texto = String::from_utf8_lossy(&cabeza).to_string();
    let mut lineas = texto.split("\r\n");
    let primera = lineas.next().unwrap_or_default().to_string();
    let mut partes = primera.split_whitespace();
    let metodo = partes.next().unwrap_or_default().to_string();
    let ruta = partes.next().unwrap_or_default().to_string();

    let mut content_type = String::new();
    let mut content_length = 0usize;
    for linea in lineas {
        let Some((clave, valor)) = linea.split_once(':') else {
            continue;
        };
        match clave.trim().to_lowercase().as_str() {
            "content-type" => content_type = valor.trim().to_string(),
            "content-length" => content_length = valor.trim().parse().unwrap_or(0),
            _ => {}
        }
    }

    // El cuerpo: lo que ya llegó, y lo que falta.
    let mut cuerpo = resto;
    if cuerpo.len() > content_length {
        cuerpo.truncate(content_length);
    }
    if cuerpo.len() < content_length {
        let mut falta = vec![0u8; content_length - cuerpo.len()];
        flujo
            .read_exact(&mut falta)
            .map_err(|e| format!("no se pudo leer el cuerpo: {e}"))?;
        cuerpo.extend_from_slice(&falta);
    }

    Ok(PeticionHttp {
        metodo,
        ruta,
        content_type,
        cuerpo: String::from_utf8_lossy(&cuerpo).to_string(),
    })
}

/// La posición de un Needle en el haystack.
fn buscar(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|ventana| ventana == needle)
}

/// La respuesta HTTP a una petición.
async fn responder(store: &Store, catalogo: &Catalogo, peticion: &PeticionHttp) -> String {
    if peticion.ruta != RUTA {
        return respuesta_http(
            404,
            "Not Found",
            &json!({"error": format!("solo {RUTA}")}).to_string(),
        );
    }
    if !peticion.metodo.eq_ignore_ascii_case("POST") {
        return respuesta_http(
            405,
            "Method Not Allowed",
            &json!({"error": "solo POST"}).to_string(),
        );
    }
    if !peticion
        .content_type
        .to_lowercase()
        .starts_with("application/json")
    {
        return respuesta_http(
            415,
            "Unsupported Media Type",
            &json!({"error": "el cuerpo tiene que ser application/json"}).to_string(),
        );
    }
    match mcp::Peticion::desde_json(&peticion.cuerpo) {
        Ok(peticion) => {
            let respuesta = mcp::despachar(store, catalogo, &peticion, None).await;
            if !respuesta.hay_respuesta() {
                // Una notificación no se responde: se acusa recibo.
                return respuesta_http(202, "Accepted", "{}");
            }
            respuesta_http(200, "OK", &respuesta.a_json().to_string())
        }
        Err((codigo, mensaje)) => respuesta_http(
            200,
            "OK",
            &json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {"code": codigo, "message": mensaje},
            })
            .to_string(),
        ),
    }
}

/// La respuesta HTTP: la cabeza, la longitud y el cuerpo.
fn respuesta_http(codigo: u16, razon: &str, cuerpo: &str) -> String {
    format!(
        "HTTP/1.1 {codigo} {razon}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
        cuerpo.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::skills::Catalogo;

    /// Una base temporal, con su carpeta: se borra cuando se cae.
    struct BaseTemporal {
        /// La base.
        store: Store,
        /// La carpeta donde vive.
        carpeta: std::path::PathBuf,
    }

    impl BaseTemporal {
        /// La base nueva, con el esquema listo.
        async fn nueva(nombre: &str) -> BaseTemporal {
            let carpeta = std::env::temp_dir().join(format!(
                "prim-mcp-http-{nombre}-{}",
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

    /// Manda un POST y devuelve la respuesta cruda.
    fn post(puerto: u16, cuerpo: &str) -> String {
        let mut flujo = TcpStream::connect(("127.0.0.1", puerto)).expect("no se pudo conectar");
        let peticion = format!(
            "POST {RUTA} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{cuerpo}",
            cuerpo.len()
        );
        flujo
            .write_all(peticion.as_bytes())
            .expect("no se pudo escribir la petición");
        let mut respuesta = String::new();
        flujo
            .read_to_string(&mut respuesta)
            .expect("no se pudo leer la respuesta");
        respuesta
    }

    #[test]
    fn el_transporte_http_responde_un_post() {
        crate::bloquear(async {
            let _base = BaseTemporal::nueva("post").await;
            let catalogo = Catalogo::embebido();
            let escucha = escuchar(0).expect("no se pudo escuchar");
            let puerto = escucha.local_addr().expect("direccion").port();
            let path = std::env::temp_dir().join("docs_http_elicitation.db");
            let dsn = format!("file:{}", path.to_string_lossy());
            let catalogo_hilo = catalogo.clone();
            let servidor = std::thread::spawn(move || {
                let store = crate::domain::store::Store::open(&dsn).unwrap();
                let _ = atender(&store, &catalogo_hilo, escucha);
            });

            let respuesta = post(puerto, r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
            assert!(respuesta.starts_with("HTTP/1.1 200 OK"), "{respuesta}");
            assert!(
                respuesta.contains("Content-Type: application/json"),
                "{respuesta}"
            );
            assert!(respuesta.contains("\"jsonrpc\":\"2.0\""), "{respuesta}");
            assert!(respuesta.contains("\"id\":1"), "{respuesta}");
            // El Content-Length es el del cuerpo.
            let largo = respuesta
                .split("Content-Length: ")
                .nth(1)
                .and_then(|resto| resto.split("\r\n").next())
                .and_then(|valor| valor.trim().parse::<usize>().ok())
                .expect("el Content-Length");
            let cuerpo = respuesta.split("\r\n\r\n").nth(1).expect("el cuerpo");
            assert_eq!(largo, cuerpo.len());

            // Y una tools/call: la misma respuesta que por el núcleo.
            let respuesta = post(puerto, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
            assert!(respuesta.starts_with("HTTP/1.1 200 OK"), "{respuesta}");
            assert!(respuesta.contains("ticket.open"), "{respuesta}");
            drop(servidor);
        })
    }

    #[test]
    fn el_transporte_http_rechaza_lo_que_no_es_un_post() {
        crate::bloquear(async {
            let _base = BaseTemporal::nueva("rechazo").await;
            let catalogo = Catalogo::embebido();
            let escucha = escuchar(0).expect("no se pudo escuchar");
            let puerto = escucha.local_addr().expect("direccion").port();
            let path = std::env::temp_dir().join("docs_http_elicitation.db");
            let dsn = format!("file:{}", path.to_string_lossy());
            let catalogo_hilo = catalogo.clone();
            let servidor = std::thread::spawn(move || {
                let store = crate::domain::store::Store::open(&dsn).unwrap();
                let _ = atender(&store, &catalogo_hilo, escucha);
            });

            // Una ruta que no existe.
            let mut flujo = TcpStream::connect(("127.0.0.1", puerto)).expect("no se pudo conectar");
            let peticion = "GET /otra HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
            flujo
                .write_all(peticion.as_bytes())
                .expect("no se pudo escribir");
            let mut respuesta = String::new();
            let _ = flujo.read_to_string(&mut respuesta);
            assert!(respuesta.starts_with("HTTP/1.1 404"), "{respuesta}");

            // Un tipo de medio que no es el del protocolo.
            let mut flujo = TcpStream::connect(("127.0.0.1", puerto)).expect("no se pudo conectar");
            let cuerpo = "{}";
            let peticion = format!(
            "POST {RUTA} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{cuerpo}",
            cuerpo.len()
        );
            flujo
                .write_all(peticion.as_bytes())
                .expect("no se pudo escribir");
            let mut respuesta = String::new();
            let _ = flujo.read_to_string(&mut respuesta);
            assert!(respuesta.starts_with("HTTP/1.1 415"), "{respuesta}");
            drop(servidor);
        })
    }
}
