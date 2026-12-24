//! El núcleo del protocolo MCP: los tipos, el manejador y las operaciones.
//!
//! Es puro: recibe una petición —el método y sus parámetros— y devuelve una
//! respuesta. No sabe de red, ni de entradas y salidas, ni de estado global:
//! el mismo manejador sirve al transporte por stdio, al HTTP local y al
//! Worker.
//!
//! Las operaciones no inventan reglas: llaman al dominio del Core —la
//! máquina de estados, los permisos, la política, el roster y la traza—.
//!
//! La versión del protocolo es la de la revisión `2026-07-28` de la
//! especificación del Model Context Protocol: es la que declara `server/discover`
//! y la extensión de skills (`io.modelcontextprotocol/skills`).

use serde_json::{json, Value};

use super::skills::{Catalogo, Skill};
use crate::domain::memoria;
use crate::domain::store::{hash, timestamp, Store};
use crate::domain::ticket_store;
use crate::domain::tickets;

/// La versión del protocolo que se implementa.
///
/// La revisión `2026-07-28` de la especificación del Model Context Protocol.
pub const VERSION_PROTOCOLO: &str = "2026-07-28";

/// La clave de la extensión de skills.
///
/// Skills over MCP: el servidor sirve las skills del OAS y el cliente las
/// puede leer.
pub const EXTENSION_SKILLS: &str = "io.modelcontextprotocol/skills";

/// Los errores del protocolo JSON-RPC 2.0.
pub const ERROR_SIN_JSON: i64 = -32700;
pub const ERROR_PETICION_INVALIDA: i64 = -32600;
pub const ERROR_METODO_DESCONOCIDO: i64 = -32601;
pub const ERROR_PARAMETROS_INVALIDOS: i64 = -32602;
pub const ERROR_INTERNO: i64 = -32603;

// ---------------------------------------------------------------------------
// Los tipos del protocolo.
// ---------------------------------------------------------------------------

/// Una petición JSON-RPC.
///
/// Sin `id` es una notificación: se procesa y no se responde.
#[derive(Debug, Clone)]
pub struct Peticion {
    /// El id de la petición: el que se devuelve en la respuesta.
    pub id: Option<Value>,
    /// El método: qué se pide.
    pub method: String,
    /// Los parámetros del método.
    pub params: Option<Value>,
}

impl Peticion {
    /// Lee la petición de un texto JSON.
    pub fn desde_json(texto: &str) -> Result<Peticion, (i64, String)> {
        let valor: Value = serde_json::from_str(texto)
            .map_err(|e| (ERROR_SIN_JSON, format!("JSON inválido: {e}")))?;
        Peticion::desde_valor(&valor)
    }

    /// Lee la petición de un valor JSON.
    pub fn desde_valor(valor: &Value) -> Result<Peticion, (i64, String)> {
        let objeto = valor.as_object().ok_or((
            ERROR_PETICION_INVALIDA,
            "la petición no es un objeto".to_string(),
        ))?;
        if objeto.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err((
                ERROR_PETICION_INVALIDA,
                "jsonrpc tiene que ser \"2.0\"".to_string(),
            ));
        }
        let method = objeto
            .get("method")
            .and_then(Value::as_str)
            .ok_or((ERROR_PETICION_INVALIDA, "falta el método".to_string()))?
            .to_string();
        let id = objeto.get("id").cloned().filter(|id| !id.is_null());
        let params = objeto.get("params").cloned();
        Ok(Peticion { id, method, params })
    }
}

/// El error de una respuesta JSON-RPC.
#[derive(Debug, Clone)]
pub struct Error {
    /// El código: los de JSON-RPC 2.0.
    pub codigo: i64,
    /// El mensaje: qué pasó.
    pub mensaje: String,
}

/// Una respuesta JSON-RPC.
///
/// O tiene resultado, o tiene error. Una notificación no tiene respuesta:
/// los dos campos quedan vacíos.
#[derive(Debug, Clone, Default)]
pub struct Respuesta {
    /// El id de la petición que se contesta.
    pub id: Option<Value>,
    /// El resultado del método.
    pub resultado: Option<Value>,
    /// El error, si lo hubo.
    pub error: Option<Error>,
}

impl Respuesta {
    /// Una respuesta con resultado.
    pub fn resultado(id: Value, valor: Value) -> Respuesta {
        Respuesta {
            id: Some(id),
            resultado: Some(valor),
            error: None,
        }
    }

    /// Una respuesta con error.
    pub fn error(id: Value, codigo: i64, mensaje: impl Into<String>) -> Respuesta {
        Respuesta {
            id: Some(id),
            resultado: None,
            error: Some(Error {
                codigo,
                mensaje: mensaje.into(),
            }),
        }
    }

    /// La respuesta vacía: la de una notificación, que no se contesta.
    pub fn notificacion() -> Respuesta {
        Respuesta::default()
    }

    /// Si hay algo que mandar de vuelta.
    pub fn hay_respuesta(&self) -> bool {
        self.id.is_some()
    }

    /// La respuesta, en JSON.
    pub fn a_json(&self) -> Value {
        let mut objeto = serde_json::Map::new();
        objeto.insert("jsonrpc".to_string(), Value::from("2.0"));
        if let Some(id) = &self.id {
            objeto.insert("id".to_string(), id.clone());
        }
        if let Some(resultado) = &self.resultado {
            objeto.insert("result".to_string(), resultado.clone());
        }
        if let Some(error) = &self.error {
            objeto.insert(
                "error".to_string(),
                json!({"code": error.codigo, "message": error.mensaje}),
            );
        }
        Value::Object(objeto)
    }
}

// ---------------------------------------------------------------------------
// El manejador.
// ---------------------------------------------------------------------------

/// El manejador: una petición entra, una respuesta sale.
///
/// Las notificaciones —las peticiones sin `id`— se procesan y no se
/// responden: el protocolo lo dice.
pub fn despachar(store: &Store, catalogo: &Catalogo, peticion: &Peticion) -> Respuesta {
    let Some(id) = peticion.id.clone() else {
        return Respuesta::notificacion();
    };
    match peticion.method.as_str() {
        "initialize" => initialize(id),
        "server/discover" => Respuesta::resultado(id, descubrir()),
        "ping" => Respuesta::resultado(id, json!({})),
        "tools/list" => Respuesta::resultado(id, json!({"tools": herramientas()})),
        "tools/call" => tools_call(store, id, peticion.params.as_ref()),
        "resources/list" => Respuesta::resultado(id, recursos(catalogo)),
        "resources/templates/list" => Respuesta::resultado(id, plantillas_de_recursos()),
        "resources/read" => resources_read(store, catalogo, id, peticion.params.as_ref()),
        "prompts/list" => Respuesta::resultado(id, prompts()),
        "prompts/get" => prompts_get(catalogo, id, peticion.params.as_ref()),
        "skills/list" => Respuesta::resultado(id, skills_list(catalogo)),
        "skills/get" => skills_get(catalogo, id, peticion.params.as_ref()),
        otro => Respuesta::error(
            id,
            ERROR_METODO_DESCONOCIDO,
            format!("método desconocido: {otro}"),
        ),
    }
}

/// El `initialize`: las capacidades del servidor.
///
/// La negociación es del cliente: si declara capacidades que el servidor no
/// tiene, se sigue igual —la spec lo permite—. El servidor contesta con lo
/// que tiene y con la version del protocolo que implementa.
fn initialize(id: Value) -> Respuesta {
    Respuesta::resultado(
        id,
        json!({
            "protocolVersion": VERSION_PROTOCOLO,
            "capabilities": capacidades(),
            "serverInfo": {
                "name": "prim-core",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": "El Core de Prim: los tickets, el roster y la política. Las operaciones son las del dominio; el MCP no decide, aplica.",
        }),
    )
}

/// El `server/discover`: que tiene el servidor y que versiones habla.
fn descubrir() -> Value {
    json!({
        "supportedVersions": [VERSION_PROTOCOLO],
        "capabilities": capacidades(),
    })
}

/// Las capacidades del servidor.
///
/// La extension de skills va **dentro** de las capacidades: la spec lo pide
/// asi (`server/discover` las anuncia en `capabilities.extensions`), y sin eso
/// ningun cliente descubre las skills.
fn capacidades() -> Value {
    json!({
        "resources": {"subscribe": false, "listChanged": false},
        "tools": {"listChanged": false},
        "prompts": {"listChanged": false},
        "extensions": extensiones(),
    })
}

/// Las extensiones que el servidor declara.
fn extensiones() -> Value {
    json!({
        EXTENSION_SKILLS: {"directoryRead": true},
    })
}

// ---------------------------------------------------------------------------
// Las tools.
// ---------------------------------------------------------------------------

/// El error de una tool: o son los argumentos, o es la regla del dominio.
enum ErrorDeTool {
    /// Los argumentos no sirven: es un error de protocolo.
    Parametros(String),
    /// La operación se rechazó: la regla del dominio lo dijo.
    Dominio(String),
}

/// El error de los argumentos: el protocolo lo responde con `-32602`.
fn param(mensaje: impl Into<String>) -> ErrorDeTool {
    ErrorDeTool::Parametros(mensaje.into())
}

/// El error del dominio: la respuesta lo dice con `isError`.
fn dominio(mensaje: impl Into<String>) -> ErrorDeTool {
    ErrorDeTool::Dominio(mensaje.into())
}

/// Una tool: su nombre, su descripción, su esquema y su handler.
struct Tool {
    /// El nombre: `ticket.open`.
    nombre: &'static str,
    /// La descripción: qué hace y cuándo.
    descripcion: &'static str,
    /// El esquema de la entrada.
    esquema: fn() -> Value,
    /// El handler: la entrada es lo que dice el llamador.
    handler: fn(&Store, &Value) -> Result<Value, ErrorDeTool>,
}

/// Las tools del servidor.
///
/// Pocas y bien disenadas: una por capacidad del OAS. Ninguna reimplementa el
/// dominio: lo llama.
fn herramientas() -> Vec<Value> {
    herramientas_nombradas()
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.nombre,
                "description": tool.descripcion,
                "inputSchema": (tool.esquema)(),
            })
        })
        .collect()
}

