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

use std::future::Future;
use std::pin::Pin;

use serde_json::{json, Value};

use super::skills::{Catalogo, Skill};
use crate::domain::conocimiento;
use crate::domain::memoria;
use crate::domain::roster;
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
    /// Los metadatos de la petición: `_meta`.
    ///
    /// Acá viven las capacidades que declara el cliente.
    pub meta: Option<Value>,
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
        let meta = objeto.get("_meta").cloned();
        Ok(Peticion {
            id,
            method,
            params,
            meta,
        })
    }

    /// La petición, en JSON: la que va del servidor al cliente.
    ///
    /// La usa el servidor para preguntar: la petición de elicitation sale
    /// por el mismo canal, en el orden del protocolo.
    pub fn a_json(&self) -> Value {
        let mut objeto = serde_json::Map::new();
        objeto.insert("jsonrpc".to_string(), Value::from("2.0"));
        if let Some(id) = &self.id {
            objeto.insert("id".to_string(), id.clone());
        }
        objeto.insert("method".to_string(), Value::from(self.method.clone()));
        if let Some(params) = &self.params {
            objeto.insert("params".to_string(), params.clone());
        }
        Value::Object(objeto)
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
///
/// Es el camino puro: no hay sesión ni ida y vuelta. El
/// `despachar_con_estado` de abajo es el camino de los transportes que
/// pueden preguntar al cliente.
///
/// La identidad es la que impone el transporte: sin ella, la sesion la
/// dicen los argumentos de la llamada.
pub async fn despachar(
    store: &Store,
    catalogo: &Catalogo,
    peticion: &Peticion,
    identidad: Option<Identidad>,
) -> Respuesta {
    let mut estado = Estado::nuevo();
    match despachar_con_estado(&mut estado, store, catalogo, peticion, identidad).await {
        Despliegue::Respuesta(respuesta) => respuesta,
        // Sin sesión no hay elicitation: la pregunta no llega a nadie.
        Despliegue::Pregunta(pregunta) => Respuesta::error(
            pregunta.llamada,
            ERROR_INTERNO,
            "este transporte no puede sostener la aprobación: la aprobación va por el transporte con ida y vuelta",
        ),
    }
}

/// El manejador con estado: la sesión del cliente y las aprobaciones.
///
/// Es el camino de los transportes que hacen el ida y vuelta. La respuesta
/// del cliente a una elicitation puede venir en el request siguiente, en
/// `inputResponses`: primero se aplica esa, y después se sigue.
pub async fn despachar_con_estado(
    estado: &mut Estado,
    store: &Store,
    catalogo: &Catalogo,
    peticion: &Peticion,
    identidad: Option<Identidad>,
) -> Despliegue {
    // Las respuestas del cliente a una elicitation: las trae el request
    // siguiente.
    if let Some(respuestas) = input_responses(peticion) {
        return Despliegue::Respuesta(
            responder_input_responses(estado, store, respuestas, peticion.id.clone()).await,
        );
    }
    let Some(id) = peticion.id.clone() else {
        return Despliegue::Respuesta(Respuesta::notificacion());
    };
    match peticion.method.as_str() {
        "initialize" => {
            // El cliente declara lo que puede: la negociación es suya.
            negociar(estado, peticion);
            Despliegue::Respuesta(initialize(id))
        }
        "server/discover" => Despliegue::Respuesta(Respuesta::resultado(id, descubrir())),
        "ping" => Despliegue::Respuesta(Respuesta::resultado(id, json!({}))),
        "tools/list" => {
            Despliegue::Respuesta(Respuesta::resultado(id, json!({"tools": herramientas()})))
        }
        "tools/call" => {
            tools_call(
                estado,
                store,
                id,
                peticion.params.as_ref(),
                identidad.as_ref(),
            )
            .await
        }
        "resources/list" => Despliegue::Respuesta(Respuesta::resultado(id, recursos(catalogo))),
        "resources/templates/list" => {
            Despliegue::Respuesta(Respuesta::resultado(id, plantillas_de_recursos()))
        }
        "resources/read" => Despliegue::Respuesta(
            resources_read(store, catalogo, id, peticion.params.as_ref()).await,
        ),
        "prompts/list" => Despliegue::Respuesta(Respuesta::resultado(id, prompts())),
        "prompts/get" => Despliegue::Respuesta(prompts_get(catalogo, id, peticion.params.as_ref())),
        "skills/list" => Despliegue::Respuesta(Respuesta::resultado(id, skills_list(catalogo))),
        "skills/get" => Despliegue::Respuesta(skills_get(catalogo, id, peticion.params.as_ref())),
        otro => Despliegue::Respuesta(Respuesta::error(
            id,
            ERROR_METODO_DESCONOCIDO,
            format!("método desconocido: {otro}"),
        )),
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
        "elicitation": {"mode": MODO_ELICITACION},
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

/// La identidad de quien llama: la dice el transporte.
///
/// El Core no la inventa: la puerta —el Worker, el HTTP local, el stdio— la
/// trae, y el Core aplica los permisos del actor que dice la sesion.
///
/// Dos formas:
/// - `persona`: la persona que entro por el IdP. El id es el de Discord.
/// - `agente`: el agente que entra por el service token. El id es el del
///   cliente de Access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identidad {
    /// Quien llama: `persona` o `agente`.
    pub actor: String,
    /// La identidad: el id de Discord de la persona o el id del cliente.
    pub id: String,
}

impl Identidad {
    /// La identidad que dice un JSON: `{"actor": "persona", "id": "123456"}`.
    ///
    /// Es lo que pasa del transporte al Core: un texto, para que la puerta no
    /// dependa del protocolo.
    pub fn desde_json(texto: &str) -> Result<Identidad, String> {
        let valor: Value =
            serde_json::from_str(texto).map_err(|e| format!("la identidad no es JSON: {e}"))?;
        let objeto = valor
            .as_object()
            .ok_or_else(|| "la identidad no es un objeto".to_string())?;
        let actor = objeto
            .get("actor")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|actor| !actor.is_empty())
            .ok_or_else(|| "la identidad no dice quien llama".to_string())?;
        let id = objeto
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "la identidad no dice el id".to_string())?;
        Ok(Identidad {
            actor: actor.to_string(),
            id: id.trim().to_string(),
        })
    }

    /// El actor del dominio: el rol y la identidad de quien llama.
    ///
    /// La persona es `persona`, con su id de Discord. El agente es el OAS:
    /// el que consume el Core por MCP.
    pub fn actor_dominio(&self) -> Result<tickets::Actor, String> {
        let role = match self.actor.as_str() {
            "persona" => "persona",
            "agente" => "oas",
            otro => return Err(format!("actor desconocido en la identidad: {otro}")),
        };
        let id = if self.id.is_empty() {
            None
        } else {
            Some(self.id.clone())
        };
        if role == "persona" && id.is_none() {
            return Err("la identidad de la persona necesita su id".to_string());
        }
        Ok(tickets::Actor {
            role: role.to_string(),
            id,
            work_role: None,
        })
    }
}

/// El error de una tool: o son los argumentos, o es la regla del dominio.
#[derive(Debug)]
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

/// El handler de una tool: la operación del dominio, como un futuro.
///
/// El futuro va en una caja para que el handler sea un puntero a función: la
/// tabla de las tools es una lista, y cada tool tiene su operación. La
/// operación es asíncrona porque llama al dominio, y el dominio habla con la
/// base.
type HandlerTool<'a> = Pin<Box<dyn Future<Output = Result<Value, ErrorDeTool>> + 'a>>;

/// Una tool: su nombre, su descripción, su esquema y su handler.
struct Tool {
    /// El nombre: `ticket.open`.
    nombre: &'static str,
    /// La descripción: qué hace y cuándo.
    descripcion: &'static str,
    /// El esquema de la entrada.
    esquema: fn() -> Value,
    /// El handler: la entrada es lo que dice el llamador.
    handler: for<'a> fn(&'a Store, &'a Value, Option<&'a Identidad>) -> HandlerTool<'a>,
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
            nombre: "ticket.approve",
            descripcion: "Pide la aprobación de un ticket a la persona que corresponde, por elicitation: el Core pregunta y la identidad la asegura la sesión.",
            esquema: esquema_de_aprobar,
            handler: ticket_approve,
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
            nombre: "person.upsert",
            descripcion: "Registra a una persona: su id de Discord, su nombre, su rol y su equipo. Lo escribe el OAS.",
            esquema: esquema_de_persona,
            handler: person_upsert,
        },
        Tool {
            nombre: "project.upsert",
            descripcion: "Registra un proyecto: su nombre, su PO y su canal. Lo escribe el OAS.",
            esquema: esquema_de_proyecto,
            handler: project_upsert,
        },
        Tool {
            nombre: "project.member",
            descripcion: "Agrega o saca a una persona de un proyecto. Lo hace el OAS o el PO del proyecto.",
            esquema: esquema_de_miembro_de_proyecto,
            handler: project_member,
        },
        Tool {
            nombre: "team.upsert",
            descripcion: "Registra un equipo: su nombre y su líder. Lo escribe el OAS.",
            esquema: esquema_de_equipo,
            handler: team_upsert,
        },
        Tool {
            nombre: "team.member",
            descripcion: "Agrega o saca a una persona de un equipo. Lo hace el OAS o el líder del equipo.",
            esquema: esquema_de_miembro_de_equipo,
            handler: team_member,
        },
        Tool {
            nombre: "knowledge.ingest",
            descripcion: "Ingiere un documento: lo extrae con AnyDoc, lo versiona y guarda el resumen que escribiste. Devuelve el id y la versión.",
            esquema: esquema_de_ingerir,
            handler: knowledge_ingest,
        },
        Tool {
            nombre: "knowledge.query",
            descripcion: "Busca documentos por texto y por similitud: lo que dice el documento y lo que se parece. Solo lo que la sesión puede ver.",
            esquema: esquema_de_consultar,
            handler: knowledge_query,
        },
        Tool {
            nombre: "knowledge.get",
            descripcion: "Trae un documento: el vigente o una versión. Con «field», solo ese campo: el resumen, el contenido o el título.",
            esquema: esquema_de_traer,
            handler: knowledge_get,
        },
        Tool {
            nombre: "knowledge.render",
            descripcion: "Trae un documento como HTML con el theme: la misma página que se sirve para verlo.",
            esquema: esquema_de_renderizar,
            handler: knowledge_render,
        },
        Tool {
            nombre: "memory.query",
            descripcion: "Consulta la memoria compartida: el cuaderno del repositorio de la organizacion (memoria.jsonl). Busca por texto y devuelve lo que matchea, con el repo y la rama de donde salio. Solo lo de los proyectos de quien llama.",
            esquema: esquema_de_consultar_memoria,
            handler: memory_query,
        },
    ]
}

/// El `tools/call`: la operación, con su resultado.
///
/// La aprobación es la única operación que necesita el ida y vuelta: el Core
/// pregunta al cliente y espera su respuesta. Las demás contestan de una.
async fn tools_call(
    estado: &mut Estado,
    store: &Store,
    id: Value,
    params: Option<&Value>,
    identidad: Option<&Identidad>,
) -> Despliegue {
    let Some(params) = params else {
        return Despliegue::Respuesta(Respuesta::error(
            id,
            ERROR_PARAMETROS_INVALIDOS,
            "faltan los parámetros",
        ));
    };
    let nombre = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let argumentos = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    // La aprobación tiene su propio camino: pregunta y espera.
    if nombre == "ticket.approve" {
        return match pedir_aprobacion(estado, store, &argumentos, id.clone(), identidad).await {
            Ok(despliegue) => despliegue,
            Err(error) => Despliegue::Respuesta(respuesta_de_error(id, error)),
        };
    }
    let Some(tool) = herramientas_nombradas()
        .into_iter()
        .find(|tool| tool.nombre == nombre)
    else {
        return Despliegue::Respuesta(Respuesta::error(
            id,
            ERROR_PARAMETROS_INVALIDOS,
            format!("tool desconocida: {nombre}"),
        ));
    };
    match (tool.handler)(store, &argumentos, identidad).await {
        Ok(valor) => Despliegue::Respuesta(Respuesta::resultado(id, resultado_de_tool(valor))),
        Err(ErrorDeTool::Parametros(mensaje)) => {
            Despliegue::Respuesta(Respuesta::error(id, ERROR_PARAMETROS_INVALIDOS, mensaje))
        }
        Err(ErrorDeTool::Dominio(mensaje)) => {
            Despliegue::Respuesta(Respuesta::resultado(id, error_de_tool(mensaje)))
        }
    }
}

