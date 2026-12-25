//! La base: SQLite local o Turso, con el mismo esquema.
//!
//! El store es la puerta de escritura del dominio: lo usan los tickets, el
//! roster y la traza de peticiones. Es una abstracción mínima: un archivo
//! SQLite local por defecto, Turso por su API HTTP cuando el DSN lo dice.
//!
//! Los dos runtimes comparten el mismo codigo del dominio, y lo que cambia
//! entre ellos queda atras de una costura: el motor local (SQLite) solo existe
//! fuera del Worker, y el cliente HTTP es `ureq` en el binario y la Fetch API
//! del runtime en el modulo wasm.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};

use super::schema;

// ---------------------------------------------------------------------------
// El motor local: SQLite, solo fuera del Worker.
// ---------------------------------------------------------------------------

/// El motor local: un archivo SQLite.
///
/// En el Worker no hay SQLite, asi que el tipo es un marcador: el mismo
/// codigo del dominio compila en los dos runtimes, y `Store::open` rechaza
/// el DSN de un archivo local en el Worker.
#[cfg(not(target_arch = "wasm32"))]
pub type MotorLocal = rusqlite::Connection;

/// En el Worker no hay motor local: el unico camino es Turso.
#[cfg(target_arch = "wasm32")]
#[derive(Debug)]
pub struct MotorLocal;

// ---------------------------------------------------------------------------
// El cliente HTTP: la costura entre el binario y el Worker.
// ---------------------------------------------------------------------------

/// Una petición HTTP: lo que el cliente necesita saber.
///
/// El cuerpo va como JSON: es lo que habla Turso y lo que habla la API de
/// los embeddings.
#[derive(Debug, Clone)]
pub struct PeticionHttp<'a> {
    /// El método: `GET` o `POST`.
    pub metodo: &'a str,
    /// La URL.
    pub url: &'a str,
    /// Las cabeceras: la de autorización y las de la plataforma.
    pub cabeceras: Vec<(&'static str, String)>,
    /// El cuerpo: el JSON de la petición, si lo hay.
    pub cuerpo: Option<&'a Value>,
}

/// La respuesta de una petición HTTP.
///
/// El estado va aparte del cuerpo: un 404 no es un fallo del transporte, es
/// una respuesta, y el que la pidió decide qué hacer con ella.
#[derive(Debug, Clone)]
pub struct RespuestaHttp {
    /// El código de estado.
    pub estado: u16,
    /// El cuerpo, como texto.
    pub cuerpo: String,
}

/// El cliente HTTP del Store.
///
/// El Store habla con Turso por su API HTTP. El cliente esta detras de un
/// trait para que cada runtime use el suyo —`ureq` en el binario, la Fetch API
/// del Worker— sin que el dominio se entere de la diferencia.
///
/// La peticion es asincrona: el runtime del Worker no tiene I/O sincronico, y
/// el dominio no puede ser sincrono si ha de correr alla.
pub trait ClienteHttp {
    /// Hace la petición y devuelve la respuesta.
    ///
    /// Un estado que no es 2xx no es un error del transporte: la respuesta
    /// vuelve con su estado y su cuerpo, y el que la pidió decide.
    fn pedir<'a>(
        &'a self,
        peticion: PeticionHttp<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<RespuestaHttp, String>> + 'a>>;
}

/// El cliente HTTP del binario: `ureq`.
///
/// `ureq` es bloqueante: la peticion sale en un hilo aparte y el futuro
/// espera el resultado. El ejecutor no se queda esperando la red.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct ClienteUreq;