/// Las tools, con su handler.
fn herramientas_nombradas() -> Vec<Tool> {
    vec![
        Tool {
            nombre: "ticket.open",
            descripcion: "Abre un ticket en borrador: el contrato, su tipo, su ejecutor y su proyecto. Queda en DRAFT, con su primera versión y su huella.",
            esquema: esquema_de_abrir,
            handler: ticket_open,
        },
        Tool {
            nombre: "ticket.validate",
            descripcion: "Valida un contrato contra los criterios del estándar y dice qué le falta. Solo informa: no cambia nada.",
            esquema: esquema_de_validar,
            handler: ticket_validate,
        },
        Tool {
            nombre: "ticket.transition",
            descripcion: "Mueve un ticket a otro estado: el permiso, la máquina de estados y la política los aplica el Core.",
            esquema: esquema_de_transicion,
            handler: ticket_transition,
        },
        Tool {
            nombre: "ticket.comment",
            descripcion: "Comenta un ticket: el estado no se mueve y el contrato no se toca.",
            esquema: esquema_de_comentar,
            handler: ticket_comment,
        },
        Tool {
            nombre: "ticket.search",
            descripcion: "Lista los tickets, con los filtros del CLI: estado, proyecto, rol y responsable. Solo los que quien llama puede ver.",
            esquema: esquema_de_buscar,
            handler: ticket_search,
        },
        Tool {
            nombre: "people.resolve",
            descripcion: "Busca en el roster: una persona, un proyecto o un equipo, por nombre o por id.",
            esquema: esquema_de_resolver,
            handler: people_resolve,
        },
        Tool {
            nombre: "memory.remember",
            descripcion: "Guarda una memoria: una decisión, una convención, un historial o un traspaso. El ámbito lo decide la sesión —el compartido del proyecto o el privado del agente—, no el cliente. Devuelve el id.",
            esquema: esquema_de_recordar,
            handler: memory_remember,
        },
        Tool {
            nombre: "memory.recall",
            descripcion: "Busca en la memoria por texto y devuelve lo que matchea, con el motor que lo trajo. Solo lo que la sesión puede ver.",
            esquema: esquema_de_recuperar,
            handler: memory_recall,
        },
        Tool {
            nombre: "memory.list",
            descripcion: "Lista las memorias de un ámbito, de la más nueva a la más vieja. Sin ámbito: las de la sesión.",
            esquema: esquema_de_listar,
            handler: memory_list,
        },
        Tool {
            nombre: "memory.publish",
            descripcion: "Publica una memoria en el ámbito compartido del proyecto. La sube: cambia de ámbito, no se copia.",
            esquema: esquema_de_publicar,
            handler: memory_publish,
        },
        Tool {
            nombre: "memory.forget",
            descripcion: "Olvida una memoria: la saca de la base. Solo la propia o la que escribió quien llama.",
            esquema: esquema_de_olvidar,
            handler: memory_forget,
        },
    ]
}

/// El `tools/call`: la operación, con su resultado.
fn tools_call(store: &Store, id: Value, params: Option<&Value>) -> Respuesta {
    let Some(params) = params else {
        return Respuesta::error(id, ERROR_PARAMETROS_INVALIDOS, "faltan los parámetros");
    };
    let nombre = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(tool) = herramientas_nombradas()
        .into_iter()
        .find(|tool| tool.nombre == nombre)
    else {
        return Respuesta::error(
            id,
            ERROR_PARAMETROS_INVALIDOS,
            format!("tool desconocida: {nombre}"),
        );
    };
    let argumentos = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    match (tool.handler)(store, &argumentos) {
        Ok(valor) => Respuesta::resultado(
            id,
            json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&valor).unwrap_or_default(),
                }],
                "structuredContent": valor,
                "isError": false,
            }),
        ),
        Err(ErrorDeTool::Parametros(mensaje)) => {
            Respuesta::error(id, ERROR_PARAMETROS_INVALIDOS, mensaje)
        }
        Err(ErrorDeTool::Dominio(mensaje)) => Respuesta::resultado(
            id,
            json!({
                "content": [{"type": "text", "text": mensaje}],
                "isError": true,
            }),
        ),
    }
}

/// El actor de la llamada: el rol y la identidad que dice la sesión.
///
/// La identidad la porta la sesión —Discord, el IdP, la CLI local—, no el
/// agente: el Core aplica los permisos del actor que dice la sesión.
fn actor_de(args: &Value) -> Result<tickets::Actor, ErrorDeTool> {
    let rol = opcional(args, "actor").unwrap_or_else(|| "oas".to_string());
    if !tickets::ACTORES.contains(&rol.as_str()) {
        return Err(param(format!(
            "actor desconocido: {rol} (valores: {})",
            tickets::ACTORES.join(", ")
        )));
    }
    Ok(tickets::Actor {
        role: rol,
        id: opcional(args, "as"),
        work_role: None,
    })
}

/// Un argumento de texto, obligatorio.
fn requerido(args: &Value, clave: &str) -> Result<String, ErrorDeTool> {
    opcional(args, clave).ok_or_else(|| param(format!("falta el argumento «{clave}»")))
}

/// Un argumento de texto, opcional.
///
/// El valor no se toca: el contrato es su texto exacto, con sus espacios y
/// su salto de línea. Un valor vacío no está.
fn opcional(args: &Value, clave: &str) -> Option<String> {
    args.get(clave)
        .and_then(Value::as_str)
        .map(|valor| valor.to_string())
        .filter(|valor| !valor.trim().is_empty())
}

/// El esquema de `ticket.open`.
fn esquema_de_abrir() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string", "description": "qué se hace, concreto"},
            "contract": {"type": "string", "description": "el contrato: el markdown del ticket"},
            "project": {"type": "string", "description": "el proyecto donde vive el ticket"},
            "role": {"type": "string", "description": "el rol del trabajo: a quién se le ofrece"},
            "kind": {"type": "string", "enum": tickets::TIPOS, "description": "el tipo de trabajo"},
            "executor": {"type": "string", "enum": tickets::EJECUTORES, "description": "quién hace el trabajo"},
            "risk": {"type": "string", "enum": tickets::RIESGOS, "description": "el nivel de riesgo"},
            "origin": {"type": "string", "description": "de dónde salió: reunión, requerimiento, log"},
            "reversible": {"type": "string", "description": "si el trabajo es reversible"},
            "blocks": {"type": "string", "description": "el ticket que este destraba"},
            "note": {"type": "string", "description": "la nota del bloqueo, si lo hay"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "el id de Discord de quien llama"},
        },
        "required": ["title", "contract", "project", "role"],
    })
}

/// El esquema de `ticket.validate`.
fn esquema_de_validar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "contract": {"type": "string", "description": "el contrato: el markdown del ticket"},
        },
        "required": ["contract"],
    })
}

/// El esquema de `ticket.transition`.
fn esquema_de_transicion() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del ticket: T-001"},
            "to": {"type": "string", "enum": tickets::ESTADOS, "description": "el estado destino"},
            "note": {"type": "string", "description": "el motivo, si lo hay"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "el id de Discord de quien llama"},
        },
        "required": ["id", "to"],
    })
}

/// El esquema de `ticket.comment`.
fn esquema_de_comentar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del ticket: T-001"},
            "note": {"type": "string", "description": "el comentario"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "el id de Discord de quien llama"},
        },
        "required": ["id", "note"],
    })
}

/// El esquema de `ticket.search`.
fn esquema_de_buscar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "state": {"type": "string", "enum": tickets::ESTADOS, "description": "el estado"},
            "project": {"type": "string", "description": "el proyecto"},
            "role": {"type": "string", "description": "el rol del trabajo"},
            "assignee": {"type": "string", "description": "el responsable: el id de Discord"},
            "executor": {"type": "string", "enum": tickets::EJECUTORES, "description": "el ejecutor"},
            "limit": {"type": "integer", "description": "cuántos tickets, como mucho"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "el id de Discord de quien llama"},
        },
    })
}

/// El esquema de `people.resolve`.
fn esquema_de_resolver() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "el nombre o el id que se busca"},
        },
        "required": ["query"],
    })
}