/// El resultado de una tool: el sobre que el protocolo espera.
fn resultado_de_tool(valor: Value) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": serde_json::to_string_pretty(&valor).unwrap_or_default(),
        }],
        "structuredContent": valor,
        "isError": false,
    })
}

/// El error de una tool: el mismo sobre, con `isError`.
fn error_de_tool(mensaje: impl Into<String>) -> Value {
    json!({
        "content": [{"type": "text", "text": mensaje.into()}],
        "isError": true,
    })
}

/// La respuesta de una tool que el dominio o el protocolo rechazaron.
fn respuesta_de_error(id: Value, error: ErrorDeTool) -> Respuesta {
    match error {
        ErrorDeTool::Parametros(mensaje) => {
            Respuesta::error(id, ERROR_PARAMETROS_INVALIDOS, mensaje)
        }
        ErrorDeTool::Dominio(mensaje) => Respuesta::resultado(id, error_de_tool(mensaje)),
    }
}

/// El actor de la llamada: el rol y la identidad que dice la sesión.
///
/// La identidad la porta la sesión —Discord, el IdP, la CLI local—, no el
/// agente: el Core aplica los permisos del actor que dice la sesión.
///
/// Si el transporte impone una identidad, manda ella: los argumentos de la
/// llamada son el override local, no la puerta.
fn actor_de(args: &Value, identidad: Option<&Identidad>) -> Result<tickets::Actor, ErrorDeTool> {
    if let Some(identidad) = identidad {
        return identidad.actor_dominio().map_err(param);
    }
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

/// El esquema de `ticket.approve`.
fn esquema_de_aprobar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del ticket: T-001"},
            "note": {"type": "string", "description": "por qué se aprueba: lo que la persona va a leer"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "el id de Discord de quien llama"},
        },
        "required": ["id"],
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

/// El esquema de `person.upsert`.
fn esquema_de_persona() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id de Discord: la identidad de la persona"},
            "name": {"type": "string", "description": "el nombre visible"},
            "role": {"type": "string", "description": "el rol de trabajo"},
            "team": {"type": "string", "description": "el equipo"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id", "name", "role"],
    })
}

/// El esquema de `project.upsert`.
fn esquema_de_proyecto() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del proyecto"},
            "name": {"type": "string", "description": "el nombre del proyecto"},
            "po": {"type": "string", "description": "el id de Discord del PO: tiene que estar en el roster"},
            "channel": {"type": "string", "description": "el id del canal de Discord del proyecto"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id", "name"],
    })
}

/// El esquema de `project.member`.
fn esquema_de_miembro_de_proyecto() -> Value {
    json!({
        "type": "object",
        "properties": {
            "project": {"type": "string", "description": "el proyecto"},
            "person": {"type": "string", "description": "el id de Discord de la persona"},
            "remove": {"type": "boolean", "description": "si lo saca en vez de agregarlo"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["project", "person"],
    })
}

/// El esquema de `team.upsert`.
fn esquema_de_equipo() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del equipo"},
            "name": {"type": "string", "description": "el nombre del equipo"},
            "lead": {"type": "string", "description": "el id de Discord del líder: tiene que estar en el roster"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id", "name"],
    })
}

/// El esquema de `team.member`.
fn esquema_de_miembro_de_equipo() -> Value {
    json!({
        "type": "object",
        "properties": {
            "team": {"type": "string", "description": "el equipo"},
            "person": {"type": "string", "description": "el id de Discord de la persona"},
            "remove": {"type": "boolean", "description": "si lo saca en vez de agregarlo"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["team", "person"],
    })
}

/// El esquema de `knowledge.ingest`.
fn esquema_de_ingerir() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {"type": "string", "description": "la ruta del archivo que se ingiere"},
            "summary": {"type": "string", "description": "el resumen: qué dice, en dos o tres frases"},
            "title": {"type": "string", "description": "el título del documento"},
            "source": {"type": "string", "description": "por dónde llegó: discord, email, archivo, web"},
            "source_ref": {"type": "string", "description": "la referencia de origen: el id del mensaje, la url o la ruta"},
            "project": {"type": "string", "description": "el proyecto al que pertenece"},
            "scope": {"type": "string", "description": "el ámbito: company (transversal) o project"},
            "sender": {"type": "string", "description": "quién lo mandó"},
            "received_at": {"type": "string", "description": "cuándo llegó"},
            "language": {"type": "string", "description": "el idioma del documento"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["path", "summary"],
    })
}

/// El esquema de `knowledge.query`.
fn esquema_de_consultar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "lo que se busca: por texto y por similitud"},
            "scope": {"type": "string", "description": "el ámbito: company o project"},
            "project": {"type": "string", "description": "el proyecto"},
            "source": {"type": "string", "description": "por dónde llegó el documento"},
            "since": {"type": "string", "description": "desde cuándo (inclusive)"},
            "until": {"type": "string", "description": "hasta cuándo (inclusive)"},
            "limit": {"type": "integer", "description": "cuántos documentos, como mucho"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["query"],
    })
}

/// El esquema de `knowledge.get`.
fn esquema_de_traer() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del documento: doc-..."},
            "version": {"type": "integer", "description": "la versión: si no se dice, la vigente"},
            "field": {"type": "string", "enum": ["summary", "content", "title"], "description": "el campo que se quiere"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id"],
    })
}

/// El esquema de `knowledge.render`.
fn esquema_de_renderizar() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "el id del documento: doc-..."},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
        "required": ["id"],
    })
}

/// El esquema de `memory.query`.
fn esquema_de_consultar_memoria() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "el texto que se busca; vacío: todo lo visible"},
            "project": {"type": "string", "description": "un proyecto: tiene que ser uno de los de quien llama"},
            "kind": {"type": "string", "enum": memoria::KINDS, "description": "el tipo de memoria"},
            "limit": {"type": "integer", "description": "cuántas memorias, como mucho"},
            "actor": {"type": "string", "enum": tickets::ACTORES, "description": "el rol de quien llama"},
            "as": {"type": "string", "description": "la identidad de quien llama"},
        },
    })
}

/// Abre un ticket: el mismo camino que el CLI.
fn ticket_open<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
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

        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor.clone())
            .await
            .map_err(dominio)?;
        // El permiso lo aplica el dominio: abrir un ticket es del OAS o de una
        // persona, y la persona solo en su proyecto y su rol.
        tickets::permiso_abrir(&ctx, &proyecto, &rol).map_err(dominio)?;

        // El ticket que este destraba: queda esperando al que se abre.
        let bloqueado = match opcional(args, "blocks") {
            Some(id) => {
                let otro = ticket_store::get(store, &id).await.map_err(dominio)?;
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

        let id = ticket_store::siguiente_id(store).await.map_err(dominio)?;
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
        ticket_store::crear(store, &ticket, &contrato, &actor, &extra)
            .await
            .map_err(dominio)?;
        if let Some(otro) = bloqueado {
            let nota = if nota.is_empty() {
                format!("queda esperando a {id}")
            } else {
                nota
            };
            ticket_store::esperar_a(store, &otro, &ticket, &actor, &nota)
                .await
                .map_err(dominio)?;
        }
        Ok(json!({
            "id": id,
            "state": "DRAFT",
            "version": ticket.version,
            "contract_hash": ticket.contract_hash,
        }))
    })
}

/// Valida un contrato: informa, no cambia nada.
fn ticket_validate<'a>(
    _store: &'a Store,
    args: &'a Value,
    _identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let contrato = requerido(args, "contract")?;
        let validacion = tickets::validar_contrato(&contrato);
        Ok(json!({
            "ok": validacion.ok,
            "faltantes": validacion.faltantes,
        }))
    })
}

/// Mueve un ticket: el mismo camino que el CLI.
fn ticket_transition<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let destino = requerido(args, "to")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor.clone())
            .await
            .map_err(dominio)?;
        let ticket = ticket_store::get(store, &id).await.map_err(dominio)?;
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
            ticket_store::tomar(store, &ticket, &actor).await
        } else {
            ticket_store::mover(store, &ticket, &destino, &actor, &nota).await
        };
        resultado.map_err(dominio)?;
        Ok(json!({
            "id": ticket.id,
            "state": destino,
            "previous_state": ticket.state,
        }))
    })
}

/// La aprobación, sin transporte: no hay a quién preguntar.
///
/// El camino sin sesión no puede sostener la ida y vuelta de la elicitation:
/// la aprobación va por el transporte que la sostiene. Nunca se aprueba sola.
fn ticket_approve<'a>(
    _store: &'a Store,
    _args: &'a Value,
    _identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        Err(dominio(
            "la aprobación se pide por elicitation: este transporte no la puede sostener",
        ))
    })
}

/// Comenta un ticket: el mismo camino que el CLI.
fn ticket_comment<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let nota = requerido(args, "note")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor.clone())
            .await
            .map_err(dominio)?;
        let ticket = ticket_store::get(store, &id).await.map_err(dominio)?;
        let Some(ticket) = ticket else {
            return Err(dominio(format!("no está el ticket {id}")));
        };
        tickets::permiso_comentar(&ctx, &ticket).map_err(dominio)?;
        ticket_store::comentario(store, &ticket, &actor, &nota)
            .await
            .map_err(dominio)?;
        Ok(json!({
            "id": ticket.id,
            "state": ticket.state,
            "comment": nota,
        }))
    })
}

/// Lista los tickets: los mismos filtros del CLI.
fn ticket_search<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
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
        let tickets = ticket_store::list(store, &filtros).await.map_err(dominio)?;
        let visibles: Vec<Value> = tickets
            .iter()
            .filter(|ticket| ctx.puede_ver(ticket))
            .take(limite)
            .map(ticket_de_json)
            .collect();
        Ok(json!({"tickets": visibles}))
    })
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
fn people_resolve<'a>(
    store: &'a Store,
    args: &'a Value,
    _identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let texto = requerido(args, "query")?;
        let buscada = texto.to_lowercase();
        let personas: Vec<Value> = tickets::buscar_personas(store, &texto)
            .await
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
            .await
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
            .await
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
    })
}

/// Registra a una persona: el mismo camino que el CLI.
fn person_upsert<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let nombre = requerido(args, "name")?;
        let rol = requerido(args, "role")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        // El permiso lo aplica el dominio: el roster lo escribe el OAS.
        roster::persona_upsert(
            &ctx,
            store,
            &id,
            &nombre,
            &rol,
            opcional(args, "team").as_deref(),
        )
        .await
        .map_err(dominio)?;
        Ok(json!({
            "id": id,
            "name": nombre,
            "role": rol,
        }))
    })
}

/// Registra un proyecto: el mismo camino que el CLI.
fn project_upsert<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let nombre = requerido(args, "name")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        roster::proyecto_upsert(
            &ctx,
            store,
            &id,
            &nombre,
            opcional(args, "po").as_deref(),
            opcional(args, "channel").as_deref(),
        )
        .await
        .map_err(dominio)?;
        Ok(json!({
            "id": id,
            "name": nombre,
        }))
    })
}