#[cfg(not(target_arch = "wasm32"))]
impl ClienteHttp for ClienteUreq {
    fn pedir<'a>(
        &'a self,
        peticion: PeticionHttp<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<RespuestaHttp, String>> + 'a>> {
        let metodo = peticion.metodo.to_string();
        let url = peticion.url.to_string();
        let cabeceras = peticion.cabeceras.clone();
        let cuerpo = peticion.cuerpo.cloned();
        Box::pin(async move {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let aviso = std::sync::Arc::new(std::sync::Mutex::new(None::<std::task::Waker>));
            let aviso_del_hilo = std::sync::Arc::clone(&aviso);
            std::thread::spawn(move || {
                let resultado = pedir_con_ureq(&metodo, &url, &cabeceras, cuerpo.as_ref());
                let _ = tx.send(resultado);
                // El que espera puede estar dormido: lo despertamos.
                if let Ok(mut slot) = aviso_del_hilo.lock() {
                    if let Some(despertador) = slot.take() {
                        despertador.wake();
                    }
                }
            });
            std::future::poll_fn(move |cx| {
                // El despertador se guarda antes de mirar la respuesta: si el
                // hilo termina entre las dos cosas, la señal no se pierde.
                *aviso.lock().expect("el candado del aviso") = Some(cx.waker().clone());
                match rx.try_recv() {
                    Ok(resultado) => std::task::Poll::Ready(resultado),
                    Err(std::sync::mpsc::TryRecvError::Empty) => std::task::Poll::Pending,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => std::task::Poll::Ready(
                        Err("la petición HTTP terminó sin respuesta".to_string()),
                    ),
                }
            })
            .await
        })
    }
}

/// La peticion con `ureq`: el transporte bloqueante del binario.
///
/// Un estado que no es 2xx no es un error: vuelve con su estado, y el que la
/// pidió decide.
#[cfg(not(target_arch = "wasm32"))]
fn pedir_con_ureq(
    metodo: &str,
    url: &str,
    cabeceras: &[(&'static str, String)],
    cuerpo: Option<&Value>,
) -> Result<RespuestaHttp, String> {
    let agente = agente();
    let respuesta = match metodo {
        "GET" => {
            let mut peticion = agente.get(url);
            for (nombre, valor) in cabeceras {
                peticion = peticion.header(*nombre, valor);
            }
            peticion.call()
        }
        "POST" => {
            let mut peticion = agente.post(url);
            for (nombre, valor) in cabeceras {
                peticion = peticion.header(*nombre, valor);
            }
            match cuerpo {
                Some(cuerpo) => peticion.send_json(cuerpo),
                None => peticion.send_empty(),
            }
        }
        otro => return Err(format!("método HTTP desconocido: {otro}")),
    };
    let respuesta = respuesta.map_err(|e| e.to_string())?;
    let estado = respuesta.status().as_u16();
    let cuerpo = respuesta
        .into_body()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    Ok(RespuestaHttp { estado, cuerpo })
}

/// El agente de `ureq`: uno solo, con los estados que no son errores.
#[cfg(not(target_arch = "wasm32"))]
fn agente() -> &'static ureq::Agent {
    static AGENTE: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENTE.get_or_init(|| {
        ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build(),
        )
    })
}

/// El cliente HTTP del Worker: la Fetch API del runtime.
///
/// La Fetch API es asincrona: la respuesta es una promesa, y el futuro la
/// espera.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Default)]
pub struct ClienteFetch;

#[cfg(target_arch = "wasm32")]
impl ClienteHttp for ClienteFetch {
    fn pedir<'a>(
        &'a self,
        peticion: PeticionHttp<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<RespuestaHttp, String>> + 'a>> {
        Box::pin(async move {
            let init = web_sys::RequestInit::new();
            init.set_method(peticion.metodo);
            init.set_headers(&cabeceras(&peticion.cabeceras, peticion.cuerpo.is_some())?);
            if let Some(cuerpo) = peticion.cuerpo {
                let texto = serde_json::to_string(cuerpo)
                    .map_err(|e| format!("no se pudo armar el cuerpo de la petición: {e}"))?;
                init.set_body(&JsValue::from_str(&texto));
            }
            let peticion = web_sys::Request::new_with_str_and_init(peticion.url, &init)
                .map_err(|e| format!("no se pudo armar la petición: {e:?}"))?;
            let respuesta = fetch(&peticion).await?;
            let estado = respuesta.status();
            let promesa = respuesta
                .text()
                .map_err(|e| format!("no se pudo leer la respuesta: {e:?}"))?;
            let promesa = js_sys::Promise::from(promesa);
            let cuerpo: String = wasm_bindgen_futures::JsFuture::from(promesa)
                .await
                .map_err(|e| format!("no se pudo leer la respuesta: {e:?}"))?
                .as_string()
                .ok_or("la respuesta no es texto".to_string())?;
            Ok(RespuestaHttp { estado, cuerpo })
        })
    }
}