/// El esquema de `memory.remember`.
fn esquema_de_recordar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "scope": {"type": "string", "description": "el ámbito: «project:<id>» compartido o «agent:<id>» privado; si no se dice, el privado de la sesión"},
            "kind": {"type": "string", "enum": memoria::KINDS, "description": "el tipo de memoria"},
            "title": {"type": "string", "description": "de qué se trata, en una línea"},
            "content": {"type": "string", "description": "el texto: el resumen y el contexto"},
            "tags": {"type": "string", "description": "las etiquetas, separadas por comas"},
            "source": {"type": "string", "description": "de dónde salió: el ticket, la sesión, el agente"},
            "author": {"type": "string", "description": "quién la escribe; por defecto, la identidad de la sesión"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["kind", "title", "content"],
    })
}

/// El esquema de `memory.recall`.
fn esquema_de_recuperar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "el texto que se busca"},
            "scope": {"type": "string", "description": "el ámbito: si no se dice, todos los de la sesión"},
            "limit": {"type": "integer", "description": "cuántas memorias, como mucho"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["query"],
    })
}

/// El esquema de `memory.list`.
fn esquema_de_listar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "scope": {"type": "string", "description": "el ámbito: si no se dice, todos los de la sesión"},
            "limit": {"type": "integer", "description": "cuántas memorias, como mucho"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
    })
}

/// El esquema de `memory.publish`.
fn esquema_de_publicar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id de la memoria: M-001"},
            "scope": {"type": "string", "description": "el ámbito de destino: «project:<id>»"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id", "scope"],
    })
}

/// El esquema de `memory.forget`.
fn esquema_de_olvidar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id de la memoria: M-001"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id"],
    })
}

/// Abre un ticket: el mismo camino que el CLI.
fn ticket_open(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let titulo = requerido(args, "title")?;
    let contrato = requerido(args, "contract")?;
    let proyecto = requerido(args, "project")?;
    let rol = requerido(args, "role")?;
    let tipo = opcional(args, "kind").unwrap_or_else(|| "gestion".to_string());
    let ejecutor = opcional(args, "executor").unwrap_or_default();
    let riesgo = opcional(args, "risk").unwrap_or_else(|| "bajo".to_string());
    let origen = opcional(args, "origin").unwrap_or_default();
    let reversible = opcional(args, "reversible").unwrap_or_default();
    let nota = opcional(args, "note").unwrap_or_default();

    // Los vocabularios son cerrados: los del dominio.
    if !tickets::TIPOS.contains(&tipo.as_str()) {
        return Err(param(format!(
            "tipo desconocido: {tipo} (valores: {})",
            tickets::TIPOS.join(", ")
        )));
    }
    if !tickets::EJECUTORES.contains(&ejecutor.as_str()) {
        return Err(param(format!(
            "ejecutor desconocido: {ejecutor} (valores: {})",
            tickets::EJECUTORES.join(", ")
        )));
    }
    if !tickets::RIESGOS.contains(&riesgo.as_str()) {
        return Err(param(format!(
            "riesgo desconocido: {riesgo} (valores: {})",
            tickets::RIESGOS.join(", ")
        )));
    }
    if contrato.trim().is_empty() {
        return Err(param("el contrato está vacío"));
    }

    let actor = actor_de(args)?;
    let ctx = tickets::Contexto::nuevo(store, actor.clone()).map_err(dominio)?;
    // El permiso lo aplica el dominio: abrir un ticket es del OAS o de una
    // persona, y la persona solo en su proyecto y su rol.
    tickets::permiso_abrir(&ctx, &proyecto, &rol).map_err(dominio)?;

    // El ticket que este destraba: queda esperando al que se abre.
    let bloqueado = match opcional(args, "blocks") {
        Some(id) => {
            let otro = ticket_store::get(store, &id).map_err(dominio)?;
            let Some(otro) = otro else {
                return Err(dominio(format!("no está el ticket {id}")));
            };
            if !ctx.puede_ver(&otro) {
                return Err(dominio(format!("no tenés permiso sobre el ticket {id}")));
            }
            Some(otro)
        }
        None => None,
    };

    let id = ticket_store::siguiente_id(store).map_err(dominio)?;
    let ahora = timestamp();
    let ticket = tickets::Ticket {
        id: id.clone(),
        title: titulo,
        kind: tipo,
        executor: ejecutor,
        role: rol,
        project: proyecto,
        state: "DRAFT".to_string(),
        state_before: String::new(),
        version: 1,
        contract_hash: hash(&contrato),
        risk: riesgo,
        reversible,
        origin: origen,
        assignee: String::new(),
        verdict: String::new(),
        created_at: ahora.clone(),
        updated_at: ahora,
    };
    let extra: Vec<(&str, Value)> = match &bloqueado {
        Some(otro) => vec![("blocks", json!([otro.id.clone()]))],
        None => Vec::new(),
    };
    ticket_store::crear(store, &ticket, &contrato, &actor, &extra).map_err(dominio)?;
    if let Some(otro) = bloqueado {
        let nota = if nota.is_empty() {
            format!("queda esperando a {id}")
        } else {
            nota
        };
        ticket_store::esperar_a(store, &otro, &ticket, &actor, &nota).map_err(dominio)?;
    }
    Ok(json!({
        "id": id,
        "state": "DRAFT",
        "version": ticket.version,
        "contract_hash": ticket.contract_hash,
    }))
}

/// Valida un contrato: informa, no cambia nada.
fn ticket_validate(_store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let contrato = requerido(args, "contract")?;
    let validacion = tickets::validar_contrato(&contrato);
    Ok(json!({
        "ok": validacion.ok,
        "faltantes": validacion.faltantes,
    }))
}

/// Mueve un ticket: el mismo camino que el CLI.
fn ticket_transition(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let id = requerido(args, "id")?;
    let destino = requerido(args, "to")?;
    let actor = actor_de(args)?;
    let ctx = tickets::Contexto::nuevo(store, actor.clone()).map_err(dominio)?;
    let ticket = ticket_store::get(store, &id).map_err(dominio)?;
    let Some(ticket) = ticket else {
        return Err(dominio(format!("no está el ticket {id}")));
    };
    if !ctx.puede_ver(&ticket) {
        return Err(dominio(format!("no tenés permiso para ver el ticket {id}")));
    }
    // El permiso de runtime y la máquina de estados: los del dominio.
    tickets::permiso_transicion(&ctx, &ticket, &destino).map_err(dominio)?;
    let policy = tickets::Policy::cargar();
    tickets::transicion(&ticket, &destino, &actor, &policy).map_err(dominio)?;
    let nota = opcional(args, "note").unwrap_or_default();
    // Tomar es atómico: lo decide el motor, no la lectura del estado.
    let resultado = if ticket.state == "READY" && destino == "IN_PROGRESS" {
        ticket_store::tomar(store, &ticket, &actor)
    } else {
        ticket_store::mover(store, &ticket, &destino, &actor, &nota)
    };
    resultado.map_err(dominio)?;
    Ok(json!({
        "id": ticket.id,
        "state": destino,
        "previous_state": ticket.state,
    }))
}

/// Comenta un ticket: el mismo camino que el CLI.
fn ticket_comment(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let id = requerido(args, "id")?;
    let nota = requerido(args, "note")?;
    let actor = actor_de(args)?;
    let ctx = tickets::Contexto::nuevo(store, actor.clone()).map_err(dominio)?;
    let ticket = ticket_store::get(store, &id).map_err(dominio)?;
    let Some(ticket) = ticket else {
        return Err(dominio(format!("no está el ticket {id}")));
    };
    tickets::permiso_comentar(&ctx, &ticket).map_err(dominio)?;
    ticket_store::comentario(store, &ticket, &actor, &nota).map_err(dominio)?;
    Ok(json!({
        "id": ticket.id,
        "state": ticket.state,
        "comment": nota,
    }))
}

/// Lista los tickets: los mismos filtros del CLI.
fn ticket_search(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let actor = actor_de(args)?;
    let ctx = tickets::Contexto::nuevo(store, actor).map_err(dominio)?;
    let filtros = ticket_store::Filtros {
        state: opcional(args, "state"),
        executor: opcional(args, "executor"),
        project: opcional(args, "project"),
        role: opcional(args, "role"),
        assignee: opcional(args, "assignee"),
    };
    let limite = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .min(200) as usize;
    let tickets = ticket_store::list(store, &filtros).map_err(dominio)?;
    let visibles: Vec<Value> = tickets
        .iter()
        .filter(|ticket| ctx.puede_ver(ticket))
        .take(limite)
        .map(ticket_de_json)
        .collect();
    Ok(json!({"tickets": visibles}))
}

/// El ticket, en JSON: lo que se ve de él.
fn ticket_de_json(ticket: &tickets::Ticket) -> Value {
    json!({
        "id": ticket.id,
        "title": ticket.title,
        "kind": ticket.kind,
        "executor": ticket.executor,
        "role": ticket.role,
        "project": ticket.project,
        "state": ticket.state,
        "version": ticket.version,
        "contract_hash": ticket.contract_hash,
        "risk": ticket.risk,
        "assignee": ticket.assignee,
        "verdict": ticket.verdict,
        "created_at": ticket.created_at,
        "updated_at": ticket.updated_at,
    })
}