/// Agrega o saca a una persona de un proyecto.
fn project_member<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let proyecto = requerido(args, "project")?;
        let persona = requerido(args, "person")?;
        let quitar = args.get("remove").and_then(Value::as_bool).unwrap_or(false);
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        // El permiso lo aplica el dominio: el OAS o el PO del proyecto.
        roster::proyecto_miembro(&ctx, store, &proyecto, &persona, quitar)
            .await
            .map_err(dominio)?;
        Ok(json!({
            "project": proyecto,
            "person": persona,
            "member": !quitar,
        }))
    })
}

/// Registra un equipo: el mismo camino que el CLI.
fn team_upsert<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let nombre = requerido(args, "name")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        roster::equipo_upsert(&ctx, store, &id, &nombre, opcional(args, "lead").as_deref())
            .await
            .map_err(dominio)?;
        Ok(json!({
            "id": id,
            "name": nombre,
        }))
    })
}

/// Agrega o saca a una persona de un equipo.
fn team_member<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let equipo = requerido(args, "team")?;
        let persona = requerido(args, "person")?;
        let quitar = args.get("remove").and_then(Value::as_bool).unwrap_or(false);
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        // El permiso lo aplica el dominio: el OAS o el líder del equipo.
        roster::equipo_miembro(&ctx, store, &equipo, &persona, quitar)
            .await
            .map_err(dominio)?;
        Ok(json!({
            "team": equipo,
            "person": persona,
            "member": !quitar,
        }))
    })
}

/// Ingiere un documento: el mismo camino que el CLI.
fn knowledge_ingest<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let ruta = requerido(args, "path")?;
        let resumen = requerido(args, "summary")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor.clone())
            .await
            .map_err(dominio)?;
        let proyecto =
            opcional(args, "project").unwrap_or_else(|| conocimiento::SCOPE_COMPANY.to_string());
        let scope = opcional(args, "scope").unwrap_or_else(|| {
            if proyecto == conocimiento::SCOPE_COMPANY {
                conocimiento::SCOPE_COMPANY.to_string()
            } else {
                "project".to_string()
            }
        });
        // El permiso lo aplica el dominio: el OAS ingiere donde quiera; una
        // persona, en el proyecto donde está.
        match actor.role.as_str() {
            "oas" => {}
            "persona" => {
                if scope == conocimiento::SCOPE_COMPANY {
                    return Err(dominio(
                        "el ámbito transversal lo ingiere el OAS: no se puede desde una persona",
                    ));
                }
                if !ctx.en_proyecto(&proyecto) {
                    return Err(dominio(format!("no estás en el proyecto {proyecto}")));
                }
            }
            otro => {
                return Err(dominio(format!(
                    "la ingesta la hace el OAS o una persona del proyecto (no {otro})"
                )));
            }
        }

        let path = std::path::PathBuf::from(&ruta);
        if !path.is_file() {
            return Err(dominio(format!("no existe: {ruta}")));
        }
        let contenido = conocimiento::extraer(&path).map_err(dominio)?;

        let mut ingesta = conocimiento::Ingesta::nueva(&ruta, &resumen);
        ingesta.scope = scope;
        ingesta.proyecto = proyecto;
        ingesta.ingesta_por = actor.identidad();
        if let Some(titulo) = opcional(args, "title") {
            ingesta.titulo = titulo;
        }
        if let Some(origen) = opcional(args, "source") {
            ingesta.origen = origen;
        }
        if let Some(referencia) = opcional(args, "source_ref") {
            ingesta.referencia = referencia;
        }
        if let Some(emisor) = opcional(args, "sender") {
            ingesta.emisor = emisor;
        }
        if let Some(recibido) = opcional(args, "received_at") {
            ingesta.recibido = recibido;
        }
        if let Some(idioma) = opcional(args, "language") {
            ingesta.idioma = idioma;
        }

        // El embedding lo hace el motor de afuera: si no hay, el documento se
        // guarda igual y se busca por palabras.
        let fuente = conocimiento::fuente();
        let modelo = fuente.as_ref().map(|f| f.model()).unwrap_or_default();
        let embedding = match fuente.as_ref() {
            Some(f) => match conocimiento::vector(f, &contenido, false).await {
                Some(vector) => conocimiento::vector_como_valor(&vector),
                None => conocimiento::vector_vacio(),
            },
            None => conocimiento::vector_vacio(),
        };
        let resultado = conocimiento::guardar(store, &ingesta, &contenido, &embedding, &modelo)
            .await
            .map_err(dominio)?;
        Ok(match resultado {
            conocimiento::Resultado::Guardado { id, version } => {
                json!({"id": id, "version": version, "stored": true})
            }
            conocimiento::Resultado::Duplicado { id, version } => {
                json!({"id": id, "version": version, "stored": false})
            }
        })
    })
}

/// Busca documentos: por texto y por similitud.
fn knowledge_query<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let consulta = requerido(args, "query")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        let filtros = conocimiento::Filtros {
            scope: opcional(args, "scope"),
            proyecto: opcional(args, "project"),
            origen: opcional(args, "source"),
            desde: opcional(args, "since"),
            hasta: opcional(args, "until"),
        };
        let limite = limite_de(args);
        let fuente = conocimiento::fuente();
        let modelo = fuente.as_ref().map(|f| f.model()).unwrap_or_default();
        let embedding = match fuente.as_ref() {
            Some(f) => conocimiento::vector(f, &consulta, true).await,
            None => None,
        };
        let hits = conocimiento::buscar(
            store,
            &consulta,
            &filtros,
            limite,
            embedding.as_deref(),
            &modelo,
        )
        .await
        .map_err(dominio)?;
        // El ambito lo aplica el Core: quien llama solo ve lo que puede ver.
        let documentos: Vec<Value> = hits
            .iter()
            .filter(|hit| conocimiento::puede_ver(&ctx, &hit.scope, &hit.proyecto))
            .map(|hit| {
                json!({
                    "id": hit.id,
                    "version": hit.version,
                    "title": hit.titulo,
                    "summary": hit.resumen,
                    "score": hit.score,
                    "scope": hit.scope,
                    "project": hit.proyecto,
                })
            })
            .collect();
        Ok(json!({"documents": documentos}))
    })
}

/// Trae un documento: el vigente o una versión.
fn knowledge_get<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let version = args.get("version").and_then(Value::as_i64);
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        let Some(documento) = conocimiento::documento(store, &id, version)
            .await
            .map_err(dominio)?
        else {
            return Err(dominio(format!("no está el documento {id}")));
        };
        if !conocimiento::puede_ver(&ctx, &documento.scope, &documento.proyecto) {
            return Err(dominio(format!("no tenés permiso sobre el documento {id}")));
        }
        let mut valor = json!({
            "id": documento.id,
            "version": documento.version,
            "vigente": documento.vigente,
            "scope": documento.scope,
            "project": documento.proyecto,
            "title": documento.titulo,
            "summary": documento.resumen,
            "content_hash": documento.content_hash,
            "source": documento.origen,
            "source_ref": documento.referencia,
            "received_at": documento.recibido,
            "ingested_at": documento.ingesta_at,
            "ingested_by": documento.ingesta_por,
        });
        if let Some(campo) = opcional(args, "field") {
            let contenido = match campo.as_str() {
                "summary" => documento.resumen.clone(),
                "content" => documento.contenido.clone(),
                "title" => documento.titulo.clone(),
                otro => {
                    return Err(param(format!(
                        "campo desconocido: {otro} (valores: summary, content, title)"
                    )));
                }
            };
            if let Some(objeto) = valor.as_object_mut() {
                objeto.insert("value".to_string(), Value::from(contenido));
            }
        }
        Ok(valor)
    })
}

/// Trae un documento como HTML con el theme.
fn knowledge_render<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let id = requerido(args, "id")?;
        let actor = actor_de(args, identidad)?;
        let ctx = tickets::Contexto::nuevo(store, actor)
            .await
            .map_err(dominio)?;
        let Some(documento) = conocimiento::documento(store, &id, None)
            .await
            .map_err(dominio)?
        else {
            return Err(dominio(format!("no está el documento {id}")));
        };
        if !conocimiento::puede_ver(&ctx, &documento.scope, &documento.proyecto) {
            return Err(dominio(format!("no tenés permiso sobre el documento {id}")));
        }
        let html = conocimiento::renderizar(store, &id)
            .await
            .map_err(dominio)?;
        Ok(json!({
            "id": documento.id,
            "version": documento.version,
            "title": documento.titulo,
            "html": html,
        }))
    })
}

/// La sesion de la llamada: el actor y los proyectos que puede ver.
///
/// Los proyectos los deriva el Core de quien llama: el cliente pide, el Core
/// decide.
///
/// La identidad la impone el transporte: si la hay, arma la sesion con ella
/// y los argumentos de la llamada no mandan.
async fn sesion_de(
    store: &Store,
    args: &Value,
    identidad: Option<&Identidad>,
) -> Result<memoria::Sesion, ErrorDeTool> {
    let actor = actor_de(args, identidad)?;
    memoria::Sesion::de_actor(store, &actor)
        .await
        .map_err(dominio)
}

/// El limite de una lista: el que pide el cliente, con tope.
fn limite_de(args: &Value) -> usize {
    args.get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 200) as usize
}

/// El repositorio de la memoria: lo que declara la organizacion.
///
/// Sin declaracion, no hay memoria: el Core no adivina donde esta el
/// cuaderno.
fn repo_de_memoria(config: &crate::config::Configuracion) -> Result<memoria::Repositorio, String> {
    let gop = &config.gop;
    if gop.platform.trim().is_empty() || gop.repo.trim().is_empty() {
        return Err(
            "la organización no declara el repositorio de la memoria (gop.platform y gop.repo)"
                .to_string(),
        );
    }
    let path = if gop.path.trim().is_empty() {
        memoria::ARCHIVO.to_string()
    } else {
        gop.path.trim().to_string()
    };
    let branch = if gop.branch.trim().is_empty() {
        memoria::RAMA_POR_DEFECTO.to_string()
    } else {
        gop.branch.trim().to_string()
    };
    Ok(memoria::Repositorio {
        platform: gop.platform.trim().to_string(),
        repo: gop.repo.trim().to_string(),
        path,
        branch,
        token: gop.token.trim().to_string(),
        base: gop.url.trim().to_string(),
    })
}

/// Consulta la memoria compartida: el cuaderno del repositorio.
///
/// El Core baja el archivo, filtra por los proyectos de quien llama y busca
/// por texto. La respuesta dice de donde salio: el repo y la rama.
fn memory_query<'a>(
    store: &'a Store,
    args: &'a Value,
    identidad: Option<&'a Identidad>,
) -> HandlerTool<'a> {
    Box::pin(async move {
        let sesion = sesion_de(store, args, identidad).await?;
        let kind = opcional(args, "kind");
        if let Some(kind) = &kind {
            if !memoria::KINDS.contains(&kind.as_str()) {
                return Err(param(format!(
                    "tipo desconocido: {kind} (valores: {})",
                    memoria::KINDS.join(", ")
                )));
            }
        }
        let texto = opcional(args, "query").unwrap_or_default();
        let proyecto = opcional(args, "project");
        let limite = limite_de(args);
        let config = crate::config::cargar().map_err(dominio)?;
        let repo = repo_de_memoria(&config).map_err(dominio)?;
        let cuaderno = memoria::bajar(&repo).await.map_err(dominio)?;
        let consulta = memoria::consultar(
            &repo,
            &sesion,
            &texto,
            proyecto.as_deref(),
            kind.as_deref(),
            limite,
            &cuaderno,
        )
        .map_err(dominio)?;
        Ok(json!({
            "memories": consulta.memorias.iter().map(|memoria| memoria.a_json()).collect::<Vec<_>>(),
            "source": {
                "platform": consulta.plataforma,
                "repo": consulta.repo,
                "branch": consulta.rama,
                "path": consulta.ruta,
            },
            "skipped_lines": consulta.descartadas,
        }))
    })
}

// ---------------------------------------------------------------------------
// La elicitation: el Core pregunta y la persona responde.
// ---------------------------------------------------------------------------