/// Las cabeceras, como la espera la Fetch API.
#[cfg(target_arch = "wasm32")]
fn cabeceras(cabeceras: &[(&'static str, String)], con_cuerpo: bool) -> Result<JsValue, String> {
    let headers = web_sys::Headers::new().map_err(|e| format!("cabeceras: {e:?}"))?;
    for (nombre, valor) in cabeceras {
        headers
            .set(*nombre, valor)
            .map_err(|e| format!("cabeceras: {e:?}"))?;
    }
    if con_cuerpo {
        headers
            .set("Content-Type", "application/json")
            .map_err(|e| format!("cabeceras: {e:?}"))?;
    }
    Ok(JsValue::from(headers))
}

/// La llamada al `fetch` global del runtime.
#[cfg(target_arch = "wasm32")]
async fn fetch(peticion: &web_sys::Request) -> Result<web_sys::Response, String> {
    let global = js_sys::global();
    let funcion = js_sys::Reflect::get(&global, &JsValue::from_str("fetch"))
        .map_err(|e| format!("el runtime no expone fetch: {e:?}"))?;
    let funcion: js_sys::Function = funcion
        .dyn_into()
        .map_err(|_| "el fetch del runtime no es una función".to_string())?;
    let promesa = funcion
        .call1(&global, peticion.as_ref())
        .map_err(|e| format!("no se pudo llamar a fetch: {e:?}"))?;
    let promesa = js_sys::Promise::from(promesa);
    let valor: JsValue = wasm_bindgen_futures::JsFuture::from(promesa)
        .await
        .map_err(|e| format!("no se pudo hablar con Turso: {e:?}"))?;
    let respuesta: web_sys::Response = valor
        .dyn_into()
        .map_err(|_| "la respuesta del runtime no es una Response".to_string())?;
    Ok(respuesta)
}

/// El cliente HTTP del runtime: `ureq` en el binario, la Fetch API en el Worker.
///
/// Lo usa el Store, y también el dominio que habla con otra API por HTTP: la
/// de los embeddings y la de la plataforma de la memoria.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn cliente() -> &'static dyn ClienteHttp {
    &ClienteUreq
}

/// El cliente HTTP del runtime: `ureq` en el binario, la Fetch API en el Worker.
#[cfg(target_arch = "wasm32")]
pub(crate) fn cliente() -> &'static dyn ClienteHttp {
    &ClienteFetch
}

// ---------------------------------------------------------------------------
// La base: SQLite local o Turso, con el mismo esquema.
// ---------------------------------------------------------------------------

/// La base de los documentos.
pub enum Store {
    /// Un archivo SQLite local.
    Sqlite(MotorLocal),
    /// Turso, por su API HTTP.
    Turso {
        /// La base, sin el esquema `libsql://`.
        base: String,
        /// El token de autenticación.
        token: String,
    },
}