/// Busca en el roster: una persona, un proyecto o un equipo.
fn people_resolve(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let texto = requerido(args, "query")?;
    let buscada = texto.to_lowercase();
    let personas: Vec<Value> = tickets::buscar_personas(store, &texto)
        .map_err(dominio)?
        .into_iter()
        .map(|persona| {
            json!({
                "id": persona.id,
                "name": persona.nombre,
                "role": persona.rol,
                "team": persona.equipo,
            })
        })
        .collect();
    let proyectos: Vec<Value> = ticket_store::proyectos(store)
        .map_err(dominio)?
        .into_iter()
        .filter(|proyecto| {
            buscada.is_empty()
                || proyecto.id.to_lowercase().contains(&buscada)
                || proyecto.nombre.to_lowercase().contains(&buscada)
        })
        .map(|proyecto| {
            json!({
                "id": proyecto.id,
                "name": proyecto.nombre,
                "po": proyecto.po,
                "members": proyecto.miembros,
            })
        })
        .collect();
    let equipos: Vec<Value> = ticket_store::grupos(store)
        .map_err(dominio)?
        .into_iter()
        .filter(|grupo| {
            buscada.is_empty()
                || grupo.id.to_lowercase().contains(&buscada)
                || grupo.nombre.to_lowercase().contains(&buscada)
        })
        .map(|grupo| {
            json!({
                "id": grupo.id,
                "name": grupo.nombre,
                "lead": grupo.lead,
                "members": grupo.miembros,
                "roles": grupo.roles,
            })
        })
        .collect();
    Ok(json!({
        "personas": personas,
        "proyectos": proyectos,
        "equipos": equipos,
    }))
}

/// La sesion de la llamada: el actor y el ambito que puede usar.
///
/// El ambito lo deriva el Core de quien llama: el cliente pide, el Core
/// decide.
fn sesion_de(store: &Store, args: &Value) -> Result<memoria::Sesion, ErrorDeTool> {
    let actor = actor_de(args)?;
    memoria::Sesion::de_actor(store, &actor).map_err(dominio)
}

/// El limite de una lista: el que pide el cliente, con tope.
fn limite_de(args: &Value) -> usize {
    args.get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 200) as usize
}

/// Guarda una memoria: el mismo camino que el resto del dominio.
fn memory_remember(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let sesion = sesion_de(store, args)?;
    let kind = requerido(args, "kind")?;
    let titulo = requerido(args, "title")?;
    let contenido = requerido(args, "content")?;
    if !memoria::KINDS.contains(&kind.as_str()) {
        return Err(param(format!(
            "tipo desconocido: {kind} (valores: {})",
            memoria::KINDS.join(", ")
        )));
    }
    let scope = opcional(args, "scope").unwrap_or_else(|| sesion.scope_propio());
    let nueva = memoria::Nueva {
        scope,
        kind,
        title: titulo,
        content: contenido,
        tags: opcional(args, "tags").unwrap_or_default(),
        source: opcional(args, "source").unwrap_or_default(),
        author: opcional(args, "author").unwrap_or_default(),
    };
    let id = memoria::recordar(store, &sesion, &nueva).map_err(dominio)?;
    Ok(json!({
        "id": id,
        "scope": nueva.scope,
        "kind": nueva.kind,
    }))
}

/// Busca en la memoria: el mismo camino que el resto del dominio.
fn memory_recall(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let sesion = sesion_de(store, args)?;
    let texto = requerido(args, "query")?;
    let scope = opcional(args, "scope");
    let limite = limite_de(args);
    let (memorias, motor) =
        memoria::recuperar(store, &sesion, &texto, scope.as_deref(), limite).map_err(dominio)?;
    Ok(json!({
        "memories": memorias.iter().map(|memoria| memoria.a_json()).collect::<Vec<_>>(),
        "engine": motor,
    }))
}

/// Lista las memorias de un ambito.
fn memory_list(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let sesion = sesion_de(store, args)?;
    let scope = opcional(args, "scope");
    let limite = limite_de(args);
    let memorias = memoria::listar(store, &sesion, scope.as_deref(), limite).map_err(dominio)?;
    Ok(json!({
        "memories": memorias.iter().map(|memoria| memoria.a_json()).collect::<Vec<_>>(),
    }))
}

/// Publica una memoria en el ambito compartido.
fn memory_publish(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let sesion = sesion_de(store, args)?;
    let id = requerido(args, "id")?;
    let destino = requerido(args, "scope")?;
    let id = memoria::publicar(store, &sesion, &id, &destino).map_err(dominio)?;
    Ok(json!({
        "id": id,
        "scope": destino,
    }))
}

/// Olvida una memoria.
fn memory_forget(store: &Store, args: &Value) -> Result<Value, ErrorDeTool> {
    let sesion = sesion_de(store, args)?;
    let id = requerido(args, "id")?;
    memoria::olvidar(store, &sesion, &id).map_err(dominio)?;
    Ok(json!({
        "id": id,
        "forgotten": true,
    }))
}

// ---------------------------------------------------------------------------
// Los recursos.
// ---------------------------------------------------------------------------

/// Los recursos del servidor: los que no dependen de un id.
///
/// El canon va aparte: son los recursos de las skills, uno por skill, para
/// el cliente que no habla la extension de skills.
fn recursos(catalogo: &Catalogo) -> Value {
    let mut lista = vec![
        json!({
            "uri": "policy://tickets",
            "name": "la política de los tickets",
            "description": "los estados, las transiciones y quién puede qué, de las constantes del código",
            "mimeType": "application/json",
        }),
        json!({
            "uri": "standard://ticket",
            "name": "el estándar del ticket",
            "description": "la skill del ticket: los estados, los permisos, los bloqueos y la versión",
            "mimeType": "text/markdown",
        }),
        json!({
            "uri": "template://ticket",
            "name": "la plantilla del ticket",
            "description": "el esqueleto del contrato de un ticket",
            "mimeType": "text/markdown",
        }),
    ];
    lista.extend(catalogo.recursos_canon());
    json!({ "resources": lista })
}

/// Las plantillas de recursos: las URIs que llevan un id.
fn plantillas_de_recursos() -> Value {
    json!({
        "resourceTemplates": [
            {
                "uriTemplate": "ticket://{id}",
                "name": "un ticket",
                "description": "el estado, el contrato, el historial y los bloqueos de un ticket",
                "mimeType": "application/json",
            },
            {
                "uriTemplate": "skill://{nombre}/{archivo}",
                "name": "un archivo de una skill",
                "description": "el contenido de una skill del Core",
                "mimeType": "text/markdown",
            },
        ]
    })
}

/// El `resources/read`: el contenido de un recurso.
fn resources_read(
    store: &Store,
    catalogo: &Catalogo,
    id: Value,
    params: Option<&Value>,
) -> Respuesta {
    let Some(uri) = params
        .and_then(|params| params.get("uri"))
        .and_then(Value::as_str)
    else {
        return Respuesta::error(id, ERROR_PARAMETROS_INVALIDOS, "falta la uri");
    };
    match uri {
        "policy://tickets" => Respuesta::resultado(id, contenido(policy_de_tickets())),
        "standard://ticket" => match texto_de_skill(catalogo, "ticket", "SKILL.md") {
            Some(texto) => Respuesta::resultado(id, contenido(Value::String(texto))),
            None => Respuesta::error(id, ERROR_INTERNO, "el Core no tiene la skill del ticket"),
        },
        "template://ticket" => match texto_de_skill(catalogo, "ticket", "assets/plantilla.md") {
            Some(texto) => Respuesta::resultado(id, contenido(Value::String(texto))),
            None => Respuesta::error(
                id,
                ERROR_INTERNO,
                "el Core no tiene la plantilla del ticket",
            ),
        },
        otra if otra.starts_with("ticket://") => {
            let id_ticket = otra.trim_start_matches("ticket://");
            match ticket_completo(store, id_ticket) {
                Ok(valor) => Respuesta::resultado(id, contenido(valor)),
                Err(mensaje) => Respuesta::error(id, ERROR_INTERNO, mensaje),
            }
        }
        otra if otra.starts_with("prim://canon/") => match catalogo.canon(otra) {
            Some(archivo) => Respuesta::resultado(
                id,
                json!({
                    "contents": [{
                        "uri": otra,
                        "mimeType": archivo.mime(),
                        "text": archivo.texto(),
                    }]
                }),
            ),
            None => Respuesta::error(
                id,
                ERROR_PARAMETROS_INVALIDOS,
                format!("recurso desconocido: {otra}"),
            ),
        },
        otra if otra.starts_with("skill://") => match catalogo.archivo(otra) {
            Some(archivo) => Respuesta::resultado(
                id,
                json!({
                    "contents": [{
                        "uri": archivo.uri,
                        "mimeType": archivo.mime(),
                        "text": archivo.texto(),
                    }]
                }),
            ),
            None => Respuesta::error(
                id,
                ERROR_PARAMETROS_INVALIDOS,
                format!("recurso desconocido: {otra}"),
            ),
        },
        otra => Respuesta::error(
            id,
            ERROR_PARAMETROS_INVALIDOS,
            format!("recurso desconocido: {otra}"),
        ),
    }
}

/// El contenido de un recurso: el sobre de la spec.
fn contenido(valor: Value) -> Value {
    let texto = match &valor {
        Value::String(texto) => texto.clone(),
        otro => serde_json::to_string_pretty(otro).unwrap_or_default(),
    };
    let mime = if valor.is_string() {
        "text/markdown"
    } else {
        "application/json"
    };
    json!({
        "contents": [{
            "uri": "",
            "mimeType": mime,
            "text": texto,
        }]
    })
}

