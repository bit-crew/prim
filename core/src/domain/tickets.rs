//! Los tickets: el contrato entre el OAS que define y el CAG que ejecuta.
//!
//! Un ticket tiene estado, ejecutor y versión. El contrato —el texto— no se
//! toca mientras se ejecuta: cada versión tiene su hash, y el ejecutor lo
//! compara antes de empezar y antes de entregar.
//!
//! La máquina de estados vive en este archivo y en ningún otro: la skill
//! `ticket` la documenta, y un test falla si las dos se desincronizan.
//!
//! El estado no está en ninguna columna: se pliega del log de eventos del
//! core. Los permisos se aplican en runtime, en la frontera de escritura: una
//! persona solo ve los tickets de los proyectos donde está, y dentro de ellos
//! solo los de su rol.

use std::path::PathBuf;

use super::store::{dirs_home, hash, option, print_line, timestamp, Store};
use super::ticket_store;

// ---------------------------------------------------------------------------
// El contrato.
// ---------------------------------------------------------------------------

/// Los estados de un ticket, del primero al último.
pub const ESTADOS: &[&str] = &[
    "DRAFT",
    "NEEDS_INFO",
    "APPROVED",
    "READY",
    "IN_PROGRESS",
    "BLOCKED",
    "IN_REVIEW",
    "DONE",
    "CANCELLED",
];

/// Quién puede ser el ejecutor del trabajo.
pub const EJECUTORES: &[&str] = &["oas", "cag", "persona"];

/// Los tipos de ticket.
pub const TIPOS: &[&str] = &["codigo", "infra", "investigacion", "gestion", "persona"];

/// Los niveles de riesgo.
pub const RIESGOS: &[&str] = &["bajo", "medio", "alto"];

/// Quién toca el ticket. `auto` es el cierre por merge.
pub const ACTORES: &[&str] = &["oas", "cag", "persona", "auto"];

/// Las transiciones del contrato: de dónde, a dónde y quién las hace.
///
/// La tabla es la que documenta la skill `ticket`; un test falla si las dos
/// se desincronizan.
pub const TRANSICIONES: &[(&str, &str, &str)] = &[
    ("DRAFT", "NEEDS_INFO", "oas"),
    ("NEEDS_INFO", "DRAFT", "oas"),
    ("DRAFT", "APPROVED", "persona"),
    ("APPROVED", "READY", "oas"),
    ("READY", "IN_PROGRESS", "cag"),
    ("IN_PROGRESS", "BLOCKED", "cag"),
    ("BLOCKED", "IN_PROGRESS", "oas"),
    ("IN_PROGRESS", "IN_REVIEW", "cag"),
    ("IN_REVIEW", "IN_PROGRESS", "oas"),
    ("IN_REVIEW", "DONE", "auto"),
    ("*", "CANCELLED", "oas"),
];

/// Un ticket: su estado, su ejecutor y la versión vigente.
///
/// El estado no viene de una columna: viene del log plegado. Lo mismo con el
/// asignado y con el veredicto.
#[derive(Debug, Clone)]
pub struct Ticket {
    /// El identificador: `T-001`.
    pub id: String,
    /// Qué se hace, concreto.
    pub title: String,
    /// El tipo: código, infra, investigación, gestión o persona.
    pub kind: String,
    /// Quién hace el trabajo: `oas`, `cag` o `persona`.
    pub executor: String,
    /// El rol del trabajo: para quién es.
    pub role: String,
    /// En qué proyecto vive.
    pub project: String,
    /// En qué estado está.
    pub state: String,
    /// El estado del que venía: `NEEDS_INFO` vuelve a este.
    pub state_before: String,
    /// La versión vigente del contrato.
    pub version: i64,
    /// El hash de la versión vigente.
    pub contract_hash: String,
    /// El nivel de riesgo.
    pub risk: String,
    /// Si el trabajo es reversible.
    pub reversible: String,
    /// De dónde salió: reunión, requerimiento, log, propuesta.
    pub origin: String,
    /// Quién lo tomó: el id de Discord.
    pub assignee: String,
    /// El veredicto de la entrega.
    pub verdict: String,
    /// Cuándo se creó.
    pub created_at: String,
    /// Cuándo se movió por última vez.
    pub updated_at: String,
}

// ---------------------------------------------------------------------------
// La política de aprobación automática.
// ---------------------------------------------------------------------------

/// La política de aprobación automática.
///
/// La define una persona en un archivo de configuración versionado: qué tipos
/// y riesgos puede aprobar el OAS sin que los apruebe una persona. El OAS no
/// puede ampliarla en runtime, y el código y la infra los aprueba siempre
/// una persona.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Los pares (tipo, riesgo) que el OAS puede aprobar solo.
    pub auto: Vec<(String, String)>,
}

impl Policy {
    /// La política por defecto: solo gestión de bajo riesgo.
    pub fn por_defecto() -> Self {
        Policy {
            auto: vec![("gestion".to_string(), "bajo".to_string())],
        }
    }

    /// La política del archivo de configuración, si hay.
    ///
    /// Sin archivo, la política por defecto. Con archivo, manda el archivo:
    /// lo que no está, no se aprueba solo.
    pub fn cargar() -> Self {
        let Some(path) = ruta_policy() else {
            return Self::por_defecto();
        };
        let Ok(texto) = std::fs::read_to_string(&path) else {
            return Self::por_defecto();
        };
        let Ok(valor) = serde_json::from_str::<serde_json::Value>(&texto) else {
            return Self::por_defecto();
        };
        let auto = valor
            .get("auto_approve")
            .and_then(serde_json::Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| {
                        let kind = entry.get("kind")?.as_str()?.to_string();
                        let risk = entry.get("risk")?.as_str()?.to_string();
                        Some((kind, risk))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Policy { auto }
    }

    /// Si el OAS puede aprobar solo un ticket de este tipo y este riesgo.
    pub fn puede_autoaprobar(&self, kind: &str, risk: &str) -> bool {
        // El código y la infra los aprueba siempre una persona.
        if kind == "codigo" || kind == "infra" {
            return false;
        }
        self.auto.iter().any(|(k, r)| k == kind && r == risk)
    }
}

/// La ruta del archivo de política: la variable o el lugar de siempre.
fn ruta_policy() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PRIM_TICKET_POLICY") {
        return Some(PathBuf::from(path));
    }
    let home = dirs_home()?;
    Some(home.join(".local/share/prim/harness/ticket-policy.json"))
}

// ---------------------------------------------------------------------------
// Quién hace la acción.
// ---------------------------------------------------------------------------

/// El actor de una acción: su rol y su identidad.
///
/// El rol manda en la máquina de estados; la identidad —el id de Discord—
///
/// va en el log. Los agentes no tienen identidad: su rol la nombra.
#[derive(Debug, Clone)]
pub struct Actor {
    /// El rol de la acción: `oas`, `cag` o `persona`.
    pub role: String,
    /// La identidad: el id de Discord de la persona.
    pub id: Option<String>,
    /// El rol de trabajo de la persona: el de su entidad del roster.
    pub work_role: Option<String>,
}

impl Actor {
    /// La identidad del actor: el id de Discord, o el nombre del agente.
    pub fn identidad(&self) -> String {
        self.id.clone().unwrap_or_else(|| self.role.clone())
    }
}

/// El actor de la llamada: `--actor` y `--as`.
///
/// El rol por defecto es el del OAS. Una persona necesita su identidad: sin
/// `--as` no se sabe de quién es la acción, y sin identidad no hay permiso
/// que aplicar.
fn actor_de(args: &[String]) -> Result<Actor, String> {
    let role = option(args, "--actor").unwrap_or_else(|| "oas".to_string());
    let id = option(args, "--as").filter(|valor| !valor.is_empty());
    if role == "persona" && id.is_none() {
        return Err("falta --as (la identidad de la persona)".to_string());
    }
    Ok(Actor {
        role,
        id,
        work_role: None,
    })
}

/// Lo que el runtime sabe de quien llama.
///
/// El roster —las personas, los proyectos y los equipos— vive en las
/// dimensiones del core. Acá se lee para aplicar los permisos.
pub struct Contexto {
    /// El actor de la acción.
    pub actor: Actor,
    /// La persona, si es una persona.
    pub persona: Option<ticket_store::Persona>,
    /// Los proyectos del roster.
    pub proyectos: Vec<ticket_store::Proyecto>,
    /// Los equipos del roster.
    pub grupos: Vec<ticket_store::Grupo>,
}

impl Contexto {
    /// Arma el contexto con el roster.
    pub fn nuevo(store: &Store, mut actor: Actor) -> Result<Contexto, String> {
        let persona = match &actor.id {
            Some(id) => ticket_store::persona_por_discord(store, id)?,
            None => None,
        };
        if let Some(persona) = &persona {
            actor.work_role = Some(persona.rol.clone());
        }
        Ok(Contexto {
            actor,
            persona,
            proyectos: ticket_store::proyectos(store)?,
            grupos: ticket_store::grupos(store)?,
        })
    }

    /// Si quien llama puede ver el ticket.
    ///
    /// El OAS ve todo. El CAG ve los tickets de su ejecutor. Una persona ve
    /// los tickets de los proyectos donde está, y dentro de ellos los de su
    /// rol: los del PO y del líder de su grupo también.
    pub fn puede_ver(&self, ticket: &Ticket) -> bool {
        match self.actor.role.as_str() {
            "oas" | "auto" => true,
            "cag" => ticket.executor == "cag",
            "persona" => {
                let Some(persona) = &self.persona else {
                    return false;
                };
                // El PO y el líder ven todo lo de su grupo, aunque todavía no
                // lo tenga nadie: si no, no pueden repartirlo.
                if self.ve_el_grupo(ticket) {
                    return true;
                }
                if !self.en_proyecto(&ticket.project) {
                    return false;
                }
                ticket.role == persona.rol
            }
            _ => false,
        }
    }

    /// Si la persona está en ese proyecto.
    ///
    /// El PO está en el proyecto por definición: figura como tal.
    pub fn en_proyecto(&self, proyecto: &str) -> bool {
        let Some(persona) = &self.persona else {
            return false;
        };
        self.proyectos
            .iter()
            .any(|p| p.es(proyecto) && (p.po == persona.id || p.miembros.contains(&persona.id)))
    }

    /// Si la persona es el PO de ese proyecto.
    pub fn es_po(&self, proyecto: &str) -> bool {
        let Some(persona) = &self.persona else {
            return false;
        };
        self.proyectos
            .iter()
            .any(|p| p.po == persona.id && p.es(proyecto))
    }