/// La clave donde el cliente declara sus capacidades.
///
/// El cliente la manda en el `initialize`, en `_meta`.
pub const CLAVE_CAPACIDADES_CLIENTE: &str = "io.modelcontextprotocol/clientCapabilities";

/// El modo de la elicitation: el formulario.
pub const MODO_ELICITACION: &str = "form";

/// Lo que declaró el cliente: su sesión y lo que puede.
#[derive(Debug, Clone, Default)]
struct Cliente {
    /// El cliente declara la capacidad de elicitation.
    elicitation: bool,
    /// La identidad de la sesión del cliente, si la declara.
    sesion: Option<String>,
}

/// El estado del servidor entre peticiones.
///
/// La sesión del cliente y las aprobaciones que esperan su respuesta.
#[derive(Debug, Clone, Default)]
pub struct Estado {
    /// Lo que declaró el cliente.
    cliente: Cliente,
    /// Las aprobaciones que esperan la respuesta del cliente.
    pendientes: Vec<Aprobacion>,
    /// El contador de las peticiones de elicitation.
    secuencia: u64,
}

impl Estado {
    /// El estado nuevo: sin cliente y sin pendientes.
    pub fn nuevo() -> Estado {
        Estado::default()
    }
}

/// Una aprobación que espera la respuesta del cliente.
#[derive(Debug, Clone)]
struct Aprobacion {
    /// El id de la petición de elicitation: el que empareja la respuesta.
    elicitation_id: Value,
    /// El id de la tool call que pidió la aprobación.
    llamada_id: Value,
    /// El ticket que se aprueba.
    ticket_id: String,
    /// La versión del contrato que se aprueba.
    version: i64,
    /// La huella del contrato que se aprueba.
    hash: String,
    /// A quién se le pidió: la identidad de quien puede aprobar.
    objetivo: String,
}

/// Lo que sale del manejador: la respuesta, o la pregunta al cliente.
pub enum Despliegue {
    /// La respuesta: se escribe y se sigue.
    Respuesta(Respuesta),
    /// La pregunta: el transporte hace el ida y vuelta.
    Pregunta(Pregunta),
}

/// La pregunta al cliente: la petición de elicitation y la llamada que espera.
#[derive(Debug, Clone)]
pub struct Pregunta {
    /// La petición, tal como va por el cable.
    pub peticion: Peticion,
    /// El id de la tool call que la pidió.
    pub llamada: Value,
    /// El ticket que se quiere aprobar.
    pub ticket_id: String,
}

/// La negociación: lo que declara el cliente.
///
/// El cliente dice si puede responder una elicitation y quién es su sesión:
/// en `_meta`, bajo `io.modelcontextprotocol/clientCapabilities`.
fn negociar(estado: &mut Estado, peticion: &Peticion) {
    let capacidades = peticion
        .params
        .as_ref()
        .and_then(|params| params.get("_meta"))
        .and_then(|meta| meta.get(CLAVE_CAPACIDADES_CLIENTE))
        .or_else(|| {
            peticion
                .meta
                .as_ref()
                .and_then(|meta| meta.get(CLAVE_CAPACIDADES_CLIENTE))
        });
    let Some(capacidades) = capacidades else {
        return;
    };
    estado.cliente.elicitation = capacidades.get("elicitation").is_some();
    estado.cliente.sesion = capacidades
        .get("session")
        .and_then(|sesion| sesion.get("identity"))
        .and_then(Value::as_str)
        .filter(|valor| !valor.trim().is_empty())
        .map(|valor| valor.to_string());
}

/// Pide la aprobación de un ticket: la pregunta al cliente.
///
/// El Core no aprueba solo: pregunta a la persona que corresponde y espera su
/// respuesta. Sin la capacidad del cliente, la pregunta no se hace y la
/// operación falla: nunca un silencio que parezca una aprobación.
async fn pedir_aprobacion(
    estado: &mut Estado,
    store: &Store,
    args: &Value,
    llamada_id: Value,
    identidad: Option<&Identidad>,
) -> Result<Despliegue, ErrorDeTool> {
    // El cliente tiene que poder responder: si no, no hay aprobación.
    if !estado.cliente.elicitation {
        return Err(dominio(
            "el cliente no declara la capacidad elicitation: la aprobación no se puede pedir y no se aprueba sola",
        ));
    }
    let id = requerido(args, "id")?;
    let actor = actor_de(args, identidad)?;
    if actor.role != "oas" {
        return Err(dominio("pedir la aprobación es del OAS"));
    }
    let ctx = tickets::Contexto::nuevo(store, actor)
        .await
        .map_err(dominio)?;
    let Some(ticket) = ticket_store::get(store, &id).await.map_err(dominio)? else {
        return Err(dominio(format!("no está el ticket {id}")));
    };
    if !ctx.puede_ver(&ticket) {
        return Err(dominio(format!("no tenés permiso para ver el ticket {id}")));
    }
    if ticket.state != "DRAFT" {
        return Err(dominio(format!(
            "la aprobación se pide de un ticket en DRAFT (este está en {})",
            ticket.state
        )));
    }
    // La política manda: si el OAS lo puede aprobar solo, no hay nadie que
    // conteste.
    let policy = tickets::Policy::cargar();
    if policy.puede_autoaprobar(&ticket.kind, &ticket.risk) {
        return Err(dominio(format!(
            "por la política, un ticket de tipo {} y riesgo {} lo aprueba el OAS: no hay que preguntarle a una persona",
            ticket.kind, ticket.risk
        )));
    }
    // A quién se le pregunta: lo decide el dominio, no el agente.
    let aprobador = tickets::aprobador(store, &ctx, &ticket)
        .await
        .map_err(dominio)?;
    let motivo = opcional(args, "note").unwrap_or_default();
    let mut mensaje = format!(
        "Aprobar el ticket {}: {}. Tipo {}, riesgo {}. Se aprueba la versión {} del contrato, huella {}.",
        ticket.id, ticket.title, ticket.kind, ticket.risk, ticket.version, ticket.contract_hash
    );
    if !motivo.is_empty() {
        mensaje.push_str(&format!(" Motivo: {motivo}."));
    }
    estado.secuencia += 1;
    let elicitation_id = Value::from(format!("elic-{}", estado.secuencia));
    let peticion = Peticion {
        id: Some(elicitation_id.clone()),
        method: "elicitation/create".to_string(),
        params: Some(json!({
            "mode": MODO_ELICITACION,
            "message": mensaje,
            "requestedSchema": esquema_de_aprobacion(),
            "_meta": {
                "io.modelcontextprotocol/target": {
                    "person": aprobador.id,
                    "name": aprobador.nombre,
                    "role": aprobador.rol,
                    "ticket": ticket.id,
                    "contract_version": ticket.version,
                    "contract_hash": ticket.contract_hash,
                }
            }
        })),
        meta: None,
    };
    estado.pendientes.push(Aprobacion {
        elicitation_id,
        llamada_id: llamada_id.clone(),
        ticket_id: ticket.id.clone(),
        version: ticket.version,
        hash: ticket.contract_hash.clone(),
        objetivo: aprobador.id,
    });
    Ok(Despliegue::Pregunta(Pregunta {
        peticion,
        llamada: llamada_id,
        ticket_id: ticket.id,
    }))
}

/// El esquema de la respuesta: lo que la persona tiene que confirmar.
///
/// El ticket, la versión y la huella: lo que se aprueba, exacto. Y quién
/// aprueba: la identidad la asegura la sesión.
fn esquema_de_aprobacion() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ticket_id": {"type": "string", "description": "el ticket que se aprueba"},
            "contract_version": {"type": "integer", "description": "la versión del contrato que se aprueba"},
            "contract_hash": {"type": "string", "description": "la huella del contrato que se aprueba"},
            "approved_by": {"type": "string", "description": "el id de Discord de quien aprueba"},
            "confirmed": {"type": "boolean", "description": "confirmás que aprobás el contrato"},
        },
        "required": ["ticket_id", "contract_version", "contract_hash", "approved_by", "confirmed"],
    })
}

/// Aplica la respuesta del cliente a la elicitation que esperaba.
///
/// Devuelve la respuesta de la tool call que la pidió, si el id empareja con
/// una aprobación pendiente. Si no empareja, `None`: la línea no era una
/// respuesta a una pregunta del Core.
pub async fn responder_elicitacion(
    estado: &mut Estado,
    store: &Store,
    id: &Value,
    resultado: &Value,
) -> Option<Respuesta> {
    let pos = estado
        .pendientes
        .iter()
        .position(|pendiente| &pendiente.elicitation_id == id)?;
    let pendiente = estado.pendientes.remove(pos);
    Some(aplicar_respuesta(estado, store, &pendiente, resultado).await)
}

/// Lo que dice la respuesta: aceptar, rechazar o cancelar.
async fn aplicar_respuesta(
    estado: &mut Estado,
    store: &Store,
    pendiente: &Aprobacion,
    resultado: &Value,
) -> Respuesta {
    let accion = resultado
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let contenido = resultado.get("content").cloned().unwrap_or(Value::Null);
    match accion {
        "accept" => aceptar_aprobacion(estado, store, pendiente, &contenido).await,
        "decline" | "cancel" => {
            rechazar_aprobacion(estado, store, pendiente, &contenido, accion).await
        }
        otro => Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool(format!("acción de elicitation desconocida: {otro}")),
        ),
    }
}

/// La aprobación aceptada: el ticket se mueve y el evento dice quién.
///
/// El aprobador y el momento quedan en el evento, con la versión y la huella
/// del contrato que se aprueba.
async fn aceptar_aprobacion(
    estado: &mut Estado,
    store: &Store,
    pendiente: &Aprobacion,
    contenido: &Value,
) -> Respuesta {
    let aprobado_por = contenido
        .get("approved_by")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if aprobado_por.is_empty() {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool("la respuesta no dice quién aprobó: la identidad la asegura la sesión"),
        );
    }
    // La identidad de la sesión: la que declaró el cliente.
    if let Some(sesion) = &estado.cliente.sesion {
        if sesion != &aprobado_por {
            return Respuesta::resultado(
                pendiente.llamada_id.clone(),
                error_de_tool(format!(
                    "la identidad de la sesión ({sesion}) no es la de quien aprobó ({aprobado_por})"
                )),
            );
        }
    }
    // Solo contesta quien se le preguntó.
    if aprobado_por != pendiente.objetivo {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool(format!(
                "la aprobación se le pidió a {} y respondió {}",
                pendiente.objetivo, aprobado_por
            )),
        );
    }
    // La confirmación: sin ella no hay aprobación.
    if contenido.get("confirmed").and_then(Value::as_bool) != Some(true) {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool("la respuesta no confirma la aprobación"),
        );
    }
    // El ticket tiene que estar como estaba cuando se pidió.
    let Some(ticket) = ticket_store::get(store, &pendiente.ticket_id)
        .await
        .ok()
        .flatten()
    else {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool(format!("no está el ticket {}", pendiente.ticket_id)),
        );
    };
    if ticket.state != "DRAFT" {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool(format!(
                "el ticket {} ya no está en DRAFT (está en {})",
                ticket.id, ticket.state
            )),
        );
    }
    if ticket.version != pendiente.version || ticket.contract_hash != pendiente.hash {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool(
                "el contrato cambió mientras se pedía la aprobación: hay que volver a pedirla",
            ),
        );
    }
    // Las reglas: quien aprueba tiene que poder aprobarlo.
    let actor = tickets::Actor {
        role: "persona".to_string(),
        id: Some(aprobado_por.clone()),
        work_role: None,
    };
    let ctx = match tickets::Contexto::nuevo(store, actor.clone()).await {
        Ok(ctx) => ctx,
        Err(mensaje) => {
            return Respuesta::resultado(pendiente.llamada_id.clone(), error_de_tool(mensaje))
        }
    };
    if let Err(mensaje) = tickets::permiso_transicion(&ctx, &ticket, "APPROVED") {
        return Respuesta::resultado(pendiente.llamada_id.clone(), error_de_tool(mensaje));
    }
    let policy = tickets::Policy::cargar();
    if let Err(mensaje) = tickets::transicion(&ticket, "APPROVED", &actor, &policy) {
        return Respuesta::resultado(pendiente.llamada_id.clone(), error_de_tool(mensaje));
    }
    // El evento: el aprobador, el momento, la versión y la huella.
    let ahora = timestamp();
    let nota = format!("aprobado por {aprobado_por} (elicitation)");
    let extra = [
        ("approved_by", json!(aprobado_por)),
        ("approved_at", json!(ahora)),
        ("contract_version", json!(pendiente.version)),
        ("contract_hash", json!(pendiente.hash)),
    ];
    if let Err(mensaje) = ticket_store::escribir_evento(
        store,
        &ticket,
        "ticket_approved",
        "APPROVED",
        &actor,
        &nota,
        &extra,
    )
    .await
    {
        return Respuesta::resultado(pendiente.llamada_id.clone(), error_de_tool(mensaje));
    }
    Respuesta::resultado(
        pendiente.llamada_id.clone(),
        resultado_de_tool(json!({
            "id": ticket.id,
            "state": "APPROVED",
            "approved_by": aprobado_por,
            "approved_at": ahora,
            "contract_version": pendiente.version,
            "contract_hash": pendiente.hash,
        })),
    )
}