/// La política de los tickets: de las constantes del código.
///
/// No se copia a mano: sale de `ESTADOS`, `TRANSICIONES` y las demás, que
/// son la fuente.
fn policy_de_tickets() -> Value {
    let transiciones: Vec<Value> = tickets::TRANSICIONES
        .iter()
        .map(|(de, a, quien)| json!({"de": de, "a": a, "who": quien}))
        .collect();
    json!({
        "estados": tickets::ESTADOS,
        "transiciones": transiciones,
        "actores": tickets::ACTORES,
        "ejecutores": tickets::EJECUTORES,
        "tipos": tickets::TIPOS,
        "riesgos": tickets::RIESGOS,
        "veredictos": tickets::VERDICTOS,
    })
}

/// El ticket completo: el estado, el contrato, el historial y los bloqueos.
fn ticket_completo(store: &Store, id: &str) -> Result<Value, String> {
    let ticket = ticket_store::get(store, id)?;
    let Some(ticket) = ticket else {
        return Err(format!("no está el ticket {id}"));
    };
    let contrato = ticket_store::contrato_texto(store, id)?.unwrap_or_default();
    let eventos: Vec<Value> = ticket_store::eventos_de(store, &format!("ticket:{id}"))?
        .into_iter()
        .map(|evento| {
            json!({
                "id": evento.id,
                "ts": evento.ts,
                "kind": evento.kind,
                "actor": evento.actor,
                "actor_id": evento.actor_id,
                "state": evento.state,
                "note": evento.note,
                "ref_doc": evento.ref_doc,
            })
        })
        .collect();
    let bloqueos: Vec<Value> = ticket_store::bloqueos(store, id)?
        .into_iter()
        .map(|bloqueo| {
            json!({
                "id": bloqueo.id,
                "at": bloqueo.at,
                "actor": bloqueo.actor,
                "note": bloqueo.note,
                "block_id": bloqueo.block_id,
            })
        })
        .collect();
    let bloquea: Vec<Value> = ticket_store::bloques_de(store, id)?
        .into_iter()
        .map(Value::from)
        .collect();
    let mut valor = ticket_de_json(&ticket);
    if let Some(objeto) = valor.as_object_mut() {
        objeto.insert("contract".to_string(), Value::from(contrato));
        objeto.insert("history".to_string(), Value::Array(eventos));
        objeto.insert("blockers".to_string(), Value::Array(bloqueos));
        objeto.insert("blocks".to_string(), Value::Array(bloquea));
    }
    Ok(valor)
}

/// El texto de un archivo de una skill del Core.
fn texto_de_skill(catalogo: &Catalogo, nombre: &str, ruta: &str) -> Option<String> {
    catalogo
        .skills()
        .iter()
        .find(|skill| skill.nombre == nombre)
        .and_then(|skill| skill.archivo(ruta))
        .map(|archivo| archivo.texto())
}

// ---------------------------------------------------------------------------
// Los prompts.
// ---------------------------------------------------------------------------

/// Los prompts del servidor: la entrevista.
fn prompts() -> Value {
    json!({
        "prompts": [
            {
                "name": "interview",
                "description": "el cuestionario de un ticket: el método de la entrevista y las rondas",
                "arguments": [
                    {
                        "name": "contexto",
                        "description": "lo que ya se sabe del ticket: la frontera de la entrevista",
                        "required": false,
                    },
                ],
            }
        ]
    })
}