impl Store {
    /// Abre la base que dice el DSN.
    ///
    /// `libsql://` (o `https://`) es Turso; cualquier otra cosa es un archivo
    /// SQLite. El token de Turso sale de `PRIM_DOCS_TOKEN` o de
    /// `TURSO_AUTH_TOKEN`.
    pub fn open(dsn: &str) -> Result<Store, String> {
        if dsn.starts_with("libsql://") || dsn.starts_with("https://") {
            let base = dsn
                .trim_start_matches("libsql://")
                .trim_start_matches("https://")
                .trim_end_matches('/')
                .to_string();
            let token = std::env::var("PRIM_DOCS_TOKEN")
                .or_else(|_| std::env::var("TURSO_AUTH_TOKEN"))
                .map_err(|_| "falta el token de Turso (PRIM_DOCS_TOKEN)".to_string())?;
            return Ok(Store::Turso { base, token });
        }
        // El motor local es solo del binario: en el Worker el DSN tiene que
        // ser de Turso.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = dsn.trim_start_matches("file:");
            let connection = rusqlite::Connection::open(path)
                .map_err(|e| format!("no se pudo abrir {path}: {e}"))?;
            Ok(Store::Sqlite(connection))
        }
        #[cfg(target_arch = "wasm32")]
        {
            Err(format!(
                "en el Worker no hay SQLite: el DSN tiene que ser de Turso (libsql://), no {dsn}"
            ))
        }
    }

    /// Crea la tabla si no esta y agrega las columnas nuevas.
    pub async fn migrate(&self) -> Result<(), String> {
        schema::apply_schema(self).await
    }

    /// Corre una consulta y devuelve las filas.
    pub async fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>, String> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Store::Sqlite(connection) => {
                let mut statement = connection
                    .prepare(sql)
                    .map_err(|e| format!("consulta inválida: {e}"))?;
                let mut rows = statement
                    .query(rusqlite::params_from_iter(params.iter().map(to_sqlite)))
                    .map_err(|e| format!("no se pudo consultar: {e}"))?;
                let mut out = Vec::new();
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    let count = row.as_ref().column_count();
                    let mut values = Vec::with_capacity(count);
                    for index in 0..count {
                        values.push(from_sqlite(row.get_ref(index).map_err(|e| e.to_string())?));
                    }
                    out.push(values);
                }
                Ok(out)
            }
            #[cfg(target_arch = "wasm32")]
            Store::Sqlite(_) => Err(SIN_SQLITE.to_string()),
            Store::Turso { base, token } => turso_query(cliente(), base, token, sql, params).await,
        }
    }

    /// Corre una sentencia que no devuelve filas.
    pub async fn execute(&self, sql: &str, params: &[Value]) -> Result<(), String> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Store::Sqlite(connection) => connection
                .execute(
                    sql,
                    rusqlite::params_from_iter(params.iter().map(to_sqlite)),
                )
                .map(|_| ())
                .map_err(|e| format!("no se pudo escribir: {e}")),
            #[cfg(target_arch = "wasm32")]
            Store::Sqlite(_) => Err(SIN_SQLITE.to_string()),
            Store::Turso { base, token } => turso_query(cliente(), base, token, sql, params)
                .await
                .map(|_| ()),
        }
    }
}

/// Abre la base del DSN y deja el esquema listo.
pub async fn open() -> Result<Store, String> {
    let store = Store::open(&dsn())?;
    schema::apply_schema(&store).await?;
    Ok(store)
}

/// El mensaje del Worker cuando se le pide el motor local.
#[cfg(target_arch = "wasm32")]
const SIN_SQLITE: &str = "en el Worker no hay SQLite: el unico camino es Turso";

/// Una consulta contra Turso, por su API de pipeline.
///
/// El cliente HTTP va por parametro: asi el binario usa `ureq`, el Worker
/// usa la Fetch API, y el test usa el suyo.
pub async fn turso_query(
    cliente: &dyn ClienteHttp,
    base: &str,
    token: &str,
    sql: &str,
    params: &[Value],
) -> Result<Vec<Vec<Value>>, String> {
    let request = serde_json::json!({
        "baton": Value::Null,
        "requests": [
            {"type": "execute", "stmt": {"sql": sql, "args": params}},
            {"type": "close"}
        ]
    });
    let url = format!("https://{base}/v2/pipeline");
    let respuesta = cliente
        .pedir(PeticionHttp {
            metodo: "POST",
            url: &url,
            cabeceras: vec![("Authorization", format!("Bearer {token}"))],
            cuerpo: Some(&request),
        })
        .await
        .map_err(|e| format!("no se pudo hablar con Turso: {e}"))?;
    if !(200..300).contains(&respuesta.estado) {
        return Err(format!(
            "no se pudo hablar con Turso: http status: {}",
            respuesta.estado
        ));
    }
    let body: Value = serde_json::from_str(&respuesta.cuerpo)
        .map_err(|e| format!("respuesta inválida de Turso: {e}"))?;
    // Turso puede mandar el error de la sentencia arriba de todo.
    if let Some(error) = body.get("error") {
        let mensaje = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error desconocido");
        return Err(format!("no se pudo escribir: {mensaje}"));
    }
    let mut rows = Vec::new();
    for result in body
        .get("results")
        .and_then(Value::as_array)
        .ok_or("Turso no devolvió resultados")?
    {
        // Una sentencia que falla tiene que salir como error: si no, una
        // escritura rechazada por el motor parece una escritura hecha.
        if let Some(error) = result.get("error") {
            let mensaje = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("error desconocido");
            return Err(format!("no se pudo escribir: {mensaje}"));
        }
        let Some(payload) = result.get("response").and_then(|r| r.get("result")) else {
            continue;
        };
        let Some(items) = payload.get("rows").and_then(Value::as_array) else {
            continue;
        };
        for row in items {
            let valores = row.as_array().cloned().unwrap_or_default();
            rows.push(valores.iter().map(valor_de_celda).collect());
        }
    }
    Ok(rows)
}