/// La aprobación rechazada: el ticket no se mueve y el intento queda.
///
/// El intento se registra como un evento del ticket, con quién y cuándo.
async fn rechazar_aprobacion(
    estado: &mut Estado,
    store: &Store,
    pendiente: &Aprobacion,
    contenido: &Value,
    accion: &str,
) -> Respuesta {
    // Quién respondió: el contenido, o la sesión del cliente.
    let quien = contenido
        .get("approved_by")
        .and_then(Value::as_str)
        .filter(|valor| !valor.trim().is_empty())
        .map(|valor| valor.to_string())
        .or_else(|| estado.cliente.sesion.clone())
        .unwrap_or_default();
    if quien.is_empty() {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool("la respuesta no dice quién respondió: el intento no se puede registrar"),
        );
    }
    let Some(ticket) = ticket_store::get(store, &pendiente.ticket_id)
        .await
        .ok()
        .flatten()
    else {
        return Respuesta::resultado(
            pendiente.llamada_id.clone(),
            error_de_tool(format!("no está el ticket {}", pendiente.ticket_id)),
        );
    };
    let actor = tickets::Actor {
        role: "persona".to_string(),
        id: Some(quien.clone()),
        work_role: None,
    };
    let nota = format!(
        "la aprobación de {} fue {} por {}: el ticket sigue en {}",
        ticket.id, accion, quien, ticket.state
    );
    if let Err(mensaje) = ticket_store::comentario(store, &ticket, &actor, &nota).await {
        return Respuesta::resultado(pendiente.llamada_id.clone(), error_de_tool(mensaje));
    }
    Respuesta::resultado(pendiente.llamada_id.clone(), error_de_tool(nota))
}

/// Las respuestas del cliente a las elicitaciones: van en el request
/// siguiente, en `inputResponses`.
fn input_responses(peticion: &Peticion) -> Option<&serde_json::Map<String, Value>> {
    peticion
        .params
        .as_ref()
        .and_then(|params| params.get("inputResponses"))
        .and_then(Value::as_object)
}