    /// Si el ticket es del grupo de quien llama: el PO del proyecto, o el
    /// líder del equipo al que pertenece el ticket.
    ///
    /// El PO ve todos los tickets de su proyecto. El líder ve todos los de su
    /// equipo: el ticket es del equipo si lo tomó un miembro, o si su rol es
    /// un rol del equipo —el rol implica el equipo—. Lo segundo es lo que le
    /// deja repartir lo que todavía no tiene responsable.
    pub fn ve_el_grupo(&self, ticket: &Ticket) -> bool {
        if self.es_po(&ticket.project) {
            return true;
        }
        let Some(persona) = &self.persona else {
            return false;
        };
        self.grupos.iter().any(|grupo| {
            grupo.lead == persona.id
                && (persona.equipo.is_empty() || persona.equipo == grupo.id)
                && self.grupo_tiene_el_ticket(grupo, ticket)
        })
    }

    /// Si el equipo tiene el ticket: lo tomó un miembro, o es de su rol.
    fn grupo_tiene_el_ticket(&self, grupo: &ticket_store::Grupo, ticket: &Ticket) -> bool {
        if !ticket.assignee.is_empty() && grupo.miembros.contains(&ticket.assignee) {
            return true;
        }
        !ticket.role.is_empty() && grupo.roles.contains(&ticket.role)
    }

    /// Si quien llama manda en el grupo del ticket: el PO del proyecto o el
    /// líder del equipo de quien lo tiene.
    ///
    /// Esto es el permiso de escribir, y no cambia: es el PO del proyecto o
    /// el líder del equipo de quien lo tomó.
    pub fn manda_en_el_grupo(&self, ticket: &Ticket) -> bool {
        if self.es_po(&ticket.project) {
            return true;
        }
        let Some(persona) = &self.persona else {
            return false;
        };
        self.grupos.iter().any(|grupo| {
            grupo.lead == persona.id
                && (persona.equipo.is_empty() || persona.equipo == grupo.id)
                && !ticket.assignee.is_empty()
                && grupo.miembros.contains(&ticket.assignee)
        })
    }
}

// ---------------------------------------------------------------------------
// La máquina de estados.
// ---------------------------------------------------------------------------

