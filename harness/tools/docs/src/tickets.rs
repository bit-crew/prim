//! Los tickets: el contrato entre el OAS que define y el CAG que ejecuta.
//!
//! Un ticket tiene estado, ejecutor y versión. El contrato —el texto— no se
//! toca mientras se ejecuta: cada versión tiene su hash, y el ejecutor lo
//! compara antes de empezar y antes de entregar.
//!
//! La máquina de estados vive en este archivo y en ningún otro: la skill
//! `ticket` la documenta, y un test falla si las dos se desincronizan.

use serde_json::Value;
use std::path::PathBuf;

use super::{dirs_home, hash, option, print_line, timestamp, Store};
use crate::ticket_store;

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
#[derive(Debug, Clone)]
pub struct Ticket {
    /// El identificador: `T-001`.
    pub id: String,
    /// Qué se hace, concreto.
    pub title: String,
    /// El tipo: código, infra, investigación, gestión o persona.
    pub kind: String,
    /// Quién hace el trabajo.
    pub executor: String,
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
        let Ok(valor) = serde_json::from_str::<Value>(&texto) else {
            return Self::por_defecto();
        };
        let auto = valor
            .get("auto_approve")
            .and_then(Value::as_array)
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
// La máquina de estados.
// ---------------------------------------------------------------------------

/// Dice si la transición se puede hacer.
///
/// `Ok(())` si se puede; `Err` con el motivo si no. El motivo dice quién
/// podía: el que lo lee sabe qué hacer.
pub fn transicion(ticket: &Ticket, a: &str, actor: &str, policy: &Policy) -> Result<(), String> {
    let de = ticket.state.as_str();
    if !ESTADOS.contains(&de) {
        return Err(format!("estado desconocido: {de}"));
    }
    if !ESTADOS.contains(&a) {
        return Err(format!("estado desconocido: {a}"));
    }
    if !ACTORES.contains(&actor) {
        return Err(format!("actor desconocido: {actor}"));
    }
    if de == a {
        return Err(format!("el ticket ya está en {a}"));
    }
    if de == "DONE" || de == "CANCELLED" {
        return Err(format!("el ticket está en {de} y no se mueve"));
    }

    // Cancelar: del OAS o de una persona, desde donde sea.
    if a == "CANCELLED" {
        return match actor {
            "oas" | "persona" => Ok(()),
            _ => Err("cancelar es del OAS o de una persona".to_string()),
        };
    }

    match (de, a) {
        ("DRAFT", "NEEDS_INFO") => solo(actor, "oas", "solicitar información es del OAS"),
        ("NEEDS_INFO", destino) => {
            if actor != "oas" {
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
        ("DRAFT", "APPROVED") => match actor {
            "persona" => Ok(()),
            "oas" if policy.puede_autoaprobar(&ticket.kind, &ticket.risk) => Ok(()),
            "oas" => Err(format!(
                "un ticket de tipo {} y riesgo {} lo aprueba una persona",
                ticket.kind, ticket.risk
            )),
            _ => Err("aprobar es de una persona".to_string()),
        },
        ("APPROVED", "READY") => {
            if actor != "oas" {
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
            if actor != ticket.executor {
                return Err(format!(
                    "tomar el ticket es de su ejecutor ({})",
                    ticket.executor
                ));
            }
            Ok(())
        }
        ("IN_PROGRESS", "BLOCKED") => {
            if actor != ticket.executor {
                return Err("bloquear es de su ejecutor".to_string());
            }
            Ok(())
        }
        ("BLOCKED", "IN_PROGRESS") => solo(actor, "oas", "desbloquear es del OAS"),
        ("IN_PROGRESS", "IN_REVIEW") => {
            if actor != ticket.executor {
                return Err("entregar es de su ejecutor".to_string());
            }
            Ok(())
        }
        ("IN_REVIEW", "IN_PROGRESS") => match actor {
            "oas" | "persona" => Ok(()),
            _ => Err("pedir cambios es del OAS o de una persona".to_string()),
        },
        ("IN_REVIEW", "DONE") => match actor {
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
// Los comandos.
// ---------------------------------------------------------------------------

/// `docs ticket`: crea, muestra y mueve un ticket.
pub fn command_ticket(args: &[String]) -> u8 {
    if args.first().map(String::as_str) == Some("create") {
        return command_ticket_create(&args[1..]);
    }
    let Some(id) = args.first().cloned() else {
        eprintln!("error: falta el id del ticket");
        return 2;
    };
    let store = match super::open() {
        Ok(store) => store,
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

    let acciones = [
        args.iter().any(|a| a == "--transition"),
        args.iter().any(|a| a == "--version"),
        args.iter().any(|a| a == "--comment"),
        args.iter().any(|a| a == "--block"),
        args.iter().any(|a| a == "--resolve-block"),
        args.iter().any(|a| a == "--verify"),
    ];
    if acciones.iter().filter(|on| **on).count() > 1 {
        eprintln!(
            "error: solo una acción por ticket (--transition, --version, --comment, --block, --resolve-block o --verify)"
        );
        return 2;
    }

    if args.iter().any(|a| a == "--transition") {
        return transicionar(&store, &ticket, args);
    }
    if args.iter().any(|a| a == "--version") {
        return versionar(&store, &ticket, args);
    }
    if args.iter().any(|a| a == "--comment") {
        return comentar(&store, &ticket, args);
    }
    if args.iter().any(|a| a == "--block") {
        return bloquear(&store, &ticket, args);
    }
    if args.iter().any(|a| a == "--resolve-block") {
        return resolver_bloqueo(&store, &ticket, args);
    }
    if args.iter().any(|a| a == "--verify") {
        return verificar(&store, &ticket, args);
    }

    mostrar(&store, &ticket, args)
}

/// `docs tickets`: la lista, con filtro por estado y por ejecutor.
pub fn command_tickets(args: &[String]) -> u8 {
    let store = match super::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    let limit = option(args, "--limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20);
    let estado = option(args, "--state");
    let ejecutor = option(args, "--executor");
    match ticket_store::list(&store, estado.as_deref(), ejecutor.as_deref(), limit) {
        Ok(tickets) => {
            for ticket in tickets {
                print_line(&format!(
                    "{}\t{}\t{}\t{}\tv{}\t{}",
                    ticket.id,
                    ticket.state,
                    ticket.kind,
                    ticket.executor,
                    ticket.version,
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
    let risk = option(args, "--risk").unwrap_or_else(|| "bajo".to_string());
    let origin = option(args, "--origin").unwrap_or_default();
    let reversible = option(args, "--reversible").unwrap_or_default();
    let actor = option(args, "--actor").unwrap_or_else(|| "oas".to_string());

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
    if actor != "oas" && actor != "persona" {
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

    let store = match super::open() {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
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
        state: "DRAFT".to_string(),
        state_before: String::new(),
        version: 1,
        contract_hash: hash(&contract),
        risk,
        reversible,
        origin,
        created_at: ahora.clone(),
        updated_at: ahora,
    };
    if let Err(message) = ticket_store::crear(&store, &ticket, &contract, &actor) {
        eprintln!("error: {message}");
        return 1;
    }
    print_line(&format!("{id}: DRAFT v1 {}", ticket.contract_hash));
    0
}

/// Mueve el ticket a otro estado.
fn transicionar(store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(destino) = option(args, "--transition") else {
        eprintln!("error: falta --transition (el estado destino)");
        return 2;
    };
    let Some(actor) = option(args, "--actor") else {
        eprintln!("error: falta --actor (quién hace la transición)");
        return 2;
    };
    let policy = Policy::cargar();
    if let Err(motivo) = transicion(ticket, &destino, &actor, &policy) {
        eprintln!("error: {motivo}");
        return 1;
    }
    let note = option(args, "--note").unwrap_or_default();
    match ticket_store::mover(store, ticket, &destino, &actor, &note) {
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
fn versionar(store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(actor) = option(args, "--actor") else {
        eprintln!("error: falta --actor (quién versiona)");
        return 2;
    };
    if actor != "oas" {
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
    match ticket_store::nueva_version(store, ticket, &contract, &note) {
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
fn comentar(store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(actor) = option(args, "--actor") else {
        eprintln!("error: falta --actor (quién comenta)");
        return 2;
    };
    let Some(note) = option(args, "--note") else {
        eprintln!("error: falta --note (el comentario)");
        return 2;
    };
    match ticket_store::comentario(store, &ticket.id, &actor, &note) {
        Ok(()) => {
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
fn bloquear(store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(actor) = option(args, "--actor") else {
        eprintln!("error: falta --actor (quién bloquea)");
        return 2;
    };
    let Some(note) = option(args, "--note") else {
        eprintln!("error: falta --note (qué falta, qué intentó y quién puede decidir)");
        return 2;
    };
    let total = args.iter().any(|a| a == "--total");
    if ticket.executor != actor {
        eprintln!("error: bloquear es de su ejecutor ({})", ticket.executor);
        return 1;
    }
    if total && ticket.state != "IN_PROGRESS" {
        eprintln!(
            "error: un bloqueo total sale de IN_PROGRESS (está {})",
            ticket.state
        );
        return 1;
    }
    let numero = match ticket_store::bloquear(store, &ticket.id, &actor, &note) {
        Ok(numero) => numero,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    if total {
        let policy = Policy::cargar();
        if let Err(motivo) = transicion(ticket, "BLOCKED", &actor, &policy) {
            eprintln!("error: {motivo}");
            return 1;
        }
        if let Err(message) = ticket_store::mover(store, ticket, "BLOCKED", &actor, &note) {
            eprintln!("error: {message}");
            return 1;
        }
        print_line(&format!("{}: bloqueo total {numero}", ticket.id));
        return 0;
    }
    print_line(&format!("{}: bloqueo {numero}", ticket.id));
    0
}

/// El bloqueo queda resuelto.
fn resolver_bloqueo(store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
    let Some(actor) = option(args, "--actor") else {
        eprintln!("error: falta --actor (quién resuelve)");
        return 2;
    };
    let Some(numero) = option(args, "--resolve-block").and_then(|v| v.parse::<i64>().ok()) else {
        eprintln!("error: falta --resolve-block <n> (el número del bloqueo)");
        return 2;
    };
    if actor != "oas" && actor != ticket.executor {
        eprintln!("error: resolver un bloqueo es del OAS o del ejecutor");
        return 1;
    }
    match ticket_store::resolver_bloqueo(store, &ticket.id, numero, &actor) {
        Ok(()) => {
            print_line(&format!("{}: bloqueo {numero} resuelto", ticket.id));
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El hash de la versión vigente: el ejecutor lo compara antes de empezar.
fn verificar(_store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
    let esperado = option(args, "--hash");
    match esperado {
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
fn mostrar(store: &Store, ticket: &Ticket, args: &[String]) -> u8 {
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
            "version" => {
                print_line(&ticket.version.to_string());
                0
            }
            "contract" => match ticket_store::version(store, &ticket.id, ticket.version) {
                Ok(Some((contract, _))) => {
                    print_line(&contract);
                    0
                }
                Ok(None) => {
                    eprintln!(
                        "error: el ticket {} no tiene versión {}",
                        ticket.id, ticket.version
                    );
                    1
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    1
                }
            },
            "blockers" => match ticket_store::bloqueos(store, &ticket.id) {
                Ok(bloqueos) => {
                    for bloqueo in bloqueos {
                        print_line(&format!(
                            "{}\t{}\t{}\t{}",
                            bloqueo.id, bloqueo.actor, bloqueo.at, bloqueo.note
                        ));
                    }
                    0
                }
                Err(message) => {
                    eprintln!("error: {message}");
                    1
                }
            },
            "events" => match ticket_store::eventos(store, &ticket.id) {
                Ok(eventos) => {
                    for evento in eventos {
                        print_line(&format!(
                            "{}\t{}\t{}\t{}\t{} → {}\t{}",
                            evento.id,
                            evento.at,
                            evento.actor,
                            evento.kind,
                            evento.from_state,
                            evento.to_state,
                            evento.note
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
                eprintln!("error: campo desconocido: {otro} (contract, state, hash, version, blockers, events)");
                2
            }
        };
    }

    print_line(&format!("id: {}", ticket.id));
    print_line(&format!("titulo: {}", ticket.title));
    print_line(&format!("tipo: {}", ticket.kind));
    print_line(&format!("ejecutor: {}", ticket.executor));
    print_line(&format!("estado: {}", ticket.state));
    print_line(&format!("version: {}", ticket.version));
    print_line(&format!("hash: {}", ticket.contract_hash));
    print_line(&format!("riesgo: {}", ticket.risk));
    if !ticket.reversible.is_empty() {
        print_line(&format!("reversible: {}", ticket.reversible));
    }
    if !ticket.origin.is_empty() {
        print_line(&format!("origen: {}", ticket.origin));
    }
    print_line(&format!("creado: {}", ticket.created_at));
    print_line(&format!("actualizado: {}", ticket.updated_at));

    match ticket_store::bloqueos(store, &ticket.id) {
        Ok(bloqueos) => {
            let abiertos: Vec<_> = bloqueos.iter().filter(|b| !b.resolved).collect();
            if !abiertos.is_empty() {
                print_line("bloqueos activos:");
                for bloqueo in abiertos {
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

    if let Ok(Some((contract, _))) = ticket_store::version(store, &ticket.id, ticket.version) {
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

    /// Un ticket de prueba.
    fn ticket(estado: &str, kind: &str, risk: &str) -> Ticket {
        Ticket {
            id: "T-001".to_string(),
            title: "algo".to_string(),
            kind: kind.to_string(),
            executor: "cag".to_string(),
            state: estado.to_string(),
            state_before: String::new(),
            version: 1,
            contract_hash: "abc".to_string(),
            risk: risk.to_string(),
            reversible: String::new(),
            origin: String::new(),
            created_at: "2026-12-17T00:00:00.000Z".to_string(),
            updated_at: "2026-12-17T00:00:00.000Z".to_string(),
        }
    }

    #[test]
    fn la_escalera_de_un_ticket_de_codigo() {
        let policy = Policy::por_defecto();
        let draft = ticket("DRAFT", "codigo", "bajo");
        // El OAS no aprueba código: lo aprueba una persona.
        assert!(transicion(&draft, "APPROVED", "oas", &policy).is_err());
        assert!(transicion(&draft, "APPROVED", "persona", &policy).is_ok());
        assert!(transicion(&draft, "NEEDS_INFO", "oas", &policy).is_ok());
    }

    #[test]
    fn la_gestion_de_bajo_riesgo_se_aprueba_sola() {
        let policy = Policy::por_defecto();
        let gestion = ticket("DRAFT", "gestion", "bajo");
        assert!(transicion(&gestion, "APPROVED", "oas", &policy).is_ok());
        let media = ticket("DRAFT", "gestion", "medio");
        assert!(transicion(&media, "APPROVED", "oas", &policy).is_err());
    }

    #[test]
    fn el_codigo_no_se_aprueba_solo_aunque_la_politica_lo_diga() {
        let policy = Policy {
            auto: vec![("codigo".to_string(), "bajo".to_string())],
        };
        let codigo = ticket("DRAFT", "codigo", "bajo");
        assert!(transicion(&codigo, "APPROVED", "oas", &policy).is_err());
    }

    #[test]
    fn solo_el_ejecutor_toma_el_ticket() {
        let policy = Policy::por_defecto();
        let ready = ticket("READY", "codigo", "bajo");
        assert!(transicion(&ready, "IN_PROGRESS", "cag", &policy).is_ok());
        assert!(transicion(&ready, "IN_PROGRESS", "oas", &policy).is_err());
        assert!(transicion(&ready, "IN_PROGRESS", "persona", &policy).is_err());
    }

    #[test]
    fn el_oas_desbloquea_y_el_revisor_pide_cambios() {
        let policy = Policy::por_defecto();
        let bloqueado = ticket("BLOCKED", "codigo", "bajo");
        assert!(transicion(&bloqueado, "IN_PROGRESS", "oas", &policy).is_ok());
        assert!(transicion(&bloqueado, "IN_PROGRESS", "cag", &policy).is_err());
        let revision = ticket("IN_REVIEW", "codigo", "bajo");
        assert!(transicion(&revision, "IN_PROGRESS", "persona", &policy).is_ok());
        assert!(transicion(&revision, "DONE", "auto", &policy).is_ok());
    }

    #[test]
    fn needs_info_vuelve_al_estado_del_que_venia() {
        let policy = Policy::por_defecto();
        let mut info = ticket("NEEDS_INFO", "codigo", "bajo");
        info.state_before = "DRAFT".to_string();
        assert!(transicion(&info, "DRAFT", "oas", &policy).is_ok());
        assert!(transicion(&info, "READY", "oas", &policy).is_err());
    }

    #[test]
    fn un_ticket_cerrado_no_se_mueve() {
        let policy = Policy::por_defecto();
        let done = ticket("DONE", "codigo", "bajo");
        assert!(transicion(&done, "IN_PROGRESS", "oas", &policy).is_err());
        let cancelado = ticket("CANCELLED", "codigo", "bajo");
        assert!(transicion(&cancelado, "IN_PROGRESS", "oas", &policy).is_err());
    }

    #[test]
    fn cancelar_es_del_oas_o_de_una_persona() {
        let policy = Policy::por_defecto();
        let draft = ticket("DRAFT", "codigo", "bajo");
        assert!(transicion(&draft, "CANCELLED", "persona", &policy).is_ok());
        assert!(transicion(&draft, "CANCELLED", "oas", &policy).is_ok());
        assert!(transicion(&draft, "CANCELLED", "cag", &policy).is_err());
    }

    #[test]
    fn cada_transicion_de_la_tabla_existe_en_el_codigo() {
        let policy = Policy::por_defecto();
        for (de, a, actor) in TRANSICIONES {
            let mut ticket = ticket(if *de == "*" { "DRAFT" } else { de }, "codigo", "bajo");
            ticket.state_before = "DRAFT".to_string();
            assert!(
                transicion(&ticket, a, actor, &policy).is_ok(),
                "el código no permite {de} → {a} por {actor}"
            );
        }
    }

    #[test]
    fn la_skill_documenta_los_mismos_estados() {
        let skill = include_str!("../../../skills/ticket/SKILL.md");
        for estado in ESTADOS {
            assert!(
                skill.contains(estado),
                "la skill no menciona el estado {estado}"
            );
        }
        for (de, a, _) in TRANSICIONES {
            let fila = skill.lines().find(|line| {
                let de_ok = *de == "*" || line.contains(&format!("`{de}`"));
                de_ok && line.contains(&format!("`{a}`"))
            });
            assert!(
                fila.is_some(),
                "la skill no documenta la transición {de} → {a}"
            );
        }
    }
}