/// El valor de una celda de Turso.
///
/// La API HTTP devuelve las celdas tipadas: `{"type": "text", "value": "x"}`.
/// El dominio las ve como valores planos: una celda nula es `null` y una de
/// texto es el texto.
fn valor_de_celda(celda: &Value) -> Value {
    if let Value::Object(campos) = celda {
        if campos.contains_key("type") {
            return campos.get("value").cloned().unwrap_or(Value::Null);
        }
    }
    celda.clone()
}

/// Un valor JSON para SQLite.
#[cfg(not(target_arch = "wasm32"))]
pub fn to_sqlite(value: &Value) -> rusqlite::types::Value {
    match value {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(i64::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => rusqlite::types::Value::Integer(i),
            None => rusqlite::types::Value::Real(n.as_f64().unwrap_or_default()),
        },
        Value::String(s) => rusqlite::types::Value::Text(s.clone()),
        other => rusqlite::types::Value::Text(other.to_string()),
    }
}

/// Un valor de SQLite para JSON.
#[cfg(not(target_arch = "wasm32"))]
pub fn from_sqlite(value: rusqlite::types::ValueRef<'_>) -> Value {
    match value {
        rusqlite::types::ValueRef::Null => Value::Null,
        rusqlite::types::ValueRef::Integer(i) => Value::from(i),
        rusqlite::types::ValueRef::Real(f) => Value::from(f),
        rusqlite::types::ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t)),
        rusqlite::types::ValueRef::Blob(b) => Value::from(b.to_vec()),
    }
}

// ---------------------------------------------------------------------------
// Los helpers: el DSN, las opciones y el tiempo.
// ---------------------------------------------------------------------------

/// El destino de la base: el DSN del entorno o el archivo local.
pub fn dsn() -> String {
    std::env::var("PRIM_DOCS_DSN").unwrap_or_else(|_| {
        let home = dirs_home().unwrap_or_else(|| PathBuf::from("."));
        home.join(".local/share/prim/harness/docs.db")
            .to_string_lossy()
            .to_string()
    })
}

/// Imprime una línea sin panicar si el pipe se cierra (`| head`).
pub fn print_line(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

/// El HOME del usuario.
pub fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// El valor de una opción (`--clave valor`).
pub fn option(args: &[String], key: &str) -> Option<String> {
    let index = args.iter().position(|a| a == key)?;
    args.get(index + 1).cloned()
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

/// El hash en hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// La fecha y hora de ahora, en ISO.
pub fn current_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    format!("{seconds}")
}

/// La hora de ahora, en ISO-8601 UTC con milisegundos.
///
/// Formato de longitud fija: el orden lexicografico es el orden del tiempo, y
/// dos trabajos del mismo milisegundo no se confunden.
pub fn timestamp() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    iso8601(millis)
}

/// Un instante en milisegundos, en ISO-8601 UTC (`2026-12-04T10:28:25.123Z`).
pub fn iso8601(millis: u64) -> String {
    let seconds = millis / 1000;
    let rest = (millis % 1000) as u32;
    let days = (seconds / 86_400) as i64;
    let within_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{rest:03}Z",
        within_day / 3600,
        (within_day % 3600) / 60,
        within_day % 60
    )
}