/// Dice si la transición se puede hacer.
///
/// `Ok(())` si se puede; `Err` con el motivo si no. El motivo dice quién
/// podía: el que lo lee sabe qué hacer.
pub fn transicion(ticket: &Ticket, a: &str, actor: &Actor, policy: &Policy) -> Result<(), String> {
    let de = ticket.state.as_str();
    if !ESTADOS.contains(&de) {
        return Err(format!("estado desconocido: {de}"));
    }
    if !ESTADOS.contains(&a) {
        return Err(format!("estado desconocido: {a}"));
    }
    if !ACTORES.contains(&actor.role.as_str()) {
        return Err(format!("actor desconocido: {}", actor.role));
    }
    if de == a {
        return Err(format!("el ticket ya está en {a}"));
    }
    if de == "DONE" || de == "CANCELLED" {
        return Err(format!("el ticket está en {de} y no se mueve"));
    }

    // Cancelar: del OAS o de una persona, desde donde sea.
    if a == "CANCELLED" {
        return match actor.role.as_str() {
            "oas" | "persona" => Ok(()),
            _ => Err("cancelar es del OAS o de una persona".to_string()),
        };
    }

    match (de, a) {
        ("DRAFT", "NEEDS_INFO") => solo(&actor.role, "oas", "solicitar información es del OAS"),
        ("NEEDS_INFO", destino) => {
            if actor.role != "oas" {
                return Err("volver de NEEDS_INFO es del OAS".to_string());
            }
            if destino != ticket.state_before {
                return Err(format!(
                    "NEEDS_INFO vuelve a {}, no a {destino}",
                    ticket.state_before
                ));
            }
            Ok(())
        }
        ("DRAFT", "APPROVED") => match actor.role.as_str() {
            "persona" => Ok(()),
            "oas" if policy.puede_autoaprobar(&ticket.kind, &ticket.risk) => Ok(()),
            "oas" => Err(format!(
                "un ticket de tipo {} y riesgo {} lo aprueba una persona",
                ticket.kind, ticket.risk
            )),
            _ => Err("aprobar es de una persona".to_string()),
        },
        ("APPROVED", "READY") => {
            if actor.role != "oas" {
                return Err("pasar a READY es del OAS".to_string());
            }
            if ticket.executor.is_empty() {
                return Err("READY exige ejecutor asignado".to_string());
            }
            Ok(())
        }
        ("READY", "IN_PROGRESS") => {
            if ticket.executor.is_empty() {
                return Err("READY exige ejecutor asignado".to_string());
            }
            if actor.role != ticket.executor {
                return Err(format!(
                    "tomar el ticket es de su ejecutor ({})",
                    ticket.executor
                ));
            }
            // Quien lo toma tiene que ser del rol del trabajo: sin
            // desincronización, el backlog no le ofrece lo que no es suyo.
            if actor.role == "persona" {
                let Some(rol) = actor.work_role.as_deref() else {
                    return Err("tomar un ticket exige saber el rol de quien lo toma".to_string());
                };
                if rol != ticket.role {
                    return Err(format!(
                        "el ticket es del rol {} y quien lo toma es de {}",
                        ticket.role, rol
                    ));
                }
            }
            Ok(())
        }
        ("IN_PROGRESS", "BLOCKED") => {
            if actor.role != ticket.executor {
                return Err("bloquear es de su ejecutor".to_string());
            }
            Ok(())
        }
        ("BLOCKED", "IN_PROGRESS") => solo(&actor.role, "oas", "desbloquear es del OAS"),
        ("IN_PROGRESS", "IN_REVIEW") => {
            if actor.role != ticket.executor {
                return Err("entregar es de su ejecutor".to_string());
            }
            Ok(())
        }
        ("IN_REVIEW", "IN_PROGRESS") => match actor.role.as_str() {
            "oas" | "persona" => Ok(()),
            _ => Err("pedir cambios es del OAS o de una persona".to_string()),
        },
        ("IN_REVIEW", "DONE") => match actor.role.as_str() {
            "auto" | "oas" | "persona" => Ok(()),
            _ => Err("cerrar es automático (merge) o de una persona".to_string()),
        },
        _ => Err(format!(
            "transición no permitida: {de} → {a} (desde {de} se puede: {})",
            TRANSICIONES
                .iter()
                .filter(|(origen, _, _)| *origen == de || *origen == "*")
                .map(|(_, destino, quien)| format!("{destino} ({quien})"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// La transición la hace solo quien puede.
fn solo(actor: &str, quien: &str, motivo: &str) -> Result<(), String> {
    if actor == quien {
        Ok(())
    } else {
        Err(motivo.to_string())
    }
}

// ---------------------------------------------------------------------------
// Los permisos: en runtime, en la frontera de escritura.
// ---------------------------------------------------------------------------

/// El permiso de runtime de una transición.
///
/// La máquina dice quién puede cada transición por rol; acá va lo que la
/// máquina no sabe: quién es la persona, en qué proyecto está y a qué grupo
/// pertenece.
///
/// Es público porque la interfaz —el MCP, el HTTP— lo llama: el permiso se
/// aplica en el backend, no en el agente que pregunta.
pub fn permiso_transicion(ctx: &Contexto, ticket: &Ticket, destino: &str) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" | "auto" => Ok(()),
        "cag" => {
            if ticket.executor == "cag" {
                Ok(())
            } else {
                Err("el CAG solo toca los tickets de su ejecutor".to_string())
            }
        }
        "persona" => {
            if !ctx.puede_ver(ticket) {
                return Err(format!("no tenés permiso sobre el ticket {}", ticket.id));
            }
            let persona = ctx.persona.as_ref();
            match destino {
                "IN_PROGRESS" if ticket.state == "READY" => {
                    if !ctx.en_proyecto(&ticket.project) {
                        return Err(format!("no estás en el proyecto {}", ticket.project));
                    }
                    Ok(())
                }
                "APPROVED" => {
                    if !ctx.en_proyecto(&ticket.project) {
                        return Err(format!("no estás en el proyecto {}", ticket.project));
                    }
                    // El código y la infra los aprueba el PO o el líder del
                    // grupo: nacen de fuentes que no son de fiar.
                    if (ticket.kind == "codigo" || ticket.kind == "infra")
                        && !ctx.manda_en_el_grupo(ticket)
                    {
                        return Err(
                            "el código y la infra los aprueba el PO del proyecto o el líder del grupo"
                                .to_string(),
                        );
                    }
                    Ok(())
                }
                "IN_REVIEW" | "BLOCKED" => {
                    let es_el = persona
                        .map(|persona| persona.id == ticket.assignee)
                        .unwrap_or(false);
                    if !es_el {
                        return Err("solo quien lo tomó lo entrega o lo bloquea".to_string());
                    }
                    Ok(())
                }
                "DONE" => {
                    let es_el = persona
                        .map(|persona| persona.id == ticket.assignee)
                        .unwrap_or(false);
                    if !es_el && !ctx.manda_en_el_grupo(ticket) {
                        return Err(
                            "cerrar un ticket es de quien lo tomó, del PO o del líder del grupo"
                                .to_string(),
                        );
                    }
                    Ok(())
                }
                _ => Ok(()),
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// El permiso de abrir un ticket en un proyecto.
///
/// Es público porque la interfaz —el MCP, el HTTP— lo llama: la regla de
/// quién abre un ticket es del dominio, no del agente que pregunta.
pub fn permiso_abrir(ctx: &Contexto, proyecto: &str, rol: &str) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" => Ok(()),
        "cag" => Err("abrir un ticket es del OAS o de una persona".to_string()),
        "persona" => {
            let Some(persona) = &ctx.persona else {
                return Err("no se sabe quién sos".to_string());
            };
            if !ctx.en_proyecto(proyecto) {
                return Err(format!("no estás en el proyecto {proyecto}"));
            }
            if rol == persona.rol || ctx.es_po(proyecto) {
                Ok(())
            } else {
                Err(format!(
                    "abrir un ticket es para tu rol ({}) o del PO del proyecto",
                    persona.rol
                ))
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// El permiso de comentar: el que puede ver el ticket puede comentar.
///
/// Es público porque la interfaz —el MCP, el HTTP— lo llama.
pub fn permiso_comentar(ctx: &Contexto, ticket: &Ticket) -> Result<(), String> {
    if ctx.puede_ver(ticket) {
        Ok(())
    } else {
        Err(format!("no tenés permiso sobre el ticket {}", ticket.id))
    }
}

/// El permiso de bloquear: es del ejecutor.
fn permiso_bloquear(ctx: &Contexto, ticket: &Ticket) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" | "auto" => Err("bloquear es de su ejecutor".to_string()),
        "cag" => {
            if ticket.executor == "cag" {
                Ok(())
            } else {
                Err("bloquear es de su ejecutor".to_string())
            }
        }
        "persona" => {
            let es_el = ctx
                .persona
                .as_ref()
                .map(|persona| persona.id == ticket.assignee)
                .unwrap_or(false);
            if es_el && ticket.executor == "persona" {
                Ok(())
            } else {
                Err("bloquear es de su ejecutor".to_string())
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// El permiso de levantar un bloqueo.
///
/// El OAS siempre. El ejecutor también, cuando el bloqueo es parcial: el
/// total lo levanta el OAS, porque devuelve el ticket a `IN_PROGRESS`.
fn permiso_resolver(ctx: &Contexto, ticket: &Ticket) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" => Ok(()),
        "cag" => {
            if ticket.executor == "cag" && ticket.state != "BLOCKED" {
                Ok(())
            } else {
                Err("desbloquear un ticket bloqueado es del OAS".to_string())
            }
        }
        "persona" => {
            let es_el = ctx
                .persona
                .as_ref()
                .map(|persona| persona.id == ticket.assignee)
                .unwrap_or(false);
            if es_el && ticket.state != "BLOCKED" {
                Ok(())
            } else {
                Err("desbloquear un ticket bloqueado es del OAS".to_string())
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// El permiso de escribir el veredicto de calidad.
///
/// El OAS, o quien puede cerrar el ticket: quien lo tomó, el PO del
/// proyecto o el líder del grupo. El veredicto es la evaluación de una
/// entrega, no un estado: no mueve el ticket.
fn permiso_veredicto(ctx: &Contexto, ticket: &Ticket) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" => Ok(()),
        "persona" => {
            if !ctx.puede_ver(ticket) {
                return Err(format!("no tenés permiso sobre el ticket {}", ticket.id));
            }
            let es_el = ctx
                .persona
                .as_ref()
                .map(|persona| persona.id == ticket.assignee)
                .unwrap_or(false);
            if es_el || ctx.manda_en_el_grupo(ticket) {
                Ok(())
            } else {
                Err(
                    "el veredicto lo escribe el OAS, quien lo tomó o quien manda en el grupo"
                        .to_string(),
                )
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// El permiso de declarar la relación de bloqueo: el OAS o el ejecutor.
///
/// El OAS declara la relación cuando abre el ticket que destraba a otro;
/// el ejecutor la declara cuando espera a ese ticket.
fn permiso_relacion(ctx: &Contexto, ticket: &Ticket) -> Result<(), String> {
    if ctx.actor.role == "oas" {
        return Ok(());
    }
    permiso_bloquear(ctx, ticket)
}

// ---------------------------------------------------------------------------
// La validación del contrato.
// ---------------------------------------------------------------------------

/// El resultado de validar un contrato: lo que le falta.
///
/// Solo informa: no cambia el comportamiento de nada, no escribe y no juzga
/// el trabajo. La decisión de si el contrato está bien es del OAS.
#[derive(Debug, Clone, Default)]
pub struct Validacion {
    /// Si el contrato cumple los criterios del estándar.
    pub ok: bool,
    /// Lo que le falta: cada punto, con su motivo.
    pub faltantes: Vec<String>,
}

/// Las secciones que el contrato tiene que tener.
///
/// Son las de la plantilla del ticket: el estándar del contrato, en una
/// lista. La plantilla es la fuente; esta lista es la que el código consulta,
/// para que la validación no dependa de leer un archivo.
const SECCIONES_DEL_CONTRATO: &[&str] = &[
    "Problema / necesidad",
    "Resultado esperado",
    "Alcance",
    "Fuera de alcance",
    "Criterios de aceptación",
    "Contexto y evidencia",
    "Restricciones",
    "Dependencias",
    "Decisiones pendientes",
    "Información técnica",
    "Referencias",
];

/// Valida un contrato contra los criterios del estándar.
///
/// No cambia nada: informa qué le falta al contrato para estar bien. La
/// decisión es del OAS, que es quien define.
pub fn validar_contrato(contrato: &str) -> Validacion {
    let mut faltantes = Vec::new();
    if contrato.trim().is_empty() {
        faltantes.push("el contrato está vacío".to_string());
        return Validacion {
            ok: false,
            faltantes,
        };
    }
    // El título: un encabezado de nivel 1.
    if !contrato
        .lines()
        .any(|linea| linea.trim_start().starts_with("# "))
    {
        faltantes.push("falta el título (un encabezado de nivel 1)".to_string());
    }
    // Los datos: el tipo, el ejecutor y el riesgo.
    for dato in ["Tipo:", "Ejecutor:", "Riesgo:"] {
        if !contrato.lines().any(|linea| {
            let texto = linea
                .trim_start()
                .trim_start_matches(['-', '*'])
                .trim_start();
            texto.starts_with(dato)
        }) {
            faltantes.push(format!("falta el dato «{dato}»"));
        }
    }
    // Las secciones del estándar.
    for seccion in SECCIONES_DEL_CONTRATO {
        if !tiene_seccion(contrato, seccion) {
            faltantes.push(format!("falta la sección «{seccion}»"));
        }
    }
    // Y un criterio de aceptación con su comprobación: sin comprobación, el
    // criterio no se puede verificar.
    if !tiene_criterio_con_comprobacion(contrato) {
        faltantes.push("falta un criterio de aceptación con su comprobación".to_string());
    }
    Validacion {
        ok: faltantes.is_empty(),
        faltantes,
    }
}

/// Si el contrato tiene la sección dada.
///
/// La comparación no distingue mayúsculas, acentos ni signos: el título de
/// la sección se busca tal cual, pero escrito como lo escriba quien redacta.
fn tiene_seccion(contrato: &str, seccion: &str) -> bool {
    let buscada = comparable(seccion);
    contrato.lines().any(|linea| {
        let titulo = linea.trim_start_matches('#').trim();
        comparable(titulo) == buscada
    })
}

/// Si hay un criterio de aceptación con su comprobación.
///
/// El criterio es un número y un punto; la comprobación es la línea que lo
/// acompaña.
fn tiene_criterio_con_comprobacion(contrato: &str) -> bool {
    let mut hay_criterio = false;
    let mut hay_comprobacion = false;
    let mut dentro = false;
    for linea in contrato.lines() {
        if linea.trim_start().starts_with("## ") {
            let titulo = linea.trim_start().trim_start_matches('#').trim();
            dentro = comparable(titulo) == comparable("Criterios de aceptación");
            continue;
        }
        if !dentro {
            continue;
        }
        let texto = linea.trim_start();
        if texto.starts_with('-') || texto.starts_with('*') {
            let texto = texto.trim_start_matches(['-', '*']).trim_start();
            if comparable(&texto[..texto.find(':').unwrap_or(texto.len())])
                == comparable("Comprobación")
            {
                hay_comprobacion = true;
            }
            continue;
        }
        // Un criterio: un número y un punto.
        if let Some((numero, _)) = texto.split_once(". ") {
            if !numero.is_empty() && numero.chars().all(|c| c.is_ascii_digit()) {
                hay_criterio = true;
            }
        }
    }
    hay_criterio && hay_comprobacion
}

/// El texto comparable: sin mayúsculas, sin acentos y con un solo espacio
/// entre las palabras.
fn comparable(texto: &str) -> String {
    let mut out = String::new();
    for c in texto.chars() {
        let c = match c {
            'á' | 'Á' => 'a',
            'é' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'Ó' => 'o',
            'ú' | 'Ú' => 'u',
            'ü' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            otro => otro,
        };
        if c.is_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------
// El roster: la búsqueda.
// ---------------------------------------------------------------------------

/// Una persona del roster, con su nombre visible.
///
/// La identidad es el id de Discord: el nombre cambia, el id no. El rol va
/// aparte: el rol manda en las reglas y la identidad cuenta en la traza.
#[derive(Debug, Clone)]
pub struct PersonaRoster {
    /// El id de Discord: la identidad.
    pub id: String,
    /// El nombre visible.
    pub nombre: String,
    /// El rol de trabajo.
    pub rol: String,
    /// El equipo.
    pub equipo: String,
}

/// Las personas del roster que matchean el texto.
///
/// El texto se busca en el nombre, en el id y en el rol: el nombre es lo que
/// la gente dice y el id es la identidad. Un texto vacío las trae a todas.
pub fn buscar_personas(store: &Store, texto: &str) -> Result<Vec<PersonaRoster>, String> {
    let filas = store.query(
        "SELECT entity_id, name, feature_json FROM entities WHERE kind IN ('worker', 'person') ORDER BY name ASC",
        &[],
    )?;
    let buscada = texto.trim().to_lowercase();
    let mut personas = Vec::new();
    for fila in &filas {
        let entity_id = fila[0].as_str().unwrap_or_default();
        let nombre = fila[1].as_str().unwrap_or_default();
        let features: serde_json::Value =
            serde_json::from_str(fila[2].as_str().unwrap_or("{}")).unwrap_or_default();
        let del_json = features
            .get("discord_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let id = if del_json.is_empty() {
            entity_id
                .strip_prefix("worker:")
                .or_else(|| entity_id.strip_prefix("person:"))
                .unwrap_or(entity_id)
        } else {
            del_json
        };
        let rol = features
            .get("role")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let equipo = features
            .get("team")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let coincide = buscada.is_empty()
            || nombre.to_lowercase().contains(&buscada)
            || id.to_lowercase().contains(&buscada)
            || rol.to_lowercase().contains(&buscada);
        if !coincide {
            continue;
        }
        personas.push(PersonaRoster {
            id: id.to_string(),
            nombre: nombre.to_string(),
            rol: rol.to_string(),
            equipo: equipo.to_string(),
        });
    }
    Ok(personas)
}

// ---------------------------------------------------------------------------
// Los comandos.
// ---------------------------------------------------------------------------

/// Los veredictos de calidad: los tres de la skill `cierre`.
///
/// El vocabulario es cerrado: `aprobado`, `aprobado con reparos` y
/// `rechazado`.
pub const VERDICTOS: &[&str] = &["aprobado", "aprobado con reparos", "rechazado"];

/// Abre la base y arma el contexto de quien llama.
fn abrir_contexto(args: &[String]) -> Result<(Store, Contexto), (u8, String)> {
    let store = super::store::open().map_err(|message| (1, message))?;
    let actor = actor_de(args).map_err(|message| (2, message))?;
    let ctx = Contexto::nuevo(&store, actor).map_err(|message| (1, message))?;
    Ok((store, ctx))
}

/// El permiso de registrar personas, proyectos y equipos: el OAS.
fn permiso_roster(ctx: &Contexto) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" => Ok(()),
        otro => Err(format!("el roster lo escribe el OAS (no {otro})")),
    }
}

/// El permiso de escribir los miembros de un proyecto: el OAS o su PO.
fn permiso_miembros_proyecto(ctx: &Contexto, proyecto: &str) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" => Ok(()),
        "persona" => {
            if ctx.es_po(proyecto) {
                Ok(())
            } else {
                Err(format!("no sos el PO del proyecto {proyecto}"))
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// El permiso de escribir los miembros de un equipo: el OAS o su líder.
fn permiso_miembros_equipo(ctx: &Contexto, equipo: &str) -> Result<(), String> {
    match ctx.actor.role.as_str() {
        "oas" => Ok(()),
        "persona" => {
            let Some(persona) = &ctx.persona else {
                return Err("no se sabe quién sos".to_string());
            };
            let es_lider = ctx.grupos.iter().any(|grupo| {
                grupo.lead == persona.id
                    && (grupo.id == equipo || grupo.entity_id == equipo || grupo.nombre == equipo)
            });
            if es_lider {
                Ok(())
            } else {
                Err(format!("no sos el líder del equipo {equipo}"))
            }
        }
        otro => Err(format!("actor desconocido: {otro}")),
    }
}

/// Si la persona está en el roster.
///
/// Si el roster no se puede leer, es un error: no se asume que la persona
/// no existe.
fn persona_existe(store: &Store, id: &str) -> Result<bool, String> {
    Ok(ticket_store::persona_por_discord(store, id)?.is_some())
}

/// `docs person`: el roster de las personas.
pub fn command_person(args: &[String]) -> u8 {
    if args.first().map(String::as_str) != Some("add") {
        eprintln!(
            "error: uso: docs person add --id <discord_id> --name <nombre> --role <rol> [--team <equipo>]"
        );
        return 2;
    }
    let Some(id) = option(args, "--id").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --id (el id de Discord: la identidad de la persona)");
        return 2;
    };
    let Some(nombre) = option(args, "--name").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --name (el nombre de la persona)");
        return 2;
    };
    let Some(rol) = option(args, "--role").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --role (el rol de trabajo)");
        return 2;
    };
    let equipo = option(args, "--team");
    let (store, ctx) = match abrir_contexto(args) {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = permiso_roster(&ctx) {
        eprintln!("error: {motivo}");
        return 1;
    }
    if let Err(message) =
        ticket_store::upsert_persona(&store, &id, &nombre, &rol, equipo.as_deref())
    {
        eprintln!("error: {message}");
        return 1;
    }
    print_line(&format!("persona {id}: {nombre} ({rol})"));
    0
}

/// `docs project`: el roster de los proyectos.
pub fn command_project(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        Some("add") => command_project_add(&args[1..]),
        Some("member") => command_project_member(&args[1..]),
        _ => {
            eprintln!(
                "error: uso: docs project add --id <proyecto> --name <nombre> [--po <discord_id>] [--channel <canal>] | docs project member --project <p> --person <discord_id> [--remove]"
            );
            2
        }
    }
}

/// Registra un proyecto: su espacio, su PO y sus miembros.
fn command_project_add(args: &[String]) -> u8 {
    let Some(id) = option(args, "--id").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --id (el id del proyecto)");
        return 2;
    };
    let Some(nombre) = option(args, "--name").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --name (el nombre del proyecto)");
        return 2;
    };
    let po = option(args, "--po");
    let canal = option(args, "--channel");
    let (store, ctx) = match abrir_contexto(args) {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = permiso_roster(&ctx) {
        eprintln!("error: {motivo}");
        return 1;
    }
    // El PO es una persona: si no está en el roster, no lo es.
    if let Some(po) = &po {
        match persona_existe(&store, po) {
            Ok(true) => {}
            Ok(false) => {
                eprintln!("error: no está la persona {po} en el roster");
                return 1;
            }
            Err(message) => {
                eprintln!("error: {message}");
                return 1;
            }
        }
    }
    if let Err(message) =
        ticket_store::upsert_proyecto(&store, &id, &nombre, po.as_deref(), canal.as_deref())
    {
        eprintln!("error: {message}");
        return 1;
    }
    print_line(&format!("proyecto {id}: {nombre}"));
    0
}

/// Agrega o saca a una persona de un proyecto.
fn command_project_member(args: &[String]) -> u8 {
    let Some(proyecto) = option(args, "--project").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --project (el proyecto)");
        return 2;
    };
    let Some(persona) = option(args, "--person").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --person (el id de Discord de la persona)");
        return 2;
    };
    let quitar = args.iter().any(|a| a == "--remove");
    let (store, ctx) = match abrir_contexto(args) {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = permiso_miembros_proyecto(&ctx, &proyecto) {
        eprintln!("error: {motivo}");
        return 1;
    }
    // Si la persona no existe, no hay nada que agregar.
    match persona_existe(&store, &persona) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("error: no está la persona {persona} en el roster");
            return 1;
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    }
    if let Err(message) = ticket_store::miembro_de_proyecto(&store, &proyecto, &persona, quitar) {
        eprintln!("error: {message}");
        return 1;
    }
    print_line(&format!(
        "proyecto {proyecto}: {persona} {}",
        if quitar { "sacado" } else { "agregado" }
    ));
    0
}

/// `docs team`: el roster de los equipos.
pub fn command_team(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        Some("add") => command_team_add(&args[1..]),
        Some("member") => command_team_member(&args[1..]),
        _ => {
            eprintln!(
                "error: uso: docs team add --id <equipo> --name <nombre> [--lead <discord_id>] | docs team member --team <t> --person <discord_id> [--remove]"
            );
            2
        }
    }
}

/// Registra un equipo: sus miembros y su líder.
fn command_team_add(args: &[String]) -> u8 {
    let Some(id) = option(args, "--id").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --id (el id del equipo)");
        return 2;
    };
    let Some(nombre) = option(args, "--name").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --name (el nombre del equipo)");
        return 2;
    };
    let lead = option(args, "--lead");
    let (store, ctx) = match abrir_contexto(args) {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = permiso_roster(&ctx) {
        eprintln!("error: {motivo}");
        return 1;
    }
    // El líder es una persona: si no está en el roster, no lo es.
    if let Some(lead) = &lead {
        match persona_existe(&store, lead) {
            Ok(true) => {}
            Ok(false) => {
                eprintln!("error: no está la persona {lead} en el roster");
                return 1;
            }
            Err(message) => {
                eprintln!("error: {message}");
                return 1;
            }
        }
    }
    if let Err(message) = ticket_store::upsert_equipo(&store, &id, &nombre, lead.as_deref()) {
        eprintln!("error: {message}");
        return 1;
    }
    print_line(&format!("equipo {id}: {nombre}"));
    0
}

/// Agrega o saca a una persona de un equipo.
fn command_team_member(args: &[String]) -> u8 {
    let Some(equipo) = option(args, "--team").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --team (el equipo)");
        return 2;
    };
    let Some(persona) = option(args, "--person").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --person (el id de Discord de la persona)");
        return 2;
    };
    let quitar = args.iter().any(|a| a == "--remove");
    let (store, ctx) = match abrir_contexto(args) {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = permiso_miembros_equipo(&ctx, &equipo) {
        eprintln!("error: {motivo}");
        return 1;
    }
    match persona_existe(&store, &persona) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("error: no está la persona {persona} en el roster");
            return 1;
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    }
    if let Err(message) = ticket_store::miembro_de_equipo(&store, &equipo, &persona, quitar) {
        eprintln!("error: {message}");
        return 1;
    }
    print_line(&format!(
        "equipo {equipo}: {persona} {}",
        if quitar { "sacado" } else { "agregado" }
    ));
    0
}

/// `docs ticket`: crea, muestra y mueve un ticket.
pub fn command_ticket(args: &[String]) -> u8 {
    if args.first().map(String::as_str) == Some("create") {
        return command_ticket_create(&args[1..]);
    }
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del ticket");
        return 2;
    };
    let store = match super::store::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let actor = match actor_de(args) {
        Ok(actor) => actor,
        Err(message) => {
            eprintln!("error: {message}");
            return 2;
        }
    };
    let ctx = match Contexto::nuevo(&store, actor) {
        Ok(ctx) => ctx,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let ticket = match ticket_store::get(&store, &id) {
        Ok(Some(ticket)) => ticket,
        Ok(None) => {
            eprintln!("error: no está el ticket {id}");
            return 1;
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if !ctx.puede_ver(&ticket) {
        eprintln!("error: no tenés permiso para ver el ticket {id}");
        return 1;
    }

    let acciones = [
        args.iter().any(|a| a == "--transition"),
        args.iter().any(|a| a == "--version"),
        args.iter().any(|a| a == "--comment"),
        args.iter().any(|a| a == "--block"),
        args.iter().any(|a| a == "--resolve-block"),
        args.iter().any(|a| a == "--verify"),
        args.iter().any(|a| a == "--verdict"),
        args.iter().any(|a| a == "--merge"),
        args.iter().any(|a| a == "--blocked-by"),
        args.iter().any(|a| a == "--unblocks"),
    ];
    if acciones.iter().filter(|on| **on).count() > 1 {
        eprintln!(
            "error: solo una acción por ticket (--transition, --version, --comment, --block, --resolve-block, --verify, --verdict, --merge, --blocked-by o --unblocks)"
        );
        return 2;
    }

    if args.iter().any(|a| a == "--transition") {
        return transicionar(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--version") {
        return versionar(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--comment") {
        return comentar(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--block") {
        return bloquear(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--resolve-block") {
        return resolver_bloqueo(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--verify") {
        return verificar(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--verdict") {
        return veredicto(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--merge") {
        return unificar(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--blocked-by") {
        return bloquear_por(&store, &ctx, &ticket, args);
    }
    if args.iter().any(|a| a == "--unblocks") {
        return desbloquear_por(&store, &ctx, &ticket, args);
    }

    mostrar(&store, &ctx, &ticket, args)
}

/// `docs tickets`: la lista, con filtro por estado y por ejecutor.
pub fn command_tickets(args: &[String]) -> u8 {
    let store = match super::store::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let actor = match actor_de(args) {
        Ok(actor) => actor,
        Err(message) => {
            eprintln!("error: {message}");
            return 2;
        }
    };
    let ctx = match Contexto::nuevo(&store, actor) {
        Ok(ctx) => ctx,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let filtros = ticket_store::Filtros {
        state: option(args, "--state"),
        executor: option(args, "--executor"),
        project: option(args, "--project"),
        role: option(args, "--role"),
        assignee: option(args, "--assignee"),
    };
    match ticket_store::list(&store, &filtros) {
        Ok(tickets) => {
            for ticket in tickets
                .iter()
                .filter(|ticket| ctx.puede_ver(ticket))
                .take(limit)
            {
                print_line(&format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    ticket.id,
                    ticket.state,
                    ticket.kind,
                    ticket.executor,
                    ticket.role,
                    ticket.project,
                    ticket.assignee,
                    ticket.title
                ));
            }
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Crea el ticket: queda en DRAFT, con su primera versión.
fn command_ticket_create(args: &[String]) -> u8 {
    let Some(title) = option(args, "--title") else {
        eprintln!("error: falta --title (qué se hace, concreto)");
        return 2;
    };
    let kind = option(args, "--kind").unwrap_or_else(|| "gestion".to_string());
    let executor = option(args, "--executor").unwrap_or_default();
    let project = option(args, "--project").unwrap_or_default();
    let role = option(args, "--role").unwrap_or_default();
    let risk = option(args, "--risk").unwrap_or_else(|| "bajo".to_string());
    let origin = option(args, "--origin").unwrap_or_default();
    let reversible = option(args, "--reversible").unwrap_or_default();

    if project.is_empty() {
        eprintln!("error: falta --project (el proyecto del ticket)");
        return 2;
    }
    if role.is_empty() {
        eprintln!("error: falta --role (el rol del trabajo)");
        return 2;
    }
    if !TIPOS.contains(&kind.as_str()) {
        eprintln!(
            "error: tipo desconocido: {kind} (valores: {})",
            TIPOS.join(", ")
        );
        return 2;
    }
    if !EJECUTORES.contains(&executor.as_str()) {
        eprintln!(
            "error: ejecutor desconocido: {executor} (valores: {})",
            EJECUTORES.join(", ")
        );
        return 2;
    }
    if !RIESGOS.contains(&risk.as_str()) {
        eprintln!(
            "error: riesgo desconocido: {risk} (valores: {})",
            RIESGOS.join(", ")
        );
        return 2;
    }
    let actor = match actor_de(args) {
        Ok(actor) => actor,
        Err(message) => {
            eprintln!("error: {message}");
            return 2;
        }
    };
    if actor.role != "oas" && actor.role != "persona" {
        eprintln!("error: crear un ticket es del OAS o de una persona");
        return 1;
    }

    let contract = match leer_contrato(args) {
        Ok(contract) => contract,
        Err(message) => {
            eprintln!("error: {message}");
            return 2;
        }
    };
    if contract.trim().is_empty() {
        eprintln!("error: el contrato está vacío");
        return 2;
    }

    let store = match super::store::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let ctx = match Contexto::nuevo(&store, actor) {
        Ok(ctx) => ctx,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if let Err(motivo) = permiso_abrir(&ctx, &project, &role) {
        eprintln!("error: {motivo}");
        return 1;
    }
    // El ticket que este destraba: queda esperando al que se abre.
    let bloqueado = match option(args, "--blocks") {
        Some(id) => {
            let otro = match ticket_store::get(&store, &id) {
                Ok(Some(otro)) => otro,
                Ok(None) => {
                    eprintln!("error: no está el ticket {id}");
                    return 1;
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    return 1;
                }
            };
            // Quien no puede ver el ticket bloqueado no declara la relación.
            if ctx.actor.role != "oas" && !ctx.puede_ver(&otro) {
                eprintln!("error: no tenés permiso sobre el ticket {id}");
                return 1;
            }
            Some(otro)
        }
        None => None,
    };
    let id = match ticket_store::siguiente_id(&store) {
        Ok(id) => id,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let ahora = timestamp();
    let ticket = Ticket {
        id: id.clone(),
        title,
        kind,
        executor,
        role,
        project,
        state: "DRAFT".to_string(),
        state_before: String::new(),
        version: 1,
        contract_hash: hash(&contract),
        risk,
        reversible,
        origin,
        assignee: String::new(),
        verdict: String::new(),
        created_at: ahora.clone(),
        updated_at: ahora,
    };
    // La relación de bloqueo vive en el evento de apertura: el ticket nuevo
    // declara lo que bloquea.
    let extra: Vec<(&str, serde_json::Value)> = match &bloqueado {
        Some(otro) => vec![("blocks", serde_json::json!([otro.id.clone()]))],
        None => Vec::new(),
    };
    if let Err(message) = ticket_store::crear(&store, &ticket, &contract, &ctx.actor, &extra) {
        eprintln!("error: {message}");
        return 1;
    }
    // Y el ticket bloqueado queda esperando: es un evento suyo.
    if let Some(otro) = bloqueado {
        let note = option(args, "--note").unwrap_or_else(|| format!("queda esperando a {id}"));
        if let Err(message) = ticket_store::esperar_a(&store, &otro, &ticket, &ctx.actor, &note) {
            eprintln!("error: {message}");
            return 1;
        }
    }
    print_line(&format!("{id}: DRAFT v1 {}", ticket.contract_hash));
    0
}

/// Mueve el ticket a otro estado.
fn transicionar(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(destino) = option(args, "--transition") else {
        eprintln!("error: falta --transition (el estado destino)");
        return 2;
    };
    let policy = Policy::cargar();
    if let Err(motivo) = permiso_transicion(ctx, ticket, &destino) {
        eprintln!("error: {motivo}");
        return 1;
    }
    if let Err(motivo) = transicion(ticket, &destino, &ctx.actor, &policy) {
        eprintln!("error: {motivo}");
        return 1;
    }
    let note = option(args, "--note").unwrap_or_default();
    // Tomar es atómico: lo decide el motor, no la lectura del estado.
    let resultado = if ticket.state == "READY" && destino == "IN_PROGRESS" {
        ticket_store::tomar(store, ticket, &ctx.actor)
    } else {
        ticket_store::mover(store, ticket, &destino, &ctx.actor, &note)
    };
    match resultado {
        Ok(()) => {
            print_line(&format!("{}: {} → {destino}", ticket.id, ticket.state));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Publica una versión nueva del contrato: solo el OAS.
fn versionar(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    if ctx.actor.role != "oas" {
        eprintln!("error: versionar el contrato es del OAS");
        return 1;
    }
    let contract = match leer_contrato(args) {
        Ok(contract) => contract,
        Err(message) => {
            eprintln!("error: {message}");
            return 2;
        }
    };
    let note = option(args, "--note").unwrap_or_default();
    match ticket_store::nueva_version(store, ticket, &contract, &ctx.actor, &note) {
        Ok((version, hash)) => {
            print_line(&format!("{}: v{version} {hash}", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Un comentario: no toca el contrato.
fn comentar(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(note) = option(args, "--note") else {
        eprintln!("error: falta --note (el comentario)");
        return 2;
    };
    if let Err(motivo) = permiso_comentar(ctx, ticket) {
        eprintln!("error: {motivo}");
        return 1;
    }
    match ticket_store::comentario(store, ticket, &ctx.actor, &note) {
        Ok(_) => {
            print_line(&format!("{}: comentario", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Un bloqueo: parcial (el ticket sigue) o total (el ticket para).
fn bloquear(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(note) = option(args, "--note") else {
        eprintln!("error: falta --note (qué falta, qué intentó y quién puede decidir)");
        return 2;
    };
    let total = args.iter().any(|a| a == "--total");
    if let Err(motivo) = permiso_bloquear(ctx, ticket) {
        eprintln!("error: {motivo}");
        return 1;
    }
    if total && ticket.state != "IN_PROGRESS" {
        eprintln!(
            "error: un bloqueo total sale de IN_PROGRESS (está {})",
            ticket.state
        );
        return 1;
    }
    match ticket_store::bloquear(store, ticket, &ctx.actor, &note, total) {
        Ok(id) => {
            print_line(&format!("{}: bloqueo {id}", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El bloqueo queda resuelto.
fn resolver_bloqueo(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(bloqueado) = option(args, "--resolve-block") else {
        eprintln!("error: falta --resolve-block <id-evento> (el bloqueo a levantar)");
        return 2;
    };
    if let Err(motivo) = permiso_resolver(ctx, ticket) {
        eprintln!("error: {motivo}");
        return 1;
    }
    match ticket_store::resolver_bloqueo(store, ticket, &bloqueado, &ctx.actor) {
        Ok(()) => {
            print_line(&format!("{}: bloqueo {bloqueado} resuelto", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El veredicto de calidad: se escribe y el estado no se mueve.
fn veredicto(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(verdict) = option(args, "--verdict") else {
        eprintln!("error: falta --verdict (aprobado, aprobado con reparos o rechazado)");
        return 2;
    };
    if !VERDICTOS.contains(&verdict.as_str()) {
        eprintln!(
            "error: veredicto desconocido: {verdict} (valores: {})",
            VERDICTOS.join(", ")
        );
        return 2;
    }
    if let Err(motivo) = permiso_veredicto(ctx, ticket) {
        eprintln!("error: {motivo}");
        return 1;
    }
    let note = option(args, "--note").unwrap_or_default();
    match ticket_store::veredicto(store, ticket, &ctx.actor, &verdict, &note) {
        Ok(_) => {
            print_line(&format!("{}: veredicto {verdict}", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// La unificación de duplicados: solo el OAS.
fn unificar(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(hasta) = option(args, "--into") else {
        eprintln!("error: falta --into (el ticket que sobrevive)");
        return 2;
    };
    if ctx.actor.role != "oas" {
        eprintln!("error: unificar duplicados es del OAS");
        return 1;
    }
    if hasta == ticket.id {
        eprintln!("error: un ticket no se unifica consigo mismo");
        return 1;
    }
    // El ticket que sobrevive tiene que estar: si no, el duplicado queda
    // apuntando a la nada.
    match ticket_store::get(store, &hasta) {
        Ok(Some(_)) => {}
        Ok(None) => {
            eprintln!("error: no está el ticket {hasta}");
            return 1;
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    }
    let note = option(args, "--note").unwrap_or_default();
    match ticket_store::unificar(store, ticket, &ctx.actor, &hasta, &note) {
        Ok(_) => {
            print_line(&format!("{}: unificado en {hasta}", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El ticket queda esperando a otro: la pareja del bloqueo.
///
/// El que espera lo declara: el OAS o el ejecutor del ticket.
fn bloquear_por(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(bloqueador) = option(args, "--blocked-by") else {
        eprintln!("error: falta --blocked-by <T-009> (el ticket que bloquea)");
        return 2;
    };
    if let Err(motivo) = permiso_relacion(ctx, ticket) {
        eprintln!("error: {motivo}");
        return 1;
    }
    let otro = match ticket_store::get(store, &bloqueador) {
        Ok(Some(otro)) => otro,
        Ok(None) => {
            eprintln!("error: no está el ticket {bloqueador}");
            return 1;
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if otro.id == ticket.id {
        eprintln!("error: un ticket no se bloquea con sí mismo");
        return 1;
    }
    let note = option(args, "--note").unwrap_or_default();
    match ticket_store::bloquear_por(store, ticket, &otro, &ctx.actor, &note) {
        Ok(()) => {
            print_line(&format!("{}: espera a {bloqueador}", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El bloqueo por relación se levanta: solo el OAS.
fn desbloquear_por(store: &Store, ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(bloqueador) = option(args, "--unblocks") else {
        eprintln!("error: falta --unblocks <T-009> (el ticket que deja de bloquear)");
        return 2;
    };
    if ctx.actor.role != "oas" {
        eprintln!("error: levantar el bloqueo de una relación es del OAS");
        return 1;
    }
    let otro = match ticket_store::get(store, &bloqueador) {
        Ok(Some(otro)) => otro,
        Ok(None) => {
            eprintln!("error: no está el ticket {bloqueador}");
            return 1;
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    // El bloqueo tiene que estar: levantar lo que no está, no levanta nada.
    let activos = match ticket_store::bloqueos(store, &ticket.id) {
        Ok(activos) => activos,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if !activos.iter().any(|bloqueo| bloqueo.block_id == bloqueador) {
        eprintln!("error: {bloqueador} no bloquea a {}", ticket.id);
        return 1;
    }
    let note = option(args, "--note").unwrap_or_default();
    match ticket_store::desbloquear_por(store, ticket, &otro, &ctx.actor, &note) {
        Ok(()) => {
            print_line(&format!("{}: {bloqueador} ya no lo bloquea", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El hash de la versión vigente: el ejecutor lo compara antes de empezar.
fn verificar(_store: &Store, _ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    match option(args, "--hash") {
        Some(hash) => {
            if hash == ticket.contract_hash {
                print_line(&format!("{}: v{} {hash}", ticket.id, ticket.version));
                0
            } else {
                eprintln!(
                    "error: el contrato cambió: la versión vigente es v{} {}",
                    ticket.version, ticket.contract_hash
                );
                1
            }
        }
        None => {
            print_line(&format!(
                "{}: v{} {}",
                ticket.id, ticket.version, ticket.contract_hash
            ));
            0
        }
    }
}

/// Muestra el ticket: el resumen y, si pide, una parte.
fn mostrar(store: &Store, _ctx: &Contexto, ticket: &Ticket, args: &[String]) -> u8 {
    if let Some(campo) = option(args, "--field") {
        return match campo.as_str() {
            "state" => {
                print_line(&ticket.state);
                0
            }
            "hash" => {
                print_line(&ticket.contract_hash);
                0
            }
            "contract" => match ticket_store::contrato_texto(store, &ticket.id) {
                Ok(Some(contract)) => {
                    print_line(&contract);
                    0
                }
                Ok(None) => {
                    eprintln!("error: el ticket {} no tiene contrato", ticket.id);
                    1
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    1
                }
            },
            "assignee" => {
                print_line(&ticket.assignee);
                0
            }
            "project" => {
                print_line(&ticket.project);
                0
            }
            "role" => {
                print_line(&ticket.role);
                0
            }
            "verdict" => {
                print_line(&ticket.verdict);
                0
            }
            "blockers" => match ticket_store::bloqueos(store, &ticket.id) {
                Ok(bloqueos) => {
                    for bloqueo in bloqueos {
                        print_line(&format!(
                            "{}\t{}\t{}\t{}\t{}",
                            bloqueo.id, bloqueo.actor, bloqueo.at, bloqueo.note, bloqueo.block_id
                        ));
                    }
                    0
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    1
                }
            },
            "blocks" => match ticket_store::bloques_de(store, &ticket.id) {
                Ok(bloques) => {
                    for bloque in bloques {
                        print_line(&bloque);
                    }
                    0
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    1
                }
            },
            "events" => match ticket_store::eventos_de(store, &format!("ticket:{}", ticket.id)) {
                Ok(eventos) => {
                    for evento in eventos {
                        print_line(&format!(
                            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            evento.id,
                            evento.ts,
                            evento.kind,
                            evento.actor,
                            evento.actor_id,
                            evento.state,
                            evento.ref_doc
                        ));
                    }
                    0
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    1
                }
            },
            otro => {
                eprintln!(
                    "error: campo desconocido: {otro} (contract, state, hash, blockers, blocks, events, assignee, project, role, verdict)"
                );
                2
            }
        };
    }

    print_line(&format!("id: {}", ticket.id));
    print_line(&format!("titulo: {}", ticket.title));
    print_line(&format!("tipo: {}", ticket.kind));
    print_line(&format!("ejecutor: {}", ticket.executor));
    print_line(&format!("rol: {}", ticket.role));
    print_line(&format!("proyecto: {}", ticket.project));
    print_line(&format!("estado: {}", ticket.state));
    print_line(&format!("version: {}", ticket.version));
    print_line(&format!("hash: {}", ticket.contract_hash));
    print_line(&format!("riesgo: {}", ticket.risk));
    if !ticket.reversible.is_empty() {
        print_line(&format!("reversible: {}", ticket.reversible));
    }
    if !ticket.assignee.is_empty() {
        print_line(&format!("asignado: {}", ticket.assignee));
    }
    if !ticket.verdict.is_empty() {
        print_line(&format!("veredicto: {}", ticket.verdict));
    }
    if !ticket.origin.is_empty() {
        print_line(&format!("origen: {}", ticket.origin));
    }
    print_line(&format!("creado: {}", ticket.created_at));
    print_line(&format!("actualizado: {}", ticket.updated_at));

    match ticket_store::bloqueos(store, &ticket.id) {
        Ok(bloqueos) => {
            if !bloqueos.is_empty() {
                print_line("bloqueos activos:");
                for bloqueo in bloqueos {
                    print_line(&format!(
                        "  {} {}: {}",
                        bloqueo.id, bloqueo.actor, bloqueo.note
                    ));
                }
            }
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    }

    match ticket_store::bloques_de(store, &ticket.id) {
        Ok(bloques) => {
            if !bloques.is_empty() {
                print_line("bloquea a:");
                for bloque in bloques {
                    print_line(&format!("  {bloque}"));
                }
            }
        }
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    }

    if let Ok(Some(contract)) = ticket_store::contrato_texto(store, &ticket.id) {
        print_line("contrato:");
        print_line(&contract);
    }
    0
}

/// El contrato: el archivo, o la entrada estándar si es `-`.
fn leer_contrato(args: &[String]) -> Result<String, String> {
    let Some(file) = option(args, "--file") else {
        return Err("falta --file (el contrato)".to_string());
    };
    if file == "-" {
        let mut texto = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut texto)
            .map_err(|e| format!("no se pudo leer la entrada: {e}"))?;
        return Ok(texto);
    }
    std::fs::read_to_string(&file).map_err(|e| format!("no se pudo leer {file}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un actor de prueba.
    fn actor(role: &str) -> Actor {
        Actor {
            role: role.to_string(),
            id: None,
            work_role: None,
        }
    }

    /// Un ticket de prueba.
    fn ticket(estado: &str, kind: &str, risk: &str) -> Ticket {
        Ticket {
            id: "T-001".to_string(),
            title: "algo".to_string(),
            kind: kind.to_string(),
            executor: "cag".to_string(),
            role: "developer".to_string(),
            project: "alpha".to_string(),
            state: estado.to_string(),
            state_before: String::new(),
            version: 1,
            contract_hash: "abc".to_string(),
            risk: risk.to_string(),
            reversible: String::new(),
            origin: String::new(),
            assignee: String::new(),
            verdict: String::new(),
            created_at: "2026-12-17T00:00:00.000Z".to_string(),
            updated_at: "2026-12-17T00:00:00.000Z".to_string(),
        }
    }

    #[test]
    fn la_escalera_de_un_ticket_de_codigo() {
        let policy = Policy::por_defecto();
        let draft = ticket("DRAFT", "codigo", "bajo");
        // El OAS no aprueba código: lo aprueba una persona.
        assert!(transicion(&draft, "APPROVED", &actor("oas"), &policy).is_err());
        assert!(transicion(&draft, "APPROVED", &actor("persona"), &policy).is_ok());
        assert!(transicion(&draft, "NEEDS_INFO", &actor("oas"), &policy).is_ok());
    }

    #[test]
    fn la_gestion_de_bajo_riesgo_se_aprueba_sola() {
        let policy = Policy::por_defecto();
        let gestion = ticket("DRAFT", "gestion", "bajo");
        assert!(transicion(&gestion, "APPROVED", &actor("oas"), &policy).is_ok());
        let media = ticket("DRAFT", "gestion", "medio");
        assert!(transicion(&media, "APPROVED", &actor("oas"), &policy).is_err());
    }

    #[test]
    fn el_codigo_no_se_aprueba_solo_aunque_la_politica_lo_diga() {
        let policy = Policy {
            auto: vec![("codigo".to_string(), "bajo".to_string())],
        };
        let codigo = ticket("DRAFT", "codigo", "bajo");
        assert!(transicion(&codigo, "APPROVED", &actor("oas"), &policy).is_err());
    }

    #[test]
    fn solo_el_ejecutor_toma_el_ticket() {
        let policy = Policy::por_defecto();
        let ready = ticket("READY", "codigo", "bajo");
        assert!(transicion(&ready, "IN_PROGRESS", &actor("cag"), &policy).is_ok());
        assert!(transicion(&ready, "IN_PROGRESS", &actor("oas"), &policy).is_err());
        assert!(transicion(&ready, "IN_PROGRESS", &actor("persona"), &policy).is_err());
    }

    #[test]
    fn quien_toma_es_del_rol_del_ticket() {
        let policy = Policy::por_defecto();
        let mut listo = ticket("READY", "codigo", "bajo");
        listo.executor = "persona".to_string();
        let mut persona = actor("persona");
        persona.work_role = Some("developer".to_string());
        assert!(transicion(&listo, "IN_PROGRESS", &persona, &policy).is_ok());
        persona.work_role = Some("diseñador".to_string());
        let error = transicion(&listo, "IN_PROGRESS", &persona, &policy)
            .expect_err("otro rol no puede tomarlo");
        assert!(error.contains("rol"), "{error}");
    }

    #[test]
    fn el_oas_desbloquea_y_el_revisor_pide_cambios() {
        let policy = Policy::por_defecto();
        let bloqueado = ticket("BLOCKED", "codigo", "bajo");
        assert!(transicion(&bloqueado, "IN_PROGRESS", &actor("oas"), &policy).is_ok());
        assert!(transicion(&bloqueado, "IN_PROGRESS", &actor("cag"), &policy).is_err());
        let revision = ticket("IN_REVIEW", "codigo", "bajo");
        assert!(transicion(&revision, "IN_PROGRESS", &actor("persona"), &policy).is_ok());
        assert!(transicion(&revision, "DONE", &actor("auto"), &policy).is_ok());
    }

    #[test]
    fn needs_info_vuelve_al_estado_del_que_venia() {
        let policy = Policy::por_defecto();
        let mut info = ticket("NEEDS_INFO", "codigo", "bajo");
        info.state_before = "DRAFT".to_string();
        assert!(transicion(&info, "DRAFT", &actor("oas"), &policy).is_ok());
        assert!(transicion(&info, "READY", &actor("oas"), &policy).is_err());
    }

    #[test]
    fn un_ticket_cerrado_no_se_mueve() {
        let policy = Policy::por_defecto();
        let done = ticket("DONE", "codigo", "bajo");
        assert!(transicion(&done, "IN_PROGRESS", &actor("oas"), &policy).is_err());
        let cancelado = ticket("CANCELLED", "codigo", "bajo");
        assert!(transicion(&cancelado, "IN_PROGRESS", &actor("oas"), &policy).is_err());
    }

    #[test]
    fn cancelar_es_del_oas_o_de_una_persona() {
        let policy = Policy::por_defecto();
        let draft = ticket("DRAFT", "codigo", "bajo");
        assert!(transicion(&draft, "CANCELLED", &actor("persona"), &policy).is_ok());
        assert!(transicion(&draft, "CANCELLED", &actor("oas"), &policy).is_ok());
        assert!(transicion(&draft, "CANCELLED", &actor("cag"), &policy).is_err());
    }

    #[test]
    fn cada_transicion_de_la_tabla_existe_en_el_codigo() {
        let policy = Policy::por_defecto();
        for (de, a, quien) in TRANSICIONES {
            let mut ticket = ticket(if *de == "*" { "DRAFT" } else { de }, "codigo", "bajo");
            ticket.state_before = "DRAFT".to_string();
            assert!(
                transicion(&ticket, a, &actor(quien), &policy).is_ok(),
                "el código no permite {de} → {a} por {quien}"
            );
        }
    }

    /// Las celdas de una fila de tabla: las del medio, sin los bordes.
    fn celdas_de(linea: &str) -> Vec<String> {
        let texto = linea.trim();
        if !texto.starts_with('|') {
            return Vec::new();
        }
        texto
            .trim_matches('|')
            .split('|')
            .map(|celda| celda.trim().to_string())
            .collect()
    }

    /// Las filas de la tabla de transiciones de un documento.
    ///
    /// La tabla se reconoce por su encabezado: `| From | To |` en el core y
    /// `| De | A |` en la skill. Lo que sigue son filas de estados.
    fn filas_de_transicion(doc: &str) -> Vec<Vec<String>> {
        let mut filas = Vec::new();
        let mut dentro = false;
        for linea in doc.lines() {
            let celdas = celdas_de(linea);
            if !dentro {
                dentro = celdas.len() >= 2
                    && (celdas[0] == "From" || celdas[0] == "De")
                    && (celdas[1] == "To" || celdas[1] == "A");
                continue;
            }
            if !linea.trim_start().starts_with('|') {
                break;
            }
            // La fila de guiones cierra el encabezado, no es una transición.
            if celdas.first().map(|c| c.starts_with('-')).unwrap_or(false) {
                continue;
            }
            filas.push(celdas);
        }
        filas
    }

    /// Si la tabla documenta la transición, en la fila exacta.
    ///
    /// La fila tiene que ser la de la transición: `| `DRAFT` | `NEEDS_INFO` |`.
    /// Buscar "alguna línea que mencione los dos estados" deja pasar la fila
    /// de `NEEDS_INFO` por casualidad.
    fn documenta_la_transicion(filas: &[Vec<String>], de: &str, a: &str) -> bool {
        filas.iter().any(|fila| {
            if fila.len() < 2 {
                return false;
            }
            let origen = if de == "*" {
                // El comodín no es un estado: cada documento lo nombra como
                // puede ("cualquiera", "any").
                fila[0] == "cualquiera" || fila[0] == "any"
            } else {
                fila[0] == format!("`{de}`")
            };
            origen && fila[1] == format!("`{a}`")
        })
    }

    /// Los estados que la tabla nombra en su primera y segunda columna.
    ///
    /// Solo los que van entre backticks: lo demás es prosa de la tabla.
    fn estados_de_la_tabla(filas: &[Vec<String>]) -> Vec<String> {
        let mut estados = Vec::new();
        for fila in filas {
            for celda in fila.iter().take(2) {
                let Some(estado) = celda
                    .strip_prefix('`')
                    .and_then(|resto| resto.strip_suffix('`'))
                else {
                    continue;
                };
                if !estados.iter().any(|e| e == estado) {
                    estados.push(estado.to_string());
                }
            }
        }
        estados
    }

    /// Los dos sentidos de la sincronía: el código tiene sus transiciones en
    /// el documento, y el documento no tiene estados que el código ignore.
    fn sincronia_de_transiciones(doc: &str, nombre: &str) {
        let filas = filas_de_transicion(doc);
        assert!(
            !filas.is_empty(),
            "{nombre} no tiene la tabla de transiciones"
        );
        for (de, a, _) in TRANSICIONES {
            assert!(
                documenta_la_transicion(&filas, de, a),
                "{nombre} no documenta la transición {de} → {a}"
            );
        }
        for estado in estados_de_la_tabla(&filas) {
            assert!(
                ESTADOS.contains(&estado.as_str()),
                "{nombre} documenta el estado {estado} y el código no lo tiene"
            );
        }
    }

    #[test]
    fn la_skill_documenta_los_mismos_estados() {
        let skill = include_str!("../../../core/content/skills/ticket/SKILL.md");
        for estado in ESTADOS {
            assert!(
                skill.contains(estado),
                "la skill no menciona el estado {estado}"
            );
        }
        sincronia_de_transiciones(skill, "la skill");
    }

    /// El modelo vive en el core: el documento y el codigo no pueden separarse.
    #[test]
    fn el_documento_del_core_documenta_los_mismos_estados() {
        let doc = include_str!("../../../core/docs/TICKETS.md");
        for estado in ESTADOS {
            assert!(
                doc.contains(estado),
                "el documento del core no menciona el estado {estado}"
            );
        }
        sincronia_de_transiciones(doc, "el documento del core");
    }

    // -----------------------------------------------------------------------
    // Los permisos: se aplican en runtime, no por cortesía del agente.
    // -----------------------------------------------------------------------

    /// Una base de prueba, en un archivo temporal.
    fn base(nombre: &str) -> Store {
        let path = std::env::temp_dir().join(format!(
            "docs-permisos-{nombre}-{}.db",
            crate::domain::store::unique()
        ));
        let store = Store::open(&path.to_string_lossy()).expect("no se pudo abrir la base");
        store.migrate().expect("no se pudo crear el esquema");
        store
    }

    /// Siembra el roster: una persona en un proyecto, con su rol.
    fn roster(store: &Store, persona_id: &str, rol: &str, proyecto: &str) {
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?, 'worker', ?, ?, '2026-12-17T00:00:00.000Z')",
                &[
                    serde_json::Value::from(format!("worker:{persona_id}")),
                    serde_json::Value::from(persona_id),
                    serde_json::Value::from(
                        serde_json::json!({"discord_id": persona_id, "role": rol, "team": "core"})
                            .to_string(),
                    ),
                ],
            )
            .expect("no se pudo sembrar la persona");
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?, 'project', ?, ?, '2026-12-17T00:00:00.000Z')",
                &[
                    serde_json::Value::from(format!("project:{proyecto}")),
                    serde_json::Value::from(proyecto),
                    serde_json::Value::from(
                        serde_json::json!({"discord_channel_id": "c1", "po": "", "members": [persona_id]})
                            .to_string(),
                    ),
                ],
            )
            .expect("no se pudo sembrar el proyecto");
    }

    /// El contexto de una persona del roster.
    fn contexto_de(store: &Store, id: &str) -> Contexto {
        Contexto::nuevo(
            store,
            Actor {
                role: "persona".to_string(),
                id: Some(id.to_string()),
                work_role: None,
            },
        )
        .expect("no se pudo armar el contexto")
    }

    /// El contexto del OAS.
    fn contexto_oas(store: &Store) -> Contexto {
        Contexto::nuevo(store, actor("oas")).expect("no se pudo armar el contexto")
    }

    /// Un ticket creado en la base, con su primer evento.
    fn ticket_en_base(store: &Store, id: &str) -> Ticket {
        let mut nuevo = ticket("DRAFT", "codigo", "bajo");
        nuevo.id = id.to_string();
        ticket_store::crear(store, &nuevo, "el contrato", &actor("oas"), &[])
            .expect("no se pudo crear");
        ticket_store::get(store, id)
            .expect("no se pudo leer")
            .expect("no está")
    }

    // -----------------------------------------------------------------------
    // El roster, el veredicto, la unificación y la relación de bloqueo.
    // -----------------------------------------------------------------------

    #[test]
    fn el_roster_escrito_habilita_los_permisos_del_runtime() {
        let store = base("roster-cmd");
        ticket_store::upsert_persona(&store, "111", "Ana", "developer", Some("core"))
            .expect("no se pudo escribir");
        ticket_store::upsert_proyecto(&store, "alpha", "Alpha", Some("111"), Some("c1"))
            .expect("no se pudo escribir");
        ticket_store::upsert_equipo(&store, "core", "Core", Some("111"))
            .expect("no se pudo escribir");
        ticket_store::miembro_de_proyecto(&store, "alpha", "111", false)
            .expect("no se pudo escribir");

        // La persona existe para el runtime: ve su proyecto y su rol.
        let ctx = contexto_de(&store, "111");
        let suyo = ticket("DRAFT", "codigo", "bajo");
        assert!(ctx.puede_ver(&suyo));

        // Sin roster, la persona no existe: no ve nada.
        let sin_roster = contexto_de(&store, "222");
        assert!(!sin_roster.puede_ver(&suyo));
    }

    #[test]
    fn el_veredicto_usa_el_vocabulario_cerrado_y_no_mueve_el_estado() {
        let store = base("veredicto-cmd");
        let guardado = ticket_en_base(&store, "T-001");
        let ctx = contexto_oas(&store);

        let codigo = veredicto(
            &store,
            &ctx,
            &guardado,
            &["--verdict".to_string(), "aprobado con reparos".to_string()],
        );
        assert_eq!(codigo, 0);
        let guardado = ticket_store::get(&store, "T-001")
            .expect("lee")
            .expect("existe");
        assert_eq!(guardado.verdict, "aprobado con reparos");
        assert_eq!(guardado.state, "DRAFT");

        // Un veredicto fuera del vocabulario no pasa.
        let codigo = veredicto(
            &store,
            &ctx,
            &guardado,
            &["--verdict".to_string(), "bueno".to_string()],
        );
        assert_eq!(codigo, 2);
    }

    #[test]
    fn la_unificacion_es_del_oas_y_cancela_el_duplicado() {
        let store = base("unificar-cmd");
        let duplicado = ticket_en_base(&store, "T-001");
        let _sobreviviente = ticket_en_base(&store, "T-002");
        let ctx = contexto_oas(&store);

        let codigo = unificar(
            &store,
            &ctx,
            &duplicado,
            &["--into".to_string(), "T-002".to_string()],
        );
        assert_eq!(codigo, 0);
        let cancelado = ticket_store::get(&store, "T-001")
            .expect("lee")
            .expect("existe");
        assert_eq!(cancelado.state, "CANCELLED");
        let vivo = ticket_store::get(&store, "T-002")
            .expect("lee")
            .expect("existe");
        assert_eq!(vivo.state, "DRAFT");

        // Una persona no unifica: solo el OAS.
        let persona = contexto_de(&store, "222");
        let codigo = unificar(
            &store,
            &persona,
            &duplicado,
            &["--into".to_string(), "T-002".to_string()],
        );
        assert_eq!(codigo, 1);
    }

    #[test]
    fn la_relacion_de_bloqueo_deja_la_pareja_en_el_log() {
        let store = base("relacion-cmd");
        let bloqueado = ticket_en_base(&store, "T-001");
        let _bloqueador = ticket_en_base(&store, "T-002");
        let ctx = contexto_oas(&store);

        let codigo = bloquear_por(
            &store,
            &ctx,
            &bloqueado,
            &["--blocked-by".to_string(), "T-002".to_string()],
        );
        assert_eq!(codigo, 0);
        let activos = ticket_store::bloqueos(&store, "T-001").expect("lee");
        assert_eq!(activos.len(), 1);
        assert_eq!(activos[0].block_id, "T-002");
        assert_eq!(
            ticket_store::bloques_de(&store, "T-002").expect("lee"),
            vec!["T-001".to_string()]
        );

        // Levantar el bloqueo es del OAS.
        let persona = contexto_de(&store, "222");
        let codigo = desbloquear_por(
            &store,
            &persona,
            &bloqueado,
            &["--unblocks".to_string(), "T-002".to_string()],
        );
        assert_eq!(codigo, 1);

        let codigo = desbloquear_por(
            &store,
            &ctx,
            &bloqueado,
            &["--unblocks".to_string(), "T-002".to_string()],
        );
        assert_eq!(codigo, 0);
        assert!(ticket_store::bloqueos(&store, "T-001")
            .expect("lee")
            .is_empty());
        assert!(ticket_store::bloques_de(&store, "T-002")
            .expect("lee")
            .is_empty());
    }

    #[test]
    fn la_guarda_del_tomar_no_deja_copia_del_responsable() {
        let store = base("guarda-cmd");
        let guardado = ticket_en_base(&store, "T-001");
        ticket_store::mover(&store, &guardado, "APPROVED", &actor("oas"), "aprobado")
            .expect("no se pudo mover");
        let guardado = ticket_store::get(&store, "T-001")
            .expect("lee")
            .expect("existe");
        ticket_store::mover(&store, &guardado, "READY", &actor("oas"), "listo")
            .expect("no se pudo mover");
        let guardado = ticket_store::get(&store, "T-001")
            .expect("lee")
            .expect("existe");

        ticket_store::tomar(&store, &guardado, &actor("cag")).expect("no se pudo tomar");

        // La fila de la guarda sale con el evento: no queda copia.
        let filas = store
            .query("SELECT COUNT(*) FROM ticket_claims", &[])
            .expect("no se pudo leer");
        assert_eq!(filas[0][0].as_i64().unwrap_or_default(), 0);
    }

    #[test]
    fn una_persona_ve_su_proyecto_y_su_rol() {
        let store = base("visibilidad");
        roster(&store, "111", "developer", "alpha");
        let ctx = contexto_de(&store, "111");

        let suyo = ticket("DRAFT", "codigo", "bajo");
        assert!(ctx.puede_ver(&suyo));

        let de_otro_rol = ticket("DRAFT", "codigo", "bajo");
        let de_otro_rol = Ticket {
            role: "diseñador".to_string(),
            ..de_otro_rol
        };
        assert!(!ctx.puede_ver(&de_otro_rol));

        let de_otro_proyecto = Ticket {
            project: "beta".to_string(),
            ..de_otro_rol.clone()
        };
        assert!(!ctx.puede_ver(&de_otro_proyecto));
    }

    #[test]
    fn el_oas_ve_todo_y_el_cag_solo_lo_suyo() {
        let store = base("visibilidad-agentes");
        let oas = Contexto::nuevo(
            &store,
            Actor {
                role: "oas".to_string(),
                id: None,
                work_role: None,
            },
        )
        .expect("contexto");
        let cag = Contexto::nuevo(
            &store,
            Actor {
                role: "cag".to_string(),
                id: None,
                work_role: None,
            },
        )
        .expect("contexto");
        let de_una_persona = Ticket {
            executor: "persona".to_string(),
            ..ticket("DRAFT", "codigo", "bajo")
        };
        assert!(oas.puede_ver(&de_una_persona));
        assert!(!cag.puede_ver(&de_una_persona));
        assert!(cag.puede_ver(&ticket("DRAFT", "codigo", "bajo")));
    }

    #[test]
    fn el_po_maneja_los_tickets_de_su_proyecto() {
        let store = base("po");
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('project:alpha', 'project', 'alpha', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"po": "111", "members": ["111", "222"]}).to_string(),
                )],
            )
            .expect("proyecto");
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('worker:111', 'worker', '111', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"discord_id": "111", "role": "developer", "team": "core"})
                        .to_string(),
                )],
            )
            .expect("persona");
        let ctx = contexto_de(&store, "111");
        let de_otro = Ticket {
            role: "diseñador".to_string(),
            assignee: "222".to_string(),
            ..ticket("DRAFT", "codigo", "bajo")
        };
        assert!(ctx.manda_en_el_grupo(&de_otro));
        assert!(ctx.puede_ver(&de_otro));
    }

    #[test]
    fn el_po_ve_los_tickets_sin_asignar_de_su_proyecto() {
        let store = base("po-visibilidad");
        // El PO del proyecto, con un rol que no es el del ticket.
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('project:alpha', 'project', 'alpha', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"po": "111", "members": ["111"]}).to_string(),
                )],
            )
            .expect("proyecto");
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('worker:111', 'worker', '111', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"discord_id": "111", "role": "diseñador", "team": "core"})
                        .to_string(),
                )],
            )
            .expect("persona");
        let ctx = contexto_de(&store, "111");
        // El ticket no tiene responsable: el PO tiene que verlo igual, o no
        // puede repartirlo.
        let sin_asignar = Ticket {
            role: "developer".to_string(),
            ..ticket("DRAFT", "codigo", "bajo")
        };
        assert!(ctx.puede_ver(&sin_asignar));
    }

    #[test]
    fn el_lider_ve_los_tickets_sin_asignar_de_su_equipo() {
        let store = base("lider-visibilidad");
        // El equipo del rol "developer", con su líder.
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('team:core', 'team', 'core', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"lead": "111", "members": ["222"]}).to_string(),
                )],
            )
            .expect("equipo");
        // El líder tiene otro rol: el ticket es del rol de un miembro.
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('worker:111', 'worker', '111', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"discord_id": "111", "role": "diseñador", "team": "core"})
                        .to_string(),
                )],
            )
            .expect("lider");
        store
            .execute(
                "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES ('worker:222', 'worker', '222', ?, '2026-12-17T00:00:00.000Z')",
                &[serde_json::Value::from(
                    serde_json::json!({"discord_id": "222", "role": "developer", "team": "core"})
                        .to_string(),
                )],
            )
            .expect("miembro");
        let ctx = contexto_de(&store, "111");
        // El ticket es del equipo (rol "developer") y no tiene responsable.
        let sin_asignar = Ticket {
            role: "developer".to_string(),
            project: "alpha".to_string(),
            ..ticket("DRAFT", "codigo", "bajo")
        };
        assert!(ctx.puede_ver(&sin_asignar));
        // Uno de otro rol, que no es del equipo, no se ve.
        let de_otro = Ticket {
            role: "qa".to_string(),
            project: "alpha".to_string(),
            ..ticket("DRAFT", "codigo", "bajo")
        };
        assert!(!ctx.puede_ver(&de_otro));
    }

    #[test]
    fn abrir_un_ticket_es_del_oas_o_del_rol_de_la_persona() {
        let store = base("abrir");
        roster(&store, "111", "developer", "alpha");
        let ctx = contexto_de(&store, "111");
        assert!(permiso_abrir(&ctx, "alpha", "developer").is_ok());
        let error = permiso_abrir(&ctx, "alpha", "diseñador").expect_err("otro rol");
        assert!(error.contains("tu rol"), "{error}");
        let error = permiso_abrir(&ctx, "beta", "developer").expect_err("otro proyecto");
        assert!(error.contains("no estás en el proyecto"), "{error}");
    }

    #[test]
    fn el_codigo_lo_aprueba_el_po_o_el_lider_del_grupo() {
        let store = base("aprobar");
        roster(&store, "111", "developer", "alpha");
        let ctx = contexto_de(&store, "111");
        let codigo = ticket("DRAFT", "codigo", "bajo");
        let error = permiso_transicion(&ctx, &codigo, "APPROVED").expect_err("no es PO");
        assert!(error.contains("PO"), "{error}");

        // Con el PO, sí.
        store
            .execute(
                "UPDATE entities SET feature_json = ? WHERE entity_id = 'project:alpha'",
                &[serde_json::Value::from(
                    serde_json::json!({"po": "111", "members": ["111"]}).to_string(),
                )],
            )
            .expect("proyecto");
        let ctx = contexto_de(&store, "111");
        assert!(permiso_transicion(&ctx, &codigo, "APPROVED").is_ok());
    }

    // -----------------------------------------------------------------------
    // La validación del contrato y la búsqueda del roster.
    // -----------------------------------------------------------------------

    /// Un contrato con todo lo que el estándar pide.
    fn contrato_completo() -> String {
        let mut texto = String::from("# Agregar el comando de tickets\n\n");
        texto.push_str("- Tipo: `codigo`\n- Ejecutor: `cag`\n- Riesgo: `bajo`\n\n");
        for seccion in SECCIONES_DEL_CONTRATO {
            texto.push_str(&format!("## {seccion}\n\n"));
            if *seccion == "Criterios de aceptación" {
                // El criterio va dentro de su sección: es lo que se verifica.
                texto.push_str("1. El comando existe.\n   - Comprobación: `cargo test`\n\n");
            } else {
                texto.push_str("Texto de la sección.\n\n");
            }
        }
        texto
    }

    #[test]
    fn un_contrato_completo_no_le_falta_nada() {
        let validacion = validar_contrato(&contrato_completo());
        assert!(validacion.ok, "{:?}", validacion.faltantes);
        assert!(validacion.faltantes.is_empty());
    }

    #[test]
    fn un_contrato_vacio_no_pasa() {
        let validacion = validar_contrato("   ");
        assert!(!validacion.ok);
        assert_eq!(validacion.faltantes.len(), 1);
        assert!(validacion.faltantes[0].contains("vacío"));
    }

    #[test]
    fn un_contrato_sin_criterios_no_pasa() {
        let validacion = validar_contrato("# Un título\n\n## Alcance\n\nTexto.\n");
        assert!(!validacion.ok);
        assert!(
            validacion
                .faltantes
                .iter()
                .any(|falta| falta.contains("Criterios de aceptación")),
            "{:?}",
            validacion.faltantes
        );
        assert!(
            !validacion
                .faltantes
                .iter()
                .any(|falta| falta.contains("«Alcance»")),
            "{:?}",
            validacion.faltantes
        );
    }

    #[test]
    fn la_busqueda_del_roster_encuentra_a_la_persona() {
        let store = base("roster-buscar");
        roster(&store, "111", "developer", "alpha");
        ticket_store::upsert_persona(&store, "222", "Beto", "diseñador", Some("core"))
            .expect("no se pudo escribir");

        let por_nombre = buscar_personas(&store, "beto").expect("busqueda");
        assert_eq!(por_nombre.len(), 1);
        assert_eq!(por_nombre[0].id, "222");
        assert_eq!(por_nombre[0].rol, "diseñador");

        // Por rol también: el rol es parte de lo que la gente dice.
        let por_rol = buscar_personas(&store, "developer").expect("busqueda");
        assert_eq!(por_rol.len(), 1);
        assert_eq!(por_rol[0].id, "111");

        // Y una persona que no está no aparece.
        let nadie = buscar_personas(&store, "zeta").expect("busqueda");
        assert!(nadie.is_empty());
    }
}