/// El `prompts/get`: el cuestionario.
fn prompts_get(catalogo: &Catalogo, id: Value, params: Option<&Value>) -> Respuesta {
    let nombre = params
        .and_then(|params| params.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    match nombre {
        "interview" => {
            let contexto = params
                .and_then(|params| params.get("arguments"))
                .and_then(|args| args.get("contexto"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let metodo = texto_de_skill(catalogo, "grilling", "SKILL.md").unwrap_or_default();
            let mensaje = format!(
                "Entrevistá a la persona con este método y definí el ticket.\n\n\
                 La plantilla del contrato está en `template://ticket`.\n\
                 {contexto}\n\n{metodo}"
            );
            Respuesta::resultado(
                id,
                json!({
                    "description": "el cuestionario de un ticket: las rondas de la entrevista",
                    "messages": [{
                        "role": "user",
                        "content": {"type": "text", "text": mensaje},
                    }],
                }),
            )
        }
        otro => Respuesta::error(
            id,
            ERROR_PARAMETROS_INVALIDOS,
            format!("prompt desconocido: {otro}"),
        ),
    }
}

// ---------------------------------------------------------------------------
// Las skills: la extensión `io.modelcontextprotocol/skills`.
// ---------------------------------------------------------------------------

/// El `skills/list`: todas las skills, con su manifiesto.
fn skills_list(catalogo: &Catalogo) -> Value {
    let skills: Vec<Value> = catalogo.skills().iter().map(skill_a_json).collect();
    json!({
        "skills": skills,
        "resultType": "complete",
        "ttlMs": 3_600_000,
        "cacheScope": "session",
    })
}

/// El `skills/get`: una skill, por su uri.
fn skills_get(catalogo: &Catalogo, id: Value, params: Option<&Value>) -> Respuesta {
    let Some(uri) = params
        .and_then(|params| params.get("uri"))
        .and_then(Value::as_str)
    else {
        return Respuesta::error(id, ERROR_PARAMETROS_INVALIDOS, "falta la uri");
    };
    match catalogo.por_uri(uri) {
        Some(skill) => Respuesta::resultado(id, json!({"skill": skill_a_json(skill)})),
        None => Respuesta::error(
            id,
            ERROR_PARAMETROS_INVALIDOS,
            format!("skill desconocida: {uri}"),
        ),
    }
}

/// Una skill, en JSON: su uri, su frontmatter y su manifiesto.
fn skill_a_json(skill: &Skill) -> Value {
    json!({
        "uri": skill.principal().map(|archivo| archivo.uri.clone()).unwrap_or_default(),
        "frontmatter": skill.frontmatter(),
        "resources": skill.manifiesto(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::skills::Catalogo;
    use sha2::{Digest, Sha256};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Una base temporal, con su carpeta: se borra cuando se cae.
    struct BaseTemporal {
        /// La base.
        store: Store,
        /// La carpeta donde vive.
        carpeta: PathBuf,
    }

    impl BaseTemporal {
        /// La base nueva, con el esquema listo.
        fn nueva(nombre: &str) -> BaseTemporal {
            let carpeta = std::env::temp_dir().join(format!(
                "prim-mcp-{nombre}-{}",
                crate::domain::store::unique()
            ));
            std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
            let ruta = carpeta.join("docs.db");
            let store = Store::open(&ruta.to_string_lossy()).expect("no se pudo abrir la base");
            store.migrate().expect("no se pudo crear el esquema");
            BaseTemporal { store, carpeta }
        }

        /// La ruta del archivo de la base.
        fn ruta(&self) -> PathBuf {
            self.carpeta.join("docs.db")
        }
    }

    impl Drop for BaseTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.carpeta);
        }
    }

    /// Llama a un método del MCP y devuelve la respuesta.
    fn llamar(store: &Store, catalogo: &Catalogo, metodo: &str, params: Value) -> Respuesta {
        let peticion = Peticion {
            id: Some(Value::from(1)),
            method: metodo.to_string(),
            params: Some(params),
        };
        despachar(store, catalogo, &peticion)
    }

    /// El resultado de una llamada, o el panic del test.
    fn resultado(respuesta: &Respuesta) -> Value {
        assert!(respuesta.error.is_none(), "{:?}", respuesta.error);
        respuesta
            .resultado
            .clone()
            .expect("la respuesta no tiene resultado")
    }

    /// El valor estructurado de una llamada a una tool.
    fn tool(store: &Store, catalogo: &Catalogo, nombre: &str, argumentos: Value) -> Value {
        let respuesta = llamar(
            store,
            catalogo,
            "tools/call",
            json!({"name": nombre, "arguments": argumentos}),
        );
        let valor = resultado(&respuesta);
        assert_eq!(
            valor.get("isError").and_then(Value::as_bool),
            Some(false),
            "{valor}"
        );
        valor
            .get("structuredContent")
            .cloned()
            .expect("la tool no devuelve structuredContent")
    }

    /// El error de una llamada a una tool que el dominio rechaza.
    fn tool_rechazada(
        store: &Store,
        catalogo: &Catalogo,
        nombre: &str,
        argumentos: Value,
    ) -> Value {
        let respuesta = llamar(
            store,
            catalogo,
            "tools/call",
            json!({"name": nombre, "arguments": argumentos}),
        );
        let valor = resultado(&respuesta);
        assert_eq!(
            valor.get("isError").and_then(Value::as_bool),
            Some(true),
            "{valor}"
        );
        valor
    }

    /// Un contrato de prueba.
    const CONTRATO: &str = "# Agregar el comando de tickets\n\nCriterio: el comando existe.\n";

    #[test]
    fn el_initialize_devuelve_las_capacidades_del_servidor() {
        let base = BaseTemporal::nueva("initialize");
        let catalogo = Catalogo::embebido();
        let respuesta = llamar(&base.store, &catalogo, "initialize", json!({}));
        let valor = resultado(&respuesta);
        assert_eq!(
            valor.get("protocolVersion").and_then(Value::as_str),
            Some(VERSION_PROTOCOLO)
        );
        let capacidades = valor.get("capabilities").expect("capacidades");
        for clave in ["resources", "tools", "prompts"] {
            assert!(capacidades.get(clave).is_some(), "falta {clave}");
        }
        assert_eq!(
            valor
                .get("serverInfo")
                .and_then(|info| info.get("name"))
                .and_then(Value::as_str),
            Some("prim-core")
        );
    }

    #[test]
    fn el_servidor_descubre_las_capacidades_y_la_extension() {
        let base = BaseTemporal::nueva("discover");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "server/discover",
            json!({}),
        ));
        assert_eq!(
            valor.get("supportedVersions").and_then(Value::as_array),
            Some(&vec![Value::from(VERSION_PROTOCOLO)])
        );
        // La extension va DENTRO de las capacidades: es lo que dice la spec
        // (`server/discover` -> `capabilities.extensions`). Sin esto, ningun
        // cliente descubre las skills.
        let extensiones = valor
            .get("capabilities")
            .and_then(|c| c.get("extensions"))
            .expect("extensiones");
        let skills = extensiones
            .get(EXTENSION_SKILLS)
            .expect("la extension de skills");
        assert_eq!(
            skills.get("directoryRead").and_then(Value::as_bool),
            Some(true)
        );
    }

    #[test]
    fn las_tools_declaran_su_esquema() {
        let base = BaseTemporal::nueva("tools");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(&base.store, &catalogo, "tools/list", json!({})));
        let tools = valor
            .get("tools")
            .and_then(Value::as_array)
            .expect("la lista de tools");
        assert_eq!(tools.len(), 11);
        let nombres: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(Value::as_str))
            .collect();
        assert_eq!(
            nombres,
            vec![
                "ticket.open",
                "ticket.validate",
                "ticket.transition",
                "ticket.comment",
                "ticket.search",
                "people.resolve",
                "memory.remember",
                "memory.recall",
                "memory.list",
                "memory.publish",
                "memory.forget",
            ]
        );
        for tool in tools {
            assert!(
                tool.get("description").and_then(Value::as_str).is_some(),
                "una tool sin descripción"
            );
            let esquema = tool.get("inputSchema").expect("el esquema");
            assert_eq!(
                esquema.get("type").and_then(Value::as_str),
                Some("object"),
                "{tool}"
            );
        }
    }

    #[test]
    fn un_tools_call_invalido_da_el_error_de_protocolo() {
        let base = BaseTemporal::nueva("tool-invalida");
        let catalogo = Catalogo::embebido();
        let respuesta = llamar(
            &base.store,
            &catalogo,
            "tools/call",
            json!({"name": "ticket.inventada", "arguments": {}}),
        );
        let error = respuesta.error.expect("hay error");
        assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
        assert!(
            error.mensaje.contains("ticket.inventada"),
            "{}",
            error.mensaje
        );
    }

    #[test]
    fn un_metodo_desconocido_da_el_error_de_protocolo() {
        let base = BaseTemporal::nueva("metodo-invalido");
        let catalogo = Catalogo::embebido();
        let respuesta = llamar(&base.store, &catalogo, "inventado", json!({}));
        let error = respuesta.error.expect("hay error");
        assert_eq!(error.codigo, ERROR_METODO_DESCONOCIDO);
    }

    #[test]
    fn la_notificacion_no_se_responde() {
        let base = BaseTemporal::nueva("notificacion");
        let catalogo = Catalogo::embebido();
        let peticion = Peticion {
            id: None,
            method: "notifications/initialized".to_string(),
            params: None,
        };
        let respuesta = despachar(&base.store, &catalogo, &peticion);
        assert!(!respuesta.hay_respuesta());
    }

    #[test]
    fn abrir_un_ticket_por_mcp() {
        let base = BaseTemporal::nueva("abrir");
        let catalogo = Catalogo::embebido();
        let valor = tool(
            &base.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );
        assert_eq!(valor.get("id").and_then(Value::as_str), Some("T-001"));
        assert_eq!(valor.get("state").and_then(Value::as_str), Some("DRAFT"));
        // Y el ticket está en la base, con su evento de apertura.
        let ticket = ticket_store::get(&base.store, "T-001")
            .expect("lee")
            .expect("está");
        assert_eq!(ticket.state, "DRAFT");
        assert_eq!(ticket.version, 1);
    }

    #[test]
    fn un_ticket_de_codigo_no_lo_aproba_el_oas() {
        let base = BaseTemporal::nueva("aprobar");
        let catalogo = Catalogo::embebido();
        tool(
            &base.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );
        let rechazado = tool_rechazada(
            &base.store,
            &catalogo,
            "ticket.transition",
            json!({"id": "T-001", "to": "APPROVED", "actor": "oas"}),
        );
        let texto = rechazado
            .get("content")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(texto.contains("aprueba"), "{texto}");
        // Y el ticket no se movió.
        let ticket = ticket_store::get(&base.store, "T-001")
            .expect("lee")
            .expect("está");
        assert_eq!(ticket.state, "DRAFT");
    }

    #[test]
    fn transicionar_un_ticket_por_mcp() {
        let base = BaseTemporal::nueva("transicionar");
        let catalogo = Catalogo::embebido();
        tool(
            &base.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );
        let valor = tool(
            &base.store,
            &catalogo,
            "ticket.transition",
            json!({"id": "T-001", "to": "NEEDS_INFO", "actor": "oas"}),
        );
        assert_eq!(
            valor.get("state").and_then(Value::as_str),
            Some("NEEDS_INFO")
        );
        let ticket = ticket_store::get(&base.store, "T-001")
            .expect("lee")
            .expect("está");
        assert_eq!(ticket.state, "NEEDS_INFO");
    }

    #[test]
    fn comentar_un_ticket_por_mcp() {
        let base = BaseTemporal::nueva("comentar");
        let catalogo = Catalogo::embebido();
        tool(
            &base.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );
        tool(
            &base.store,
            &catalogo,
            "ticket.comment",
            json!({"id": "T-001", "note": "falta la prueba", "actor": "oas"}),
        );
        let eventos = ticket_store::eventos_de(&base.store, "ticket:T-001").expect("lee");
        assert!(eventos
            .iter()
            .any(|evento| evento.kind == "ticket_commented"));
        // El comentario no mueve el estado.
        let ticket = ticket_store::get(&base.store, "T-001")
            .expect("lee")
            .expect("está");
        assert_eq!(ticket.state, "DRAFT");
    }

    #[test]
    fn buscar_tickets_por_mcp() {
        let base = BaseTemporal::nueva("buscar");
        let catalogo = Catalogo::embebido();
        tool(
            &base.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );
        let valor = tool(
            &base.store,
            &catalogo,
            "ticket.search",
            json!({"state": "DRAFT", "project": "alpha"}),
        );
        let tickets = valor
            .get("tickets")
            .and_then(Value::as_array)
            .expect("la lista");
        assert_eq!(tickets.len(), 1);
        assert_eq!(tickets[0].get("id").and_then(Value::as_str), Some("T-001"));
        // Un filtro que no matchea: la lista vacía.
        let valor = tool(
            &base.store,
            &catalogo,
            "ticket.search",
            json!({"project": "beta"}),
        );
        assert!(valor
            .get("tickets")
            .and_then(Value::as_array)
            .expect("la lista")
            .is_empty());
    }

    #[test]
    fn validar_un_contrato_por_mcp() {
        let base = BaseTemporal::nueva("validar");
        let catalogo = Catalogo::embebido();
        let valor = tool(
            &base.store,
            &catalogo,
            "ticket.validate",
            json!({"contract": CONTRATO}),
        );
        assert_eq!(valor.get("ok").and_then(Value::as_bool), Some(false));
        let faltantes = valor
            .get("faltantes")
            .and_then(Value::as_array)
            .expect("los faltantes");
        assert!(!faltantes.is_empty());
    }

    #[test]
    fn resolver_una_persona_del_roster_por_mcp() {
        let base = BaseTemporal::nueva("roster");
        let catalogo = Catalogo::embebido();
        tickets::buscar_personas(&base.store, "ana").expect("busca");
        ticket_store::upsert_persona(&base.store, "111", "Ana", "developer", Some("core"))
            .expect("no se pudo escribir");
        let valor = tool(
            &base.store,
            &catalogo,
            "people.resolve",
            json!({"query": "ana"}),
        );
        let personas = valor
            .get("personas")
            .and_then(Value::as_array)
            .expect("las personas");
        assert_eq!(personas.len(), 1);
        assert_eq!(personas[0].get("id").and_then(Value::as_str), Some("111"));
        assert_eq!(
            personas[0].get("role").and_then(Value::as_str),
            Some("developer")
        );
    }

    #[test]
    fn los_cuatro_recursos_se_leen() {
        let base = BaseTemporal::nueva("recursos");
        let catalogo = Catalogo::embebido();
        tool(
            &base.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );

        // La política: sale de las constantes del código.
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "resources/read",
            json!({"uri": "policy://tickets"}),
        ));
        let texto = valor
            .get("contents")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .expect("el texto")
            .to_string();
        let politica: Value = serde_json::from_str(&texto).expect("json");
        assert_eq!(
            politica.get("estados").and_then(Value::as_array),
            Some(
                &tickets::ESTADOS
                    .iter()
                    .map(|e| Value::from(*e))
                    .collect::<Vec<_>>()
            )
        );
        assert_eq!(
            politica
                .get("transiciones")
                .and_then(Value::as_array)
                .map(|t| t.len()),
            Some(tickets::TRANSICIONES.len())
        );

        // El estándar y la plantilla: el texto del Core.
        for uri in ["standard://ticket", "template://ticket"] {
            let valor = resultado(&llamar(
                &base.store,
                &catalogo,
                "resources/read",
                json!({"uri": uri}),
            ));
            let texto = valor
                .get("contents")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(|c| c.get("text"))
                .and_then(Value::as_str)
                .expect("el texto");
            assert!(!texto.is_empty(), "{uri} vino vacío");
        }

        // El ticket: el estado, el contrato, el historial y los bloqueos.
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "resources/read",
            json!({"uri": "ticket://T-001"}),
        ));
        let texto = valor
            .get("contents")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .expect("el texto")
            .to_string();
        let ticket: Value = serde_json::from_str(&texto).expect("json");
        assert_eq!(ticket.get("state").and_then(Value::as_str), Some("DRAFT"));
        assert_eq!(
            ticket.get("contract").and_then(Value::as_str),
            Some(CONTRATO)
        );
        assert!(ticket.get("history").and_then(Value::as_array).is_some());
        assert!(ticket.get("blockers").and_then(Value::as_array).is_some());
    }

    // -----------------------------------------------------------------------
    // La memoria: las operaciones del Core, por MCP.
    // -----------------------------------------------------------------------

    /// Un proyecto del roster, para el ambito compartido.
    fn proyecto_alpha(store: &Store) {
        ticket_store::upsert_proyecto(store, "alpha", "Alpha", Some("111"), None)
            .expect("proyecto");
    }

    #[test]
    fn recordar_y_recuperar_una_memoria_por_mcp() {
        let base = BaseTemporal::nueva("memoria-remember");
        let catalogo = Catalogo::embebido();
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.remember",
            json!({
                "kind": "decision",
                "title": "La memoria vive en Turso",
                "content": "La memoria compartida es un servicio del Core, sobre Turso.",
                "actor": "oas",
            }),
        );
        assert_eq!(valor.get("id").and_then(Value::as_str), Some("M-001"));
        // Sin ambito, la memoria queda en el privado de la sesion.
        assert_eq!(
            valor.get("scope").and_then(Value::as_str),
            Some("agent:oas")
        );
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.recall",
            json!({"query": "Turso", "actor": "oas"}),
        );
        let memorias = valor
            .get("memories")
            .and_then(Value::as_array)
            .expect("las memorias");
        assert_eq!(memorias.len(), 1);
        assert_eq!(
            memorias[0].get("title").and_then(Value::as_str),
            Some("La memoria vive en Turso")
        );
        assert!(valor.get("engine").and_then(Value::as_str).is_some());
    }

    #[test]
    fn el_ambito_de_otra_sesion_no_se_puede_escribir() {
        let base = BaseTemporal::nueva("memoria-ambito");
        let catalogo = Catalogo::embebido();
        let rechazado = tool_rechazada(
            &base.store,
            &catalogo,
            "memory.remember",
            json!({
                "scope": "agent:cag",
                "kind": "decision",
                "title": "Una memoria de otro",
                "content": "No debería estar.",
                "actor": "oas",
            }),
        );
        let texto = rechazado
            .get("content")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(texto.contains("agent:cag"), "{texto}");
        // Y no se escribio nada.
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.list",
            json!({"actor": "oas"}),
        );
        assert!(valor
            .get("memories")
            .and_then(Value::as_array)
            .expect("las memorias")
            .is_empty());
    }

    #[test]
    fn publicar_una_memoria_por_mcp() {
        let base = BaseTemporal::nueva("memoria-publicar");
        let catalogo = Catalogo::embebido();
        proyecto_alpha(&base.store);
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.remember",
            json!({
                "kind": "decision",
                "title": "La memoria vive en Turso",
                "content": "La memoria compartida es un servicio del Core.",
                "actor": "oas",
            }),
        );
        let id = valor.get("id").and_then(Value::as_str).expect("el id");
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.publish",
            json!({"id": id, "scope": "project:alpha", "actor": "oas"}),
        );
        assert_eq!(
            valor.get("scope").and_then(Value::as_str),
            Some("project:alpha")
        );
        // Ahora la memoria es del proyecto.
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.list",
            json!({"scope": "project:alpha", "actor": "oas"}),
        );
        let memorias = valor
            .get("memories")
            .and_then(Value::as_array)
            .expect("las memorias");
        assert_eq!(memorias.len(), 1);
        assert_eq!(
            memorias[0].get("scope").and_then(Value::as_str),
            Some("project:alpha")
        );
    }

    #[test]
    fn olvidar_una_memoria_por_mcp() {
        let base = BaseTemporal::nueva("memoria-olvidar");
        let catalogo = Catalogo::embebido();
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.remember",
            json!({
                "kind": "historial",
                "title": "La memoria vive en Turso",
                "content": "La memoria compartida es un servicio del Core.",
                "actor": "oas",
            }),
        );
        let id = valor.get("id").and_then(Value::as_str).expect("el id");
        tool(
            &base.store,
            &catalogo,
            "memory.forget",
            json!({"id": id, "actor": "oas"}),
        );
        let valor = tool(
            &base.store,
            &catalogo,
            "memory.recall",
            json!({"query": "Turso", "actor": "oas"}),
        );
        assert!(valor
            .get("memories")
            .and_then(Value::as_array)
            .expect("las memorias")
            .is_empty());
    }

    #[test]
    fn un_recurso_desconocido_da_el_error_de_protocolo() {
        let base = BaseTemporal::nueva("recurso-invalido");
        let catalogo = Catalogo::embebido();
        let respuesta = llamar(
            &base.store,
            &catalogo,
            "resources/read",
            json!({"uri": "inventado://x"}),
        );
        let error = respuesta.error.expect("hay error");
        assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
    }

    #[test]
    fn el_prompt_de_la_entrevista() {
        let base = BaseTemporal::nueva("prompt");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "prompts/get",
            json!({"name": "interview"}),
        ));
        let mensajes = valor
            .get("messages")
            .and_then(Value::as_array)
            .expect("los mensajes");
        assert_eq!(mensajes.len(), 1);
        let texto = mensajes[0]
            .get("content")
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .expect("el texto");
        assert!(texto.contains("frontera"), "{texto}");
        assert!(texto.contains("Ronda"), "{texto}");
    }

    #[test]
    fn las_cuatro_skills_se_listan_con_su_manifiesto() {
        let base = BaseTemporal::nueva("skills-list");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(&base.store, &catalogo, "skills/list", json!({})));
        assert_eq!(
            valor.get("resultType").and_then(Value::as_str),
            Some("complete")
        );
        assert!(valor.get("ttlMs").and_then(Value::as_u64).is_some());
        assert!(valor.get("cacheScope").and_then(Value::as_str).is_some());
        let skills = valor
            .get("skills")
            .and_then(Value::as_array)
            .expect("las skills");
        assert_eq!(skills.len(), 6);
        let nombres: Vec<&str> = skills
            .iter()
            .filter_map(|skill| {
                skill
                    .get("frontmatter")
                    .and_then(|f| f.get("name"))
                    .and_then(Value::as_str)
            })
            .collect();
        assert_eq!(
            nombres,
            vec!["grilling", "ingest", "memory", "oas", "research", "ticket"]
        );
        for skill in skills {
            let nombre = skill
                .get("frontmatter")
                .and_then(|frontmatter| frontmatter.get("name"))
                .and_then(Value::as_str)
                .expect("el nombre");
            assert_eq!(
                skill.get("uri").and_then(Value::as_str),
                Some(format!("skill://{nombre}/SKILL.md").as_str())
            );
            let recursos = skill
                .get("resources")
                .and_then(Value::as_array)
                .expect("el manifiesto");
            assert!(!recursos.is_empty());
            for recurso in recursos {
                let digest = recurso
                    .get("digest")
                    .and_then(Value::as_str)
                    .expect("el digest");
                assert!(digest.starts_with("sha256:"), "{digest}");
                assert_eq!(digest.len(), 7 + 64);
                assert!(recurso.get("size").and_then(Value::as_u64).is_some());
            }
        }
    }

    #[test]
    fn el_digest_publicado_es_el_del_archivo_servido() {
        let base = BaseTemporal::nueva("skills-digest");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(&base.store, &catalogo, "skills/list", json!({})));
        let skills = valor
            .get("skills")
            .and_then(Value::as_array)
            .expect("las skills")
            .clone();
        for skill in skills {
            let uri = skill.get("uri").and_then(Value::as_str).expect("la uri");
            let nombre = uri
                .trim_start_matches("skill://")
                .trim_end_matches("/SKILL.md");
            // El archivo servido.
            let valor = resultado(&llamar(
                &base.store,
                &catalogo,
                "resources/read",
                json!({"uri": uri}),
            ));
            let texto = valor
                .get("contents")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(|c| c.get("text"))
                .and_then(Value::as_str)
                .expect("el texto");
            // El digest del manifiesto, calculado aparte.
            let esperado = format!(
                "sha256:{}",
                crate::domain::store::hex(&Sha256::digest(texto.as_bytes()))
            );
            let publicado = skill
                .get("resources")
                .and_then(Value::as_array)
                .and_then(|recursos| {
                    recursos
                        .iter()
                        .find(|recurso| recurso.get("uri").and_then(Value::as_str) == Some(uri))
                })
                .and_then(|recurso| recurso.get("digest"))
                .and_then(Value::as_str)
                .expect("el digest")
                .to_string();
            assert_eq!(publicado, esperado, "el digest de {nombre} no coincide");
        }
    }

    #[test]
    fn el_skill_md_servido_trae_el_frontmatter() {
        let base = BaseTemporal::nueva("skills-read");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "resources/read",
            json!({"uri": "skill://ticket/SKILL.md"}),
        ));
        let contenido = valor
            .get("contents")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .expect("el contenido");
        assert_eq!(
            contenido.get("mimeType").and_then(Value::as_str),
            Some("text/markdown")
        );
        let texto = contenido
            .get("text")
            .and_then(Value::as_str)
            .expect("el texto");
        assert!(texto.starts_with("---\n"), "{texto}");
        assert!(texto.contains("name: ticket"), "{texto}");
    }

    #[test]
    fn una_skill_se_trae_por_su_uri() {
        let base = BaseTemporal::nueva("skills-get");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "skills/get",
            json!({"uri": "skill://grilling/SKILL.md"}),
        ));
        let skill = valor.get("skill").expect("la skill");
        assert_eq!(
            skill.get("uri").and_then(Value::as_str),
            Some("skill://grilling/SKILL.md")
        );
        assert_eq!(
            skill
                .get("frontmatter")
                .and_then(|f| f.get("name"))
                .and_then(Value::as_str),
            Some("grilling")
        );
        assert!(skill
            .get("resources")
            .and_then(Value::as_array)
            .is_some_and(|recursos| !recursos.is_empty()));
    }

    #[test]
    fn una_uri_de_skill_desconocida_da_el_error_de_protocolo() {
        let base = BaseTemporal::nueva("skills-invalida");
        let catalogo = Catalogo::embebido();
        let respuesta = llamar(
            &base.store,
            &catalogo,
            "skills/get",
            json!({"uri": "skill://inventada/SKILL.md"}),
        );
        let error = respuesta.error.expect("hay error");
        assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
    }

    /// El canon se anuncia como recurso normal: uno por skill, para el
    /// cliente que no habla la extension de skills.
    #[test]
    fn los_recursos_del_canon_se_anuncian() {
        let base = BaseTemporal::nueva("canon-list");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(&base.store, &catalogo, "resources/list", json!({})));
        let recursos = valor
            .get("resources")
            .and_then(Value::as_array)
            .expect("los recursos");
        let canon: Vec<&str> = recursos
            .iter()
            .filter_map(|recurso| recurso.get("uri").and_then(Value::as_str))
            .filter(|uri| uri.starts_with("prim://canon/"))
            .collect();
        assert_eq!(canon.len(), catalogo.skills().len(), "{canon:?}");
        assert!(canon.contains(&"prim://canon/ticket"), "{canon:?}");
        assert!(canon.contains(&"prim://canon/oas"), "{canon:?}");
    }

    /// El canon se lee por su URI de recurso: el mismo texto que la
    /// extension de skills sirve.
    #[test]
    fn el_canon_se_trae_por_su_uri_de_recurso() {
        let base = BaseTemporal::nueva("canon-read");
        let catalogo = Catalogo::embebido();
        let valor = resultado(&llamar(
            &base.store,
            &catalogo,
            "resources/read",
            json!({"uri": "prim://canon/ticket"}),
        ));
        let contenido = valor
            .get("contents")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .expect("el contenido");
        assert_eq!(
            contenido.get("uri").and_then(Value::as_str),
            Some("prim://canon/ticket")
        );
        assert_eq!(
            contenido.get("mimeType").and_then(Value::as_str),
            Some("text/markdown")
        );
        let texto = contenido
            .get("text")
            .and_then(Value::as_str)
            .expect("el texto");
        assert!(texto.contains("name: ticket"), "{texto}");
    }

    /// Un canon que no existe da el error de protocolo.
    #[test]
    fn un_canon_desconocido_da_el_error_de_protocolo() {
        let base = BaseTemporal::nueva("canon-invalido");
        let catalogo = Catalogo::embebido();
        let respuesta = llamar(
            &base.store,
            &catalogo,
            "resources/read",
            json!({"uri": "prim://canon/inventada"}),
        );
        let error = respuesta.error.expect("hay error");
        assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
    }

    // -----------------------------------------------------------------------
    // La paridad: el MCP y el CLI hacen lo mismo.
    // -----------------------------------------------------------------------

    /// El binario del CLI, si está construido.
    fn binario_docs() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let carpeta = exe.parent()?.to_path_buf();
        let candidatos = [carpeta.join("docs"), carpeta.parent()?.join("docs")];
        candidatos.into_iter().find(|ruta| ruta.is_file())
    }

    /// Corre el CLI de los tickets y devuelve su código y su salida.
    ///
    /// El binario `docs` es el cliente del Core: si está se corre; si no, se
    /// llama a la misma función que él llama.
    fn cli(dsn: &str, home: &str, args: &[&str]) -> (i32, String) {
        match binario_docs() {
            Some(binario) => {
                let salida = Command::new(binario)
                    .env("PRIM_DOCS_DSN", dsn)
                    .env("HOME", home)
                    .args(args)
                    .output()
                    .expect("no se pudo correr el binario");
                (
                    salida.status.code().unwrap_or(-1),
                    String::from_utf8_lossy(&salida.stdout).to_string(),
                )
            }
            None => {
                let argumentos: Vec<String> = args.iter().map(|a| a.to_string()).collect();
                let anterior = std::env::var("PRIM_DOCS_DSN").ok();
                let anterior_home = std::env::var("HOME").ok();
                std::env::set_var("PRIM_DOCS_DSN", dsn);
                std::env::set_var("HOME", home);
                let codigo = tickets::command_ticket(&argumentos);
                match anterior {
                    Some(valor) => std::env::set_var("PRIM_DOCS_DSN", valor),
                    None => std::env::remove_var("PRIM_DOCS_DSN"),
                }
                match anterior_home {
                    Some(valor) => std::env::set_var("HOME", valor),
                    None => std::env::remove_var("HOME"),
                }
                (i32::from(codigo), String::new())
            }
        }
    }

    /// El contrato, en un archivo: lo que lee el CLI.
    fn contrato_en_archivo(carpeta: &Path) -> PathBuf {
        let ruta = carpeta.join("contrato.md");
        std::fs::write(&ruta, CONTRATO).expect("no se pudo escribir el contrato");
        ruta
    }

    #[test]
    fn el_mcp_y_el_cli_dejan_el_mismo_estado() {
        let catalogo = Catalogo::embebido();
        let base_cli = BaseTemporal::nueva("paridad-cli");
        let base_mcp = BaseTemporal::nueva("paridad-mcp");
        let contrato = contrato_en_archivo(&base_cli.carpeta);
        let ruta_contrato = contrato.to_str().expect("ruta inválida");

        // El CLI abre el ticket.
        let (codigo, salida) = cli(
            &base_cli.ruta().to_string_lossy(),
            &base_cli.carpeta.to_string_lossy(),
            &[
                "ticket",
                "create",
                "--file",
                ruta_contrato,
                "--title",
                "Agregar el comando de tickets",
                "--kind",
                "codigo",
                "--executor",
                "cag",
                "--project",
                "alpha",
                "--role",
                "developer",
            ],
        );
        assert_eq!(codigo, 0, "{salida}");

        // El MCP abre el mismo ticket.
        let valor = tool(
            &base_mcp.store,
            &catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        );
        let hash = valor
            .get("contract_hash")
            .and_then(Value::as_str)
            .expect("el hash");
        // La misma línea: el mismo estado.
        assert_eq!(salida.trim(), format!("T-001: DRAFT v1 {hash}"));

        // Y los dos lo mueven igual.
        let (codigo, _) = cli(
            &base_cli.ruta().to_string_lossy(),
            &base_cli.carpeta.to_string_lossy(),
            &[
                "ticket",
                "T-001",
                "--transition",
                "NEEDS_INFO",
                "--actor",
                "oas",
            ],
        );
        assert_eq!(codigo, 0);
        let valor = tool(
            &base_mcp.store,
            &catalogo,
            "ticket.transition",
            json!({"id": "T-001", "to": "NEEDS_INFO", "actor": "oas"}),
        );
        assert_eq!(
            valor.get("state").and_then(Value::as_str),
            Some("NEEDS_INFO")
        );

        // El estado en la base es el mismo en las dos.
        let por_cli = ticket_store::get(&base_cli.store, "T-001")
            .expect("lee")
            .expect("está");
        let por_mcp = ticket_store::get(&base_mcp.store, "T-001")
            .expect("lee")
            .expect("está");
        assert_eq!(por_cli.state, por_mcp.state);
        assert_eq!(por_cli.version, por_mcp.version);
        assert_eq!(por_cli.contract_hash, por_mcp.contract_hash);
        // El instante de la creación no se compara: son dosbase distintas.
        assert!(!por_cli.created_at.is_empty());
    }
}