/// Aplica las respuestas del cliente que vienen en el request siguiente.
///
/// La respuesta va con el id del request que la trajo: el cliente la espera
/// ahí. Si ninguna empareja con una aprobación pendiente, la ida y vuelta no
/// se sostiene y se dice.
async fn responder_input_responses(
    estado: &mut Estado,
    store: &Store,
    respuestas: &serde_json::Map<String, Value>,
    id: Option<Value>,
) -> Respuesta {
    for (elicitation_id, resultado) in respuestas {
        let id_elicitacion = Value::from(elicitation_id.clone());
        if let Some(mut respuesta) =
            responder_elicitacion(estado, store, &id_elicitacion, resultado).await
        {
            if let Some(id) = id.clone() {
                respuesta.id = Some(id);
            }
            return respuesta;
        }
    }
    Respuesta::error(
        id.unwrap_or(Value::Null),
        ERROR_PARAMETROS_INVALIDOS,
        "la respuesta del cliente no corresponde a ninguna aprobación pendiente: por HTTP la aprobación va por el transporte con ida y vuelta",
    )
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
async fn resources_read(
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
            match ticket_completo(store, id_ticket).await {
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
async fn ticket_completo(store: &Store, id: &str) -> Result<Value, String> {
    let ticket = ticket_store::get(store, id).await?;
    let Some(ticket) = ticket else {
        return Err(format!("no está el ticket {id}"));
    };
    let contrato = ticket_store::contrato_texto(store, id)
        .await?
        .unwrap_or_default();
    let eventos: Vec<Value> = ticket_store::eventos_de(store, &format!("ticket:{id}"))
        .await?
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
    let bloqueos: Vec<Value> = ticket_store::bloqueos(store, id)
        .await?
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
    let bloquea: Vec<Value> = ticket_store::bloques_de(store, id)
        .await?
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
        async fn nueva(nombre: &str) -> BaseTemporal {
            let carpeta = std::env::temp_dir().join(format!(
                "prim-mcp-{nombre}-{}",
                crate::domain::store::unique()
            ));
            std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
            let ruta = carpeta.join("docs.db");
            let store = Store::open(&ruta.to_string_lossy()).expect("no se pudo abrir la base");
            store.migrate().await.expect("no se pudo crear el esquema");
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
    async fn llamar(store: &Store, catalogo: &Catalogo, metodo: &str, params: Value) -> Respuesta {
        let peticion = Peticion {
            id: Some(Value::from(1)),
            method: metodo.to_string(),
            params: Some(params),
            meta: None,
        };
        despachar(store, catalogo, &peticion, None).await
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
    async fn tool(store: &Store, catalogo: &Catalogo, nombre: &str, argumentos: Value) -> Value {
        let respuesta = llamar(
            store,
            catalogo,
            "tools/call",
            json!({"name": nombre, "arguments": argumentos}),
        )
        .await;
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
    async fn tool_rechazada(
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
        )
        .await;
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
        crate::bloquear(async {
            let base = BaseTemporal::nueva("initialize").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(&base.store, &catalogo, "initialize", json!({})).await;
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
        })
    }

    #[test]
    fn el_servidor_descubre_las_capacidades_y_la_extension() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("discover").await;
            let catalogo = Catalogo::embebido();
            let valor =
                resultado(&llamar(&base.store, &catalogo, "server/discover", json!({})).await);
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
        })
    }

    #[test]
    fn las_tools_declaran_su_esquema() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("tools").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(&llamar(&base.store, &catalogo, "tools/list", json!({})).await);
            let tools = valor
                .get("tools")
                .and_then(Value::as_array)
                .expect("la lista de tools");
            assert_eq!(tools.len(), 17);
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
                    "ticket.approve",
                    "ticket.comment",
                    "ticket.search",
                    "people.resolve",
                    "person.upsert",
                    "project.upsert",
                    "project.member",
                    "team.upsert",
                    "team.member",
                    "knowledge.ingest",
                    "knowledge.query",
                    "knowledge.get",
                    "knowledge.render",
                    "memory.query",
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
        })
    }

    #[test]
    fn un_tools_call_invalido_da_el_error_de_protocolo() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("tool-invalida").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(
                &base.store,
                &catalogo,
                "tools/call",
                json!({"name": "ticket.inventada", "arguments": {}}),
            )
            .await;
            let error = respuesta.error.expect("hay error");
            assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
            assert!(
                error.mensaje.contains("ticket.inventada"),
                "{}",
                error.mensaje
            );
        })
    }

    #[test]
    fn un_metodo_desconocido_da_el_error_de_protocolo() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("metodo-invalido").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(&base.store, &catalogo, "inventado", json!({})).await;
            let error = respuesta.error.expect("hay error");
            assert_eq!(error.codigo, ERROR_METODO_DESCONOCIDO);
        })
    }

    #[test]
    fn la_notificacion_no_se_responde() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("notificacion").await;
            let catalogo = Catalogo::embebido();
            let peticion = Peticion {
                id: None,
                method: "notifications/initialized".to_string(),
                params: None,
                meta: None,
            };
            let respuesta = despachar(&base.store, &catalogo, &peticion, None).await;
            assert!(!respuesta.hay_respuesta());
        })
    }

    #[test]
    fn abrir_un_ticket_por_mcp() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("abrir").await;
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
                )
                .await;
                assert_eq!(valor.get("id").and_then(Value::as_str), Some("T-001"));
                assert_eq!(valor.get("state").and_then(Value::as_str), Some("DRAFT"));
                // Y el ticket está en la base, con su evento de apertura.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
                assert_eq!(ticket.version, 1);
            })
        })
    }

    #[test]
    fn un_ticket_de_codigo_no_lo_aproba_el_oas() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("aprobar").await;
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
                )
                .await;
                let rechazado = tool_rechazada(
                    &base.store,
                    &catalogo,
                    "ticket.transition",
                    json!({"id": "T-001", "to": "APPROVED", "actor": "oas"}),
                )
                .await;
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
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
            })
        })
    }

    #[test]
    fn transicionar_un_ticket_por_mcp() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("transicionar").await;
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
                )
                .await;
                let valor = tool(
                    &base.store,
                    &catalogo,
                    "ticket.transition",
                    json!({"id": "T-001", "to": "NEEDS_INFO", "actor": "oas"}),
                )
                .await;
                assert_eq!(
                    valor.get("state").and_then(Value::as_str),
                    Some("NEEDS_INFO")
                );
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "NEEDS_INFO");
            })
        })
    }

    #[test]
    fn comentar_un_ticket_por_mcp() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("comentar").await;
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
                )
                .await;
                tool(
                    &base.store,
                    &catalogo,
                    "ticket.comment",
                    json!({"id": "T-001", "note": "falta la prueba", "actor": "oas"}),
                )
                .await;
                let eventos = ticket_store::eventos_de(&base.store, "ticket:T-001")
                    .await
                    .expect("lee");
                assert!(eventos
                    .iter()
                    .any(|evento| evento.kind == "ticket_commented"));
                // El comentario no mueve el estado.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
            })
        })
    }

    #[test]
    fn buscar_tickets_por_mcp() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("buscar").await;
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
            )
            .await;
            let valor = tool(
                &base.store,
                &catalogo,
                "ticket.search",
                json!({"state": "DRAFT", "project": "alpha"}),
            )
            .await;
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
            )
            .await;
            assert!(valor
                .get("tickets")
                .and_then(Value::as_array)
                .expect("la lista")
                .is_empty());
        })
    }

    #[test]
    fn validar_un_contrato_por_mcp() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("validar").await;
            let catalogo = Catalogo::embebido();
            let valor = tool(
                &base.store,
                &catalogo,
                "ticket.validate",
                json!({"contract": CONTRATO}),
            )
            .await;
            assert_eq!(valor.get("ok").and_then(Value::as_bool), Some(false));
            let faltantes = valor
                .get("faltantes")
                .and_then(Value::as_array)
                .expect("los faltantes");
            assert!(!faltantes.is_empty());
        })
    }

    #[test]
    fn resolver_una_persona_del_roster_por_mcp() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("roster").await;
                let catalogo = Catalogo::embebido();
                tickets::buscar_personas(&base.store, "ana")
                    .await
                    .expect("busca");
                ticket_store::upsert_persona(&base.store, "111", "Ana", "developer", Some("core"))
                    .await
                    .expect("no se pudo escribir");
                let valor = tool(
                    &base.store,
                    &catalogo,
                    "people.resolve",
                    json!({"query": "ana"}),
                )
                .await;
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
            })
        })
    }

    #[test]
    fn los_cuatro_recursos_se_leen() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("recursos").await;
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
            )
            .await;

            // La política: sale de las constantes del código.
            let valor = resultado(
                &llamar(
                    &base.store,
                    &catalogo,
                    "resources/read",
                    json!({"uri": "policy://tickets"}),
                )
                .await,
            );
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
                let valor = resultado(
                    &llamar(
                        &base.store,
                        &catalogo,
                        "resources/read",
                        json!({"uri": uri}),
                    )
                    .await,
                );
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
            let valor = resultado(
                &llamar(
                    &base.store,
                    &catalogo,
                    "resources/read",
                    json!({"uri": "ticket://T-001"}),
                )
                .await,
            );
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
        })
    }

    // -----------------------------------------------------------------------
    // La memoria: la consulta del cuaderno, por MCP.
    // -----------------------------------------------------------------------

    #[test]
    fn la_memoria_se_consulta_y_no_se_escribe() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("memoria-query").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(&llamar(&base.store, &catalogo, "tools/list", json!({})).await);
            let tools = valor
                .get("tools")
                .and_then(Value::as_array)
                .expect("la lista de tools");
            let nombres: Vec<&str> = tools
                .iter()
                .filter_map(|tool| tool.get("name").and_then(Value::as_str))
                .collect();
            assert!(nombres.contains(&"memory.query"), "{nombres:?}");
            for idolo in [
                "memory.remember",
                "memory.recall",
                "memory.list",
                "memory.publish",
                "memory.forget",
            ] {
                assert!(!nombres.contains(&idolo), "{nombres:?}");
            }
        })
    }

    #[test]
    fn un_tipo_desconocido_se_rechaza() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("memoria-tipo").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(
                &base.store,
                &catalogo,
                "tools/call",
                json!({
                    "name": "memory.query",
                    "arguments": {"query": "Turso", "kind": "inventado", "actor": "oas"},
                }),
            )
            .await;
            let error = respuesta.error.expect("hay error");
            assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
            assert!(error.mensaje.contains("inventado"), "{}", error.mensaje);
        })
    }

    #[test]
    fn el_repositorio_de_la_memoria_lo_declara_la_organizacion() {
        let config = crate::config::Configuracion::default();
        let error = repo_de_memoria(&config).expect_err("sin declaracion deberia fallar");
        assert!(error.contains("gop"), "{error}");
        let config = crate::config::Configuracion {
            gop: crate::config::Gop {
                platform: "github".to_string(),
                repo: "acme/prim".to_string(),
                path: String::new(),
                branch: String::new(),
                token: "secreto".to_string(),
                url: String::new(),
            },
            ..Default::default()
        };
        let repo = repo_de_memoria(&config).expect("repo");
        assert_eq!(repo.platform, "github");
        assert_eq!(repo.repo, "acme/prim");
        // Sin declaracion, los valores por defecto del canon.
        assert_eq!(repo.path, memoria::ARCHIVO);
        assert_eq!(repo.branch, memoria::RAMA_POR_DEFECTO);
    }

    #[test]
    fn un_recurso_desconocido_da_el_error_de_protocolo() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("recurso-invalido").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(
                &base.store,
                &catalogo,
                "resources/read",
                json!({"uri": "inventado://x"}),
            )
            .await;
            let error = respuesta.error.expect("hay error");
            assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
        })
    }

    #[test]
    fn el_prompt_de_la_entrevista() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("prompt").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(
                &llamar(
                    &base.store,
                    &catalogo,
                    "prompts/get",
                    json!({"name": "interview"}),
                )
                .await,
            );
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
        })
    }

    #[test]
    fn las_cuatro_skills_se_listan_con_su_manifiesto() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("skills-list").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(&llamar(&base.store, &catalogo, "skills/list", json!({})).await);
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
        })
    }

    #[test]
    fn el_digest_publicado_es_el_del_archivo_servido() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("skills-digest").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(&llamar(&base.store, &catalogo, "skills/list", json!({})).await);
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
                let valor = resultado(
                    &llamar(
                        &base.store,
                        &catalogo,
                        "resources/read",
                        json!({"uri": uri}),
                    )
                    .await,
                );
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
        })
    }

    #[test]
    fn el_skill_md_servido_trae_el_frontmatter() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("skills-read").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(
                &llamar(
                    &base.store,
                    &catalogo,
                    "resources/read",
                    json!({"uri": "skill://ticket/SKILL.md"}),
                )
                .await,
            );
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
        })
    }

    #[test]
    fn una_skill_se_trae_por_su_uri() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("skills-get").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(
                &llamar(
                    &base.store,
                    &catalogo,
                    "skills/get",
                    json!({"uri": "skill://grilling/SKILL.md"}),
                )
                .await,
            );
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
        })
    }

    #[test]
    fn una_uri_de_skill_desconocida_da_el_error_de_protocolo() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("skills-invalida").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(
                &base.store,
                &catalogo,
                "skills/get",
                json!({"uri": "skill://inventada/SKILL.md"}),
            )
            .await;
            let error = respuesta.error.expect("hay error");
            assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
        })
    }

    /// El canon se anuncia como recurso normal: uno por skill, para el
    /// cliente que no habla la extension de skills.
    #[test]
    fn los_recursos_del_canon_se_anuncian() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("canon-list").await;
            let catalogo = Catalogo::embebido();
            let valor =
                resultado(&llamar(&base.store, &catalogo, "resources/list", json!({})).await);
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
        })
    }

    /// El canon se lee por su URI de recurso: el mismo texto que la
    /// extension de skills sirve.
    #[test]
    fn el_canon_se_trae_por_su_uri_de_recurso() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("canon-read").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(
                &llamar(
                    &base.store,
                    &catalogo,
                    "resources/read",
                    json!({"uri": "prim://canon/ticket"}),
                )
                .await,
            );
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
        })
    }

    /// Un canon que no existe da el error de protocolo.
    #[test]
    fn un_canon_desconocido_da_el_error_de_protocolo() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("canon-invalido").await;
            let catalogo = Catalogo::embebido();
            let respuesta = llamar(
                &base.store,
                &catalogo,
                "resources/read",
                json!({"uri": "prim://canon/inventada"}),
            )
            .await;
            let error = respuesta.error.expect("hay error");
            assert_eq!(error.codigo, ERROR_PARAMETROS_INVALIDOS);
        })
    }

    // -----------------------------------------------------------------------
    // El conocimiento: los documentos, por MCP.
    // -----------------------------------------------------------------------

    /// Un documento que AnyDoc sabe leer: un CSV.
    fn documento_en(carpeta: &Path, nombre: &str, contenido: &str) -> PathBuf {
        let ruta = carpeta.join(nombre);
        std::fs::write(&ruta, contenido).expect("no se pudo escribir el documento");
        ruta
    }

    /// El contenido de una consulta, como texto.
    async fn consultar(store: &Store, sql: &str) -> String {
        store
            .query(sql, &[])
            .await
            .expect("consulta")
            .iter()
            .map(|fila| {
                fila.iter()
                    .map(|valor| valor.as_str().unwrap_or_default().to_string())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn ingerir_y_consultar_un_documento_por_mcp() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("conocimiento").await;
            let catalogo = Catalogo::embebido();
            let ruta = documento_en(
                &base.carpeta,
                "nota.csv",
                "titulo,texto\nNota,La venta de la casa\n",
            );
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.ingest",
                json!({
                    "path": ruta.to_string_lossy(),
                    "summary": "La venta de la casa.",
                    "title": "La venta",
                    "source": "discord",
                    "source_ref": "mensaje-42",
                }),
            )
            .await;
            let id = valor
                .get("id")
                .and_then(Value::as_str)
                .expect("el id")
                .to_string();
            assert_eq!(valor.get("version").and_then(Value::as_i64), Some(1));

            // El documento se busca por sus palabras.
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.query",
                json!({"query": "venta"}),
            )
            .await;
            let documentos = valor
                .get("documents")
                .and_then(Value::as_array)
                .expect("los documentos");
            assert_eq!(documentos.len(), 1);
            assert_eq!(
                documentos[0].get("id").and_then(Value::as_str),
                Some(id.as_str())
            );

            // Y se trae con su contenido.
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.get",
                json!({"id": id, "field": "summary"}),
            )
            .await;
            assert_eq!(
                valor.get("value").and_then(Value::as_str),
                Some("La venta de la casa.")
            );

            // El mismo contenido no crea una versión nueva.
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.ingest",
                json!({
                    "path": ruta.to_string_lossy(),
                    "summary": "La venta de la casa.",
                    "source_ref": "mensaje-42",
                }),
            )
            .await;
            assert_eq!(valor.get("stored").and_then(Value::as_bool), Some(false));
            assert_eq!(valor.get("version").and_then(Value::as_i64), Some(1));
        })
    }

    #[test]
    fn el_render_por_mcp_devuelve_el_html_del_documento() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("render").await;
            let catalogo = Catalogo::embebido();
            let ruta = documento_en(
                &base.carpeta,
                "nota.csv",
                "titulo,texto\nNota,La venta de la casa\n",
            );
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.ingest",
                json!({"path": ruta.to_string_lossy(), "summary": "La venta de la casa."}),
            )
            .await;
            let id = valor
                .get("id")
                .and_then(Value::as_str)
                .expect("el id")
                .to_string();

            let respuesta = llamar(
                &base.store,
                &catalogo,
                "tools/call",
                json!({"name": "knowledge.render", "arguments": {"id": id}}),
            )
            .await;
            let valor = resultado(&respuesta);
            if valor.get("isError").and_then(Value::as_bool) == Some(true) {
                // Sin el motor visual instalado, el error lo dice: no hay HTML.
                let texto = valor
                    .get("content")
                    .and_then(Value::as_array)
                    .and_then(|c| c.first())
                    .and_then(|c| c.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                assert!(texto.contains("visual"), "{texto}");
                return;
            }
            let html = valor
                .get("structuredContent")
                .and_then(|v| v.get("html"))
                .and_then(Value::as_str)
                .expect("el html");
            assert!(html.contains("<html"), "{html}");
            assert!(html.contains("La venta de la casa"), "{html}");
        })
    }

    #[test]
    fn una_persona_solo_ve_los_documentos_de_su_proyecto() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("ambito").await;
            let catalogo = Catalogo::embebido();
            // El roster: dos personas y un proyecto con su PO.
            ticket_store::upsert_persona(&base.store, "111", "Ana", "developer", Some("core"))
                .await
                .expect("persona");
            ticket_store::upsert_persona(&base.store, "222", "Beto", "developer", Some("core"))
                .await
                .expect("persona");
            ticket_store::upsert_proyecto(&base.store, "alpha", "Alpha", Some("111"), None)
                .await
                .expect("proyecto");
            let ruta = documento_en(
                &base.carpeta,
                "nota.csv",
                "titulo,texto\nNota,La venta de la casa\n",
            );
            tool(
                &base.store,
                &catalogo,
                "knowledge.ingest",
                json!({
                    "path": ruta.to_string_lossy(),
                    "summary": "La venta de la casa.",
                    "project": "alpha",
                }),
            )
            .await;

            // La persona del proyecto lo ve.
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.query",
                json!({"query": "venta", "actor": "persona", "as": "111"}),
            )
            .await;
            assert_eq!(
                valor
                    .get("documents")
                    .and_then(Value::as_array)
                    .expect("los documentos")
                    .len(),
                1
            );

            // La que no está, no.
            let valor = tool(
                &base.store,
                &catalogo,
                "knowledge.query",
                json!({"query": "venta", "actor": "persona", "as": "222"}),
            )
            .await;
            assert!(valor
                .get("documents")
                .and_then(Value::as_array)
                .expect("los documentos")
                .is_empty());
        })
    }

    #[test]
    fn el_roster_se_escribe_por_mcp() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("roster-mcp").await;
            let catalogo = Catalogo::embebido();
            tool(
                &base.store,
                &catalogo,
                "person.upsert",
                json!({"id": "111", "name": "Ana", "role": "developer", "team": "core"}),
            )
            .await;
            tool(
                &base.store,
                &catalogo,
                "project.upsert",
                json!({"id": "alpha", "name": "Proyecto Alpha", "po": "111", "channel": "c1"}),
            )
            .await;
            tool(
                &base.store,
                &catalogo,
                "project.member",
                json!({"project": "alpha", "person": "111"}),
            )
            .await;
            tool(
                &base.store,
                &catalogo,
                "team.upsert",
                json!({"id": "core", "name": "Equipo Core", "lead": "111"}),
            )
            .await;
            tool(
                &base.store,
                &catalogo,
                "team.member",
                json!({"team": "core", "person": "111"}),
            )
            .await;

            // El roster vive en las dimensiones del core.
            let persona = consultar(
                &base.store,
                "SELECT kind, name, feature_json FROM entities WHERE entity_id = 'worker:111'",
            )
            .await;
            assert!(persona.contains("Ana"), "{persona}");
            assert!(persona.contains("developer"), "{persona}");
            let proyecto = consultar(
                &base.store,
                "SELECT kind, feature_json FROM entities WHERE entity_id = 'project:alpha'",
            )
            .await;
            assert!(proyecto.contains("111"), "{proyecto}");
            let equipo = consultar(
                &base.store,
                "SELECT kind, feature_json FROM entities WHERE entity_id = 'team:core'",
            )
            .await;
            assert!(equipo.contains("111"), "{equipo}");
        })
    }

    #[test]
    fn el_roster_no_lo_escribe_una_persona() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("roster-permiso").await;
            let catalogo = Catalogo::embebido();
            let rechazado = tool_rechazada(
            &base.store,
            &catalogo,
            "person.upsert",
            json!({"id": "111", "name": "Ana", "role": "developer", "actor": "persona", "as": "111"}),
        ).await;
            let texto = rechazado
                .get("content")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(|c| c.get("text"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            assert!(texto.contains("OAS"), "{texto}");
            // Y no se escribió nada.
            let personas = consultar(
                &base.store,
                "SELECT entity_id FROM entities WHERE kind = 'worker'",
            )
            .await;
            assert!(personas.trim().is_empty(), "{personas}");
        })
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
    async fn cli(dsn: &str, home: &str, args: &[&str]) -> (i32, String) {
        match binario_docs() {
            Some(binario) => correr_docs(&binario, dsn, home, args),
            None => {
                let argumentos: Vec<String> = args.iter().map(|a| a.to_string()).collect();
                let anterior = std::env::var("PRIM_DOCS_DSN").ok();
                let anterior_home = std::env::var("HOME").ok();
                std::env::set_var("PRIM_DOCS_DSN", dsn);
                std::env::set_var("HOME", home);
                let codigo = tickets::command_ticket(&argumentos).await;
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
        crate::bloquear(async {
            crate::bloquear(async {
                let catalogo = Catalogo::embebido();
                let base_cli = BaseTemporal::nueva("paridad-cli").await;
                let base_mcp = BaseTemporal::nueva("paridad-mcp").await;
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
                )
                .await;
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
                )
                .await;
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
                )
                .await;
                assert_eq!(codigo, 0);
                let valor = tool(
                    &base_mcp.store,
                    &catalogo,
                    "ticket.transition",
                    json!({"id": "T-001", "to": "NEEDS_INFO", "actor": "oas"}),
                )
                .await;
                assert_eq!(
                    valor.get("state").and_then(Value::as_str),
                    Some("NEEDS_INFO")
                );

                // El estado en la base es el mismo en las dos.
                let por_cli = ticket_store::get(&base_cli.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                let por_mcp = ticket_store::get(&base_mcp.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(por_cli.state, por_mcp.state);
                assert_eq!(por_cli.version, por_mcp.version);
                assert_eq!(por_cli.contract_hash, por_mcp.contract_hash);
                // El instante de la creación no se compara: son dosbase distintas.
                assert!(!por_cli.created_at.is_empty());
            })
        })
    }

    /// Corre el binario del CLI y devuelve su código y su salida.
    fn correr_docs(binario: &Path, dsn: &str, home: &str, args: &[&str]) -> (i32, String) {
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

    /// Corre el CLI de los documentos y del roster: el binario de verdad.
    ///
    /// Sin el binario no hay paridad que probar: el CLI es el cliente del
    /// Core y hay que correrlo.
    fn cli_docs(dsn: &str, home: &str, args: &[&str]) -> (i32, String) {
        let Some(binario) = binario_docs() else {
            panic!("el binario `docs` no está: la paridad se prueba contra el CLI de verdad");
        };
        correr_docs(&binario, dsn, home, args)
    }

    #[test]
    fn el_mcp_y_el_cli_dejan_el_mismo_documento() {
        crate::bloquear(async {
            let catalogo = Catalogo::embebido();
            let base_cli = BaseTemporal::nueva("paridad-doc-cli").await;
            let base_mcp = BaseTemporal::nueva("paridad-doc-mcp").await;
            // El mismo archivo para los dos: el id del documento sale de la
            // referencia de origen.
            let ruta = documento_en(
                &base_cli.carpeta,
                "nota.csv",
                "titulo,texto\nNota,La venta de la casa\n",
            );
            let dsn = base_cli.ruta().to_string_lossy().to_string();
            let home = base_cli.carpeta.to_string_lossy().to_string();

            // El CLI ingiere.
            let (codigo, salida) = cli_docs(
                &dsn,
                &home,
                &[
                    "ingest",
                    &ruta.to_string_lossy(),
                    "--summary",
                    "La venta de la casa.",
                    "--source-ref",
                    "mensaje-42",
                ],
            );
            assert_eq!(codigo, 0, "{salida}");

            // El MCP ingiere el mismo documento.
            let valor = tool(
                &base_mcp.store,
                &catalogo,
                "knowledge.ingest",
                json!({
                    "path": ruta.to_string_lossy(),
                    "summary": "La venta de la casa.",
                    "source_ref": "mensaje-42",
                }),
            )
            .await;
            let id = valor
                .get("id")
                .and_then(Value::as_str)
                .expect("el id")
                .to_string();

            // La misma línea: el mismo documento y la misma versión.
            assert_eq!(salida.trim(), format!("{id} v1"));

            // Y el estado en las dos bases es el mismo.
            let por_cli = consultar(
                &base_cli.store,
                "SELECT id, version, summary FROM documents",
            )
            .await;
            let por_mcp = consultar(
                &base_mcp.store,
                "SELECT id, version, summary FROM documents",
            )
            .await;
            assert_eq!(por_cli, por_mcp);
            assert!(por_cli.contains("La venta de la casa."), "{por_cli}");
        })
    }

    #[test]
    fn el_mcp_y_el_cli_dejan_el_mismo_roster() {
        crate::bloquear(async {
            let catalogo = Catalogo::embebido();
            let base_cli = BaseTemporal::nueva("paridad-roster-cli").await;
            let base_mcp = BaseTemporal::nueva("paridad-roster-mcp").await;
            let dsn = base_cli.ruta().to_string_lossy().to_string();
            let home = base_cli.carpeta.to_string_lossy().to_string();

            // El CLI registra a la persona.
            let (codigo, salida) = cli_docs(
                &dsn,
                &home,
                &[
                    "person",
                    "add",
                    "--id",
                    "111",
                    "--name",
                    "Ana",
                    "--role",
                    "developer",
                    "--team",
                    "core",
                ],
            );
            assert_eq!(codigo, 0, "{salida}");

            // El MCP registra lo mismo.
            let valor = tool(
                &base_mcp.store,
                &catalogo,
                "person.upsert",
                json!({"id": "111", "name": "Ana", "role": "developer", "team": "core"}),
            )
            .await;
            assert_eq!(valor.get("id").and_then(Value::as_str), Some("111"));

            // La misma línea del CLI.
            assert_eq!(salida.trim(), "persona 111: Ana (developer)");

            // Y la misma fila en las dos bases.
            let por_cli = consultar(
                &base_cli.store,
                "SELECT entity_id, name, feature_json FROM entities WHERE entity_id = 'worker:111'",
            )
            .await;
            let por_mcp = consultar(
                &base_mcp.store,
                "SELECT entity_id, name, feature_json FROM entities WHERE entity_id = 'worker:111'",
            )
            .await;
            assert_eq!(por_cli, por_mcp);
            assert!(por_cli.contains("Ana"), "{por_cli}");
        })
    }

    // -----------------------------------------------------------------------
    // La elicitation: el Core pregunta y la persona responde.
    // -----------------------------------------------------------------------

    /// El roster mínimo: Ana es la PO del proyecto y la líder del equipo.
    async fn roster(store: &Store) {
        ticket_store::upsert_persona(store, "111", "Ana", "developer", Some("core"))
            .await
            .expect("no se pudo escribir la persona");
        ticket_store::upsert_proyecto(store, "alpha", "Alfa", Some("111"), None)
            .await
            .expect("no se pudo escribir el proyecto");
        ticket_store::upsert_equipo(store, "core", "Nucleo", Some("111"))
            .await
            .expect("no se pudo escribir el equipo");
    }

    /// Llama a un método del MCP con estado: lo que hacen los transportes.
    async fn llamar_con_estado(
        estado: &mut Estado,
        store: &Store,
        catalogo: &Catalogo,
        metodo: &str,
        params: Value,
    ) -> Despliegue {
        let peticion = Peticion {
            id: Some(Value::from(1)),
            method: metodo.to_string(),
            params: Some(params),
            meta: None,
        };
        despachar_con_estado(estado, store, catalogo, &peticion, None).await
    }

    /// El cliente declara que puede responder una elicitation.
    async fn declarar_cliente(
        estado: &mut Estado,
        store: &Store,
        catalogo: &Catalogo,
        sesion: &str,
    ) {
        let _ = llamar_con_estado(
            estado,
            store,
            catalogo,
            "initialize",
            json!({
                "_meta": {
                    CLAVE_CAPACIDADES_CLIENTE: {
                        "elicitation": {"mode": MODO_ELICITACION},
                        "session": {"identity": sesion},
                    }
                }
            }),
        )
        .await;
    }

    /// Un ticket de código, que lo aprueba siempre una persona.
    async fn ticket_de_codigo(store: &Store, catalogo: &Catalogo) {
        tool(
            store,
            catalogo,
            "ticket.open",
            json!({
                "title": "Agregar el comando de tickets",
                "contract": CONTRATO,
                "kind": "codigo",
                "executor": "cag",
                "project": "alpha",
                "role": "developer",
            }),
        )
        .await;
    }

    /// Pide la aprobación: la pregunta que sale al cliente.
    async fn pedir(estado: &mut Estado, store: &Store, catalogo: &Catalogo) -> Pregunta {
        let despliegue = llamar_con_estado(
            estado,
            store,
            catalogo,
            "tools/call",
            json!({
                "name": "ticket.approve",
                "arguments": {"id": "T-001", "note": "es necesario y no está duplicado"},
            }),
        )
        .await;
        match despliegue {
            Despliegue::Pregunta(pregunta) => pregunta,
            Despliegue::Respuesta(respuesta) => panic!("no hay pregunta: {respuesta:?}"),
        }
    }

    #[test]
    fn el_initialize_anuncia_la_capacidad_de_elicitation() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("capacidad").await;
            let catalogo = Catalogo::embebido();
            let valor = resultado(&llamar(&base.store, &catalogo, "initialize", json!({})).await);
            let capacidades = valor.get("capabilities").expect("capacidades");
            assert_eq!(
                capacidades
                    .get("elicitation")
                    .and_then(|elicitation| elicitation.get("mode"))
                    .and_then(Value::as_str),
                Some(MODO_ELICITACION)
            );
            // Y el discover lo dice igual.
            let valor =
                resultado(&llamar(&base.store, &catalogo, "server/discover", json!({})).await);
            assert!(
                valor
                    .get("capabilities")
                    .and_then(|capacidades| capacidades.get("elicitation"))
                    .is_some(),
                "{valor}"
            );
        })
    }

    #[test]
    fn la_aprobacion_se_pide_a_la_persona_que_corresponde() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("preguntar").await;
                let catalogo = Catalogo::embebido();
                roster(&base.store).await;
                ticket_de_codigo(&base.store, &catalogo).await;
                let mut estado = Estado::nuevo();
                declarar_cliente(&mut estado, &base.store, &catalogo, "111").await;

                let pregunta = pedir(&mut estado, &base.store, &catalogo).await;

                // La pregunta es una elicitation en modo formulario.
                assert_eq!(pregunta.peticion.method, "elicitation/create");
                let params = pregunta.peticion.params.expect("los parámetros");
                assert_eq!(params.get("mode").and_then(Value::as_str), Some("form"));
                assert!(params.get("requestedSchema").is_some(), "{params}");
                // El mensaje dice qué ticket, qué tipo y por qué se aprueba.
                let mensaje = params
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                assert!(mensaje.contains("T-001"), "{mensaje}");
                assert!(mensaje.contains("codigo"), "{mensaje}");
                assert!(mensaje.contains("es necesario"), "{mensaje}");
                // Y se le pregunta a la PO del proyecto: la que puede aprobarlo.
                let objetivo = params
                    .get("_meta")
                    .and_then(|meta| meta.get("io.modelcontextprotocol/target"))
                    .and_then(|target| target.get("person"))
                    .and_then(Value::as_str);
                assert_eq!(objetivo, Some("111"));
                // El ticket no se movió: la respuesta es lo que lo mueve.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
            })
        })
    }

    #[test]
    fn sin_la_capacidad_del_cliente_la_aprobacion_falla() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("sin-capacidad").await;
                let catalogo = Catalogo::embebido();
                roster(&base.store).await;
                ticket_de_codigo(&base.store, &catalogo).await;
                // El cliente no declara la capacidad de elicitation.
                let mut estado = Estado::nuevo();

                let respuesta = match llamar_con_estado(
                    &mut estado,
                    &base.store,
                    &catalogo,
                    "tools/call",
                    json!({"name": "ticket.approve", "arguments": {"id": "T-001"}}),
                )
                .await
                {
                    Despliegue::Respuesta(respuesta) => respuesta,
                    Despliegue::Pregunta(pregunta) => {
                        panic!("preguntó sin la capacidad: {pregunta:?}")
                    }
                };
                let valor = respuesta.resultado.expect("el resultado");
                assert_eq!(
                    valor.get("isError").and_then(Value::as_bool),
                    Some(true),
                    "{valor}"
                );
                let texto = valor
                    .get("content")
                    .and_then(Value::as_array)
                    .and_then(|contenido| contenido.first())
                    .and_then(|contenido| contenido.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                assert!(texto.contains("elicitation"), "{texto}");
                // Y el ticket no se movió: nunca un silencio que parezca una aprobación.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
            })
        })
    }

    #[test]
    fn la_aprobacion_aceptada_deja_el_aprobador_en_el_evento() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("aceptar").await;
                let catalogo = Catalogo::embebido();
                roster(&base.store).await;
                ticket_de_codigo(&base.store, &catalogo).await;
                let mut estado = Estado::nuevo();
                declarar_cliente(&mut estado, &base.store, &catalogo, "111").await;
                let pregunta = pedir(&mut estado, &base.store, &catalogo).await;
                let hash = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está")
                    .contract_hash;

                // La persona acepta: responde con su identidad.
                let respuesta = responder_elicitacion(
                    &mut estado,
                    &base.store,
                    &pregunta.peticion.id.expect("el id"),
                    &json!({
                        "action": "accept",
                        "content": {
                            "ticket_id": "T-001",
                            "contract_version": 1,
                            "contract_hash": hash,
                            "approved_by": "111",
                            "confirmed": true,
                        }
                    }),
                )
                .await
                .expect("la respuesta del cliente");
                assert!(respuesta.error.is_none(), "{:?}", respuesta.error);

                // El ticket se movió.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "APPROVED");
                // Y el evento dice quién aprobó, cuándo, y qué contrato se aprobó.
                let eventos = ticket_store::eventos_de(&base.store, "ticket:T-001")
                    .await
                    .expect("lee");
                let evento = eventos
                    .iter()
                    .find(|evento| evento.kind == "ticket_approved")
                    .expect("el evento de la aprobación");
                assert_eq!(evento.actor, "persona");
                assert_eq!(evento.actor_id, "111");
                assert!(!evento.ts.is_empty());
                assert_eq!(
                    evento.features.get("approved_by").and_then(Value::as_str),
                    Some("111")
                );
                assert!(evento
                    .features
                    .get("approved_at")
                    .and_then(Value::as_str)
                    .is_some());
                assert_eq!(
                    evento
                        .features
                        .get("contract_version")
                        .and_then(Value::as_i64),
                    Some(1)
                );
                assert_eq!(
                    evento.features.get("contract_hash").and_then(Value::as_str),
                    Some(hash.as_str())
                );
            })
        })
    }

    #[test]
    fn un_decline_deja_el_ticket_como_esta() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("decline").await;
                let catalogo = Catalogo::embebido();
                roster(&base.store).await;
                ticket_de_codigo(&base.store, &catalogo).await;
                let mut estado = Estado::nuevo();
                declarar_cliente(&mut estado, &base.store, &catalogo, "111").await;
                let pregunta = pedir(&mut estado, &base.store, &catalogo).await;

                // La persona rechaza: no aprueba.
                let respuesta = responder_elicitacion(
                    &mut estado,
                    &base.store,
                    &pregunta.peticion.id.expect("el id"),
                    &json!({
                        "action": "decline",
                        "content": {"approved_by": "111"},
                    }),
                )
                .await
                .expect("la respuesta del cliente");
                let valor = respuesta.resultado.expect("el resultado");
                assert_eq!(
                    valor.get("isError").and_then(Value::as_bool),
                    Some(true),
                    "{valor}"
                );

                // El ticket sigue como estaba.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
                // Y el intento queda registrado: quién y cuándo.
                let eventos = ticket_store::eventos_de(&base.store, "ticket:T-001")
                    .await
                    .expect("lee");
                let intento = eventos
                    .iter()
                    .find(|evento| evento.actor_id == "111" && evento.kind == "ticket_commented")
                    .expect("el intento");
                assert!(!intento.ts.is_empty());
                assert!(intento.note.contains("decline"), "{}", intento.note);
            })
        })
    }

    /// La identidad de una persona del roster.
    fn identidad(id: &str) -> Identidad {
        Identidad {
            actor: "persona".to_string(),
            id: id.to_string(),
        }
    }

    /// Llama a una tool con la identidad que impone el transporte.
    async fn tool_con_identidad(
        store: &Store,
        catalogo: &Catalogo,
        nombre: &str,
        argumentos: Value,
        identidad: Option<&Identidad>,
    ) -> Value {
        let peticion = Peticion {
            id: Some(Value::from(1)),
            method: "tools/call".to_string(),
            params: Some(json!({"name": nombre, "arguments": argumentos})),
            meta: None,
        };
        let respuesta = despachar(store, catalogo, &peticion, identidad.cloned()).await;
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

    /// La identidad del transporte manda sobre los argumentos de la llamada.
    #[test]
    fn la_identidad_del_transporte_manda_sobre_los_argumentos() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("identidad").await;
            let catalogo = Catalogo::embebido();
            roster(&base.store).await;
            // Bruno no esta en ningun proyecto.
            ticket_store::upsert_persona(&base.store, "222", "Bruno", "developer", None)
                .await
                .expect("no se pudo escribir la persona");
            ticket_de_codigo(&base.store, &catalogo).await;

            // Ana (la PO de Alfa) ve el ticket, aunque los argumentos digan
            // Bruno: la identidad la impone el transporte.
            let valor = tool_con_identidad(
                &base.store,
                &catalogo,
                "ticket.search",
                json!({"actor": "persona", "as": "222"}),
                Some(&identidad("111")),
            )
            .await;
            let tickets = valor
                .get("tickets")
                .and_then(Value::as_array)
                .expect("la lista");
            assert_eq!(tickets.len(), 1, "{valor}");

            // Y Bruno no lo ve, aunque los argumentos digan Ana.
            let valor = tool_con_identidad(
                &base.store,
                &catalogo,
                "ticket.search",
                json!({"actor": "persona", "as": "111"}),
                Some(&identidad("222")),
            )
            .await;
            let tickets = valor
                .get("tickets")
                .and_then(Value::as_array)
                .expect("la lista");
            assert!(tickets.is_empty(), "{valor}");
        })
    }

    /// La identidad se lee del JSON que trae el transporte.
    #[test]
    fn la_identidad_se_lee_del_json() {
        let identidad = Identidad::desde_json(r#"{"actor":"persona","id":"123456"}"#)
            .expect("la identidad de la persona");
        assert_eq!(identidad.actor, "persona");
        assert_eq!(identidad.id, "123456");
        let actor = identidad.actor_dominio().expect("el actor");
        assert_eq!(actor.role, "persona");
        assert_eq!(actor.id.as_deref(), Some("123456"));

        // El agente: el rol del OAS, con su id de cliente.
        let identidad = Identidad::desde_json(r#"{"actor":"agente","id":"abc.def"}"#)
            .expect("la identidad del agente");
        let actor = identidad.actor_dominio().expect("el actor");
        assert_eq!(actor.role, "oas");
        assert_eq!(actor.id.as_deref(), Some("abc.def"));

        // Lo que no se puede leer, se dice: la identidad no se inventa.
        assert!(Identidad::desde_json("no es json").is_err());
        assert!(Identidad::desde_json(r#"{"id":"123"}"#).is_err());
        assert!(Identidad::desde_json(r#"{"actor":"persona"}"#).is_err());
        // Y una persona sin id no tiene actor.
        let identidad =
            Identidad::desde_json(r#"{"actor":"persona","id":""}"#).expect("la identidad");
        assert!(identidad.actor_dominio().is_err());
    }

    /// La sesion de la llamada se arma con la identidad del transporte.
    #[test]
    fn la_sesion_se_arma_con_la_identidad_del_transporte() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("sesion").await;
            roster(&base.store).await;
            let sesion = sesion_de(
                &base.store,
                &json!({"actor": "persona", "as": "222"}),
                Some(&identidad("111")),
            )
            .await
            .expect("la sesion");
            assert_eq!(sesion.rol, "persona");
            assert_eq!(sesion.identidad, "111");
            assert_eq!(sesion.proyectos, vec!["alpha".to_string()]);
        })
    }

    #[test]
    fn responder_por_otro_no_aproba() {
        crate::bloquear(async {
            crate::bloquear(async {
                let base = BaseTemporal::nueva("otro").await;
                let catalogo = Catalogo::embebido();
                roster(&base.store).await;
                ticket_de_codigo(&base.store, &catalogo).await;
                let mut estado = Estado::nuevo();
                declarar_cliente(&mut estado, &base.store, &catalogo, "111").await;
                let pregunta = pedir(&mut estado, &base.store, &catalogo).await;

                // Responde alguien que no es a quien se le preguntó.
                let respuesta = responder_elicitacion(
                    &mut estado,
                    &base.store,
                    &pregunta.peticion.id.expect("el id"),
                    &json!({
                        "action": "accept",
                        "content": {"approved_by": "222", "confirmed": true},
                    }),
                )
                .await
                .expect("la respuesta del cliente");
                let valor = respuesta.resultado.expect("el resultado");
                assert_eq!(
                    valor.get("isError").and_then(Value::as_bool),
                    Some(true),
                    "{valor}"
                );
                // El ticket no se movió.
                let ticket = ticket_store::get(&base.store, "T-001")
                    .await
                    .expect("lee")
                    .expect("está");
                assert_eq!(ticket.state, "DRAFT");
            })
        })
    }
}