/// La fecha civil de un dia desde 1970-01-01.
///
/// El algoritmo de Howard Hinnant: primero los dias de la era, luego el dia
/// del ano, y el mes sale del dia del ano.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_part + 2) / 5 + 1) as u32;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Un sufijo que no se repite: los nanos del reloj.
pub fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;

    /// Lo que le pidieron al cliente: la url, las cabeceras y el cuerpo.
    type Llamada = (String, Vec<(String, String)>, Option<Value>);

    /// Un cliente HTTP de mentira: devuelve lo que el test quiere y deja
    /// registrado lo que le pidieron.
    struct ClienteFalso {
        /// Lo que contesta: el cuerpo de la respuesta.
        respuesta: Result<Value, String>,
        /// Lo que le pidieron: la url, las cabeceras y el cuerpo.
        llamadas: std::cell::RefCell<Vec<Llamada>>,
    }

    impl ClienteFalso {
        fn nuevo(respuesta: Result<Value, String>) -> ClienteFalso {
            ClienteFalso {
                respuesta,
                llamadas: std::cell::RefCell::new(Vec::new()),
            }
        }
    }

    impl ClienteHttp for ClienteFalso {
        fn pedir<'a>(
            &'a self,
            peticion: PeticionHttp<'a>,
        ) -> Pin<Box<dyn Future<Output = Result<RespuestaHttp, String>> + 'a>> {
            let cabeceras = peticion
                .cabeceras
                .iter()
                .map(|(nombre, valor)| (nombre.to_string(), valor.clone()))
                .collect();
            let cuerpo = peticion.cuerpo.cloned();
            let url = peticion.url.to_string();
            self.llamadas.borrow_mut().push((url, cabeceras, cuerpo));
            let respuesta = self.respuesta.clone();
            Box::pin(async move {
                match respuesta {
                    Ok(valor) => Ok(RespuestaHttp {
                        estado: 200,
                        cuerpo: valor.to_string(),
                    }),
                    Err(mensaje) => Err(mensaje),
                }
            })
        }
    }

    /// La consulta a Turso va al endpoint del pipeline, con el token y el
    /// pipeline de una sentencia.
    #[test]
    fn la_consulta_a_turso_via_al_pipeline_con_el_token() {
        let cliente = ClienteFalso::nuevo(Ok(serde_json::json!({
            "results": [{"response": {"result": {"rows": [[{"type": "text", "value": "Turso"}]]}}}]
        })));
        let filas = crate::bloquear(turso_query(
            &cliente,
            "db-org.turso.io",
            "secreto",
            "SELECT 1",
            &[Value::from("x")],
        ))
        .expect("consulta");
        let llamadas = cliente.llamadas.borrow();
        assert_eq!(llamadas.len(), 1);
        assert_eq!(llamadas[0].0, "https://db-org.turso.io/v2/pipeline");
        assert_eq!(llamadas[0].1[0].0, "Authorization");
        assert_eq!(llamadas[0].1[0].1, "Bearer secreto");
        let peticiones = llamadas[0].2.as_ref().expect("cuerpo")["requests"]
            .as_array()
            .expect("requests");
        assert_eq!(peticiones[0]["stmt"]["sql"], serde_json::json!("SELECT 1"));
        assert_eq!(peticiones[0]["stmt"]["args"][0], serde_json::json!("x"));
        // Las celdas tipadas de Turso salen como valores planos.
        assert_eq!(filas, vec![vec![Value::from("Turso")]]);
    }

    /// Una celda nula de Turso es `null`, no un objeto.
    #[test]
    fn la_celda_nula_de_turso_es_null() {
        let cliente = ClienteFalso::nuevo(Ok(serde_json::json!({
            "results": [{"response": {"result": {"rows": [[{"type": "null"}]]}}}]
        })));
        let filas = crate::bloquear(turso_query(
            &cliente,
            "db.turso.io",
            "secreto",
            "SELECT 1",
            &[],
        ))
        .expect("consulta");
        assert_eq!(filas, vec![vec![Value::Null]]);
    }

    /// Un error de Turso es un error: una escritura rechazada por el motor no
    /// puede parecer una escritura hecha.
    #[test]
    fn el_error_de_turso_es_un_error() {
        let cliente = ClienteFalso::nuevo(Ok(serde_json::json!({
            "error": {"message": "no such table: tickets"}
        })));
        let error = crate::bloquear(turso_query(
            &cliente,
            "db.turso.io",
            "secreto",
            "SELECT 1",
            &[],
        ))
        .expect_err("error");
        assert!(error.contains("no such table: tickets"), "{error}");
    }

    /// El error de la sentencia dentro del pipeline tambien es un error.
    #[test]
    fn el_error_de_la_sentencia_es_un_error() {
        let cliente = ClienteFalso::nuevo(Ok(serde_json::json!({
            "results": [{"error": {"message": "constraint failed"}}]
        })));
        let error = crate::bloquear(turso_query(
            &cliente,
            "db.turso.io",
            "secreto",
            "INSERT",
            &[],
        ))
        .expect_err("error");
        assert!(error.contains("constraint failed"), "{error}");
    }

    /// Un estado que no es 2xx es un error: la respuesta se rechaza con el
    /// estado que dio el servidor.
    #[test]
    fn un_estado_que_no_es_2xx_es_un_error() {
        let cliente = ClienteFalso::nuevo(Err("http status: 401".to_string()));
        let error = crate::bloquear(turso_query(
            &cliente,
            "db.turso.io",
            "secreto",
            "SELECT 1",
            &[],
        ))
        .expect_err("error");
        assert!(error.contains("no se pudo hablar con Turso"), "{error}");
    }

    /// Un DSN de Turso es Turso: el Store no lo confunde con un archivo.
    #[test]
    fn un_dsn_de_turso_es_turso() {
        std::env::set_var("PRIM_DOCS_TOKEN", "secreto");
        let store = Store::open("libsql://db-org.turso.io").expect("base");
        match store {
            Store::Turso { base, token } => {
                assert_eq!(base, "db-org.turso.io");
                assert_eq!(token, "secreto");
            }
            _ => panic!("un DSN de Turso tiene que ser Turso"),
        }
    }

    #[test]
    fn a_local_file_opens_as_sqlite() {
        let dir = std::env::temp_dir().join(format!("docs_db_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        crate::bloquear(store.migrate()).expect("esquema");
        let rows =
            crate::bloquear(store.query("SELECT COUNT(*) FROM documents", &[])).expect("consulta");
        assert_eq!(rows.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_base_without_the_model_column_is_migrated() {
        let dir = std::env::temp_dir().join(format!("docs_db_m_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("docs.db");
        {
            let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
            crate::bloquear(store.migrate()).expect("esquema");
            // Se simula una base vieja: sin la columna del modelo.
            crate::bloquear(store.execute("DROP TABLE documents", &[])).expect("drop");
            crate::bloquear(store.execute(
                "CREATE TABLE documents (id TEXT NOT NULL, version INTEGER NOT NULL, embedding TEXT NOT NULL)",
                &[],
            ))
            .expect("tabla vieja");
        }
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        crate::bloquear(store.migrate()).expect("migracion");
        let rows =
            crate::bloquear(store.query("SELECT embedding_model FROM documents LIMIT 1", &[]))
                .expect("consulta");
        assert!(rows.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn values_survive_the_round_trip() {
        let dir = std::env::temp_dir().join(format!("docs_db_v_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        crate::bloquear(store.migrate()).expect("esquema");
        crate::bloquear(store.execute(
            "INSERT INTO documents (id, version, vigente, scope, project, title, sender, received_at, source, source_ref, url_original, mime, pages, language, content, summary, content_hash, embedding, embedding_model, superseded_by, ingested_at, ingested_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                Value::from("a"),
                Value::from(1),
                Value::from(1),
                Value::from("company"),
                Value::from("company"),
                Value::from("Título"),
                Value::from("ana"),
                Value::from("2026-11-29"),
                Value::from("discord"),
                Value::from("m1"),
                Value::from("blob:sha"),
                Value::from("application/pdf"),
                Value::from(3),
                Value::from("es"),
                Value::from("contenido"),
                Value::from("resumen"),
                Value::from("hash"),
                Value::from("[]"),
                Value::from(""),
                Value::from(""),
                Value::from("2026-11-29"),
                Value::from("agent"),
            ],
        ))
        .expect("inserción");
        let rows = crate::bloquear(store.query(
            "SELECT title, pages FROM documents WHERE id = ?",
            &[Value::from("a")],
        ))
        .expect("consulta");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], Value::from("Título"));
        assert_eq!(rows[0][1], Value::from(3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_hash_is_stable() {
        assert_eq!(hash("hola"), hash("hola"));
        assert_ne!(hash("hola"), hash("chau"));
        assert_eq!(hash("hola").len(), 64);
    }

    #[test]
    fn la_hora_va_en_iso_y_ordena_por_tiempo() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso8601(1_000), "1970-01-01T00:00:01.000Z");
        // Un salto de dia, de mes y de año.
        assert_eq!(iso8601(86_400_000), "1970-01-02T00:00:00.000Z");
        assert_eq!(iso8601(1_767_225_600_000), "2026-01-01T00:00:00.000Z");
        // El formato tiene longitud fija: el orden del texto es el del tiempo.
        assert_eq!(iso8601(1).len(), iso8601(1_767_225_600_000).len());
        assert!(iso8601(1) < iso8601(2));
    }
}
