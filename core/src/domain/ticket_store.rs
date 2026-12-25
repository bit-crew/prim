//! La base de los tickets: el modelo del core, no tablas propias.
//!
//! El ticket es una dimensión del core (`entities`, kind `ticket`) más una
//! cadena de hechos (`events`). El estado no está en ninguna columna: se
//! pliega del log, y es el atributo `state` del último evento de la cadena.
//!
//! El contrato es un documento versionado de `documents`: cada versión tiene
//! su `content_hash`, y cada evento apunta a la versión que estaba en vigor
//! (`ref_doc`). La huella del contrato es el hash del documento vigente.

use serde_json::{json, Value};

use super::store::Store;
use super::tickets::{Actor, Ticket};

/// Los códigos del catálogo del ciclo de vida del ticket.
///
/// Los trece que nombra el modelo del core (`core/docs/TICKETS.md`), más los
/// tres que la máquina de estados necesitaba y que el catálogo no tenía:
/// pedir información, entrar en revisión y cancelar. Y dos más, que son las
/// operaciones del veredicto y del vínculo entre tickets de la misma tabla
/// del modelo: `ticket.verdict` y `ticket.link`.
///
/// Todos son `productivity` y ninguno es financiero.
pub const CATALOGO: &[(&str, &str)] = &[
    ("ticket_opened", "El ticket se abrió"),
    (
        "ticket_defined",
        "El contrato cambió: versión nueva con su huella",
    ),
    ("ticket_approved", "La aprobación, y quién la dio"),
    ("ticket_ready", "El ticket entró al backlog del proyecto"),
    ("ticket_taken", "Alguien lo tomó: el asignado y el momento"),
    (
        "ticket_blocked",
        "Un bloqueo: qué se intentó, qué falta, quién puede decidir",
    ),
    (
        "ticket_unblocked",
        "El bloqueo se levantó y el ticket sigue",
    ),
    ("ticket_merged", "El ticket se unificó en otro"),
    ("ticket_commented", "Un comentario: no toca el contrato"),
    ("ticket_closed", "El ticket llegó a DONE"),
    ("ticket_needs_info", "El OAS pidió información"),
    ("ticket_in_review", "El trabajo entró en revisión"),
    ("ticket_cancelled", "El ticket se canceló"),
    (
        "ticket_verdict",
        "El veredicto de calidad de la entrega: los cinco criterios",
    ),
    (
        "ticket_linked",
        "La relación de bloqueo: qué tickets bloquea este, y cuáles dejó de bloquear",
    ),
];

/// Las tablas del store anterior.
///
/// Si la base las tiene, no se usan: el ticket vive en el modelo de eventos.
/// No se borran: la base vieja se migra sin romper.
pub const TABLAS_VIEJAS: &[&str] = &[
    "tickets",
    "ticket_versions",
    "ticket_events",
    "ticket_blockers",
];

// ---------------------------------------------------------------------------
// La migración.
// ---------------------------------------------------------------------------

/// Prepara el modelo del core: siembra el catálogo y avisa de las tablas viejas.
///
/// El catálogo se siembra con `INSERT OR IGNORE`: es idempotente, y las
/// bases que ya tienen los códigos no cambian.
pub async fn migrar(store: &Store) -> Result<Vec<String>, String> {
    // El catálogo se siembra una sola vez: si ya están los códigos, no se
    // escribe nada. La siembra es idempotente (`INSERT OR IGNORE`).
    let codigos = CATALOGO
        .iter()
        .map(|(code, _)| format!("'{code}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let rows = store
        .query(
            &format!("SELECT COUNT(*) FROM catalog WHERE code IN ({codigos})"),
            &[],
        )
        .await?;
    let sembrados = rows.first().and_then(|row| row[0].as_i64()).unwrap_or(0);
    if sembrados < CATALOGO.len() as i64 {
        for (code, label) in CATALOGO {
            store.execute(
                "INSERT OR IGNORE INTO catalog (code, class, is_financial, label) VALUES (?, 'productivity', 0, ?)",
                &[Value::from(*code), Value::from(*label)],
            ).await?;
        }
    }
    let viejas = tablas_viejas(store).await;
    if viejas.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![format!(
        "la base tiene las tablas viejas de tickets ({}): no se usan; el ticket vive en el modelo de eventos",
        viejas.join(", ")
    )])
}

/// Las tablas viejas que encuentra en la base, si encuentra alguna.
async fn tablas_viejas(store: &Store) -> Vec<String> {
    let sql = format!(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ({})",
        TABLAS_VIEJAS
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // Si el motor no expone el catálogo de tablas, no hay aviso: no es un error.
    let Ok(rows) = store.query(&sql, &[]).await else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| row[0].as_str().map(str::to_string))
        .collect()
}

// ---------------------------------------------------------------------------
// Las dimensiones y el roster.
// ---------------------------------------------------------------------------

/// Una dimensión del core: un ticket, una persona, un proyecto o un equipo.
#[derive(Debug, Clone)]
pub struct Entidad {
    /// El id estable: `ticket:T-001`, `project:alpha`.
    pub id: String,
    /// El tipo: `ticket`, `worker`, `project`, `team`.
    pub kind: String,
    /// El nombre.
    pub name: String,
    /// Los atributos: el JSON de `feature_json`.
    pub features: Value,
    /// Cuándo se creó.
    pub created_ts: String,
}

/// La persona que llama: su identidad, su rol de trabajo y su equipo.
#[derive(Debug, Clone)]
pub struct Persona {
    /// El id de Discord: la identidad estable.
    pub id: String,
    /// El rol de trabajo: el que decide qué tickets puede tomar.
    pub rol: String,
    /// El equipo.
    pub equipo: String,
}

/// Un proyecto: su PO y sus miembros.
#[derive(Debug, Clone)]
pub struct Proyecto {
    /// El id estable del proyecto: el de `--id`.
    pub id: String,
    /// El id de la entidad: `project:alpha`.
    pub entity_id: String,
    /// El nombre visible: el de `--name`.
    pub nombre: String,
    /// El PO: el id de Discord.
    pub po: String,
    /// Los miembros: los ids de Discord.
    pub miembros: Vec<String>,
}

impl Proyecto {
    /// Si este proyecto es el del nombre dado.
    pub fn es(&self, nombre: &str) -> bool {
        self.id == nombre || self.entity_id == nombre || self.nombre == nombre
    }
}

/// Un equipo: su líder y sus miembros.
#[derive(Debug, Clone)]
pub struct Grupo {
    /// El id estable del equipo: el de `--id`.
    pub id: String,
    /// El id de la entidad: `team:core`.
    pub entity_id: String,
    /// El nombre visible: el de `--name`.
    pub nombre: String,
    /// El líder: el id de Discord.
    pub lead: String,
    /// Los miembros: los ids de Discord.
    pub miembros: Vec<String>,
    /// Los roles de los miembros: el rol implica el equipo.
    ///
    /// Con esto se sabe de quién es un ticket que todavía no tiene
    /// responsable: es del equipo del rol, y su líder tiene que verlo para
    /// poder repartirlo.
    pub roles: Vec<String>,
}

/// Una dimensión por su id.
pub async fn entidad(store: &Store, entity_id: &str) -> Result<Option<Entidad>, String> {
    let rows = store.query(
        "SELECT entity_id, kind, name, feature_json, created_ts FROM entities WHERE entity_id = ?",
        &[Value::from(entity_id)],
    ).await?;
    Ok(rows.first().map(|row| Entidad {
        id: row[0].as_str().unwrap_or_default().to_string(),
        kind: row[1].as_str().unwrap_or_default().to_string(),
        name: row[2].as_str().unwrap_or_default().to_string(),
        features: json_de(&row[3]),
        created_ts: row[4].as_str().unwrap_or_default().to_string(),
    }))
}

/// La persona de un id de Discord, si está en el roster.
///
/// La identidad estable es el id de Discord: el nombre de usuario cambia,
/// el id no. Se busca por `feature_json.discord_id` y, si no está, por el
/// id de la entidad.
pub async fn persona_por_discord(
    store: &Store,
    discord_id: &str,
) -> Result<Option<Persona>, String> {
    let rows = store
        .query(
            "SELECT entity_id, feature_json FROM entities WHERE kind IN ('worker', 'person')",
            &[],
        )
        .await?;
    for row in &rows {
        let entity_id = row[0].as_str().unwrap_or_default();
        let features = json_de(&row[1]);
        let del_json = texto_de(&features, "discord_id");
        let por_id = entity_id == format!("worker:{discord_id}")
            || entity_id == format!("person:{discord_id}");
        if del_json == discord_id || (del_json.is_empty() && por_id) {
            return Ok(Some(Persona {
                id: discord_id.to_string(),
                rol: texto_de(&features, "role"),
                equipo: texto_de(&features, "team"),
            }));
        }
    }
    Ok(None)
}

/// Los proyectos del roster: su PO y sus miembros.
pub async fn proyectos(store: &Store) -> Result<Vec<Proyecto>, String> {
    let rows = store
        .query(
            "SELECT entity_id, name, feature_json FROM entities WHERE kind = 'project'",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|row| {
            let entity_id = row[0].as_str().unwrap_or_default();
            let name = row[1].as_str().unwrap_or_default();
            let features = json_de(&row[2]);
            Proyecto {
                id: nombre_de_proyecto(entity_id, name),
                entity_id: entity_id.to_string(),
                nombre: visible_de(entity_id, name, "project:"),
                po: texto_de(&features, "po"),
                miembros: lista_de(&features, "members"),
            }
        })
        .collect())
}

/// Los equipos del roster: su líder y sus miembros.
///
/// De cada miembro se lee su rol: el equipo es el del rol, y con los roles
/// del equipo se sabe de quién es un ticket sin responsable.
pub async fn grupos(store: &Store) -> Result<Vec<Grupo>, String> {
    let rows = store
        .query(
            "SELECT entity_id, name, feature_json FROM entities WHERE kind = 'team'",
            &[],
        )
        .await?;
    let mut equipos = Vec::new();
    for row in &rows {
        let entity_id = row[0].as_str().unwrap_or_default();
        let name = row[1].as_str().unwrap_or_default();
        let features = json_de(&row[2]);
        let lead = texto_de(&features, "lead");
        let miembros = lista_de(&features, "members");
        let mut roles = Vec::new();
        // El equipo es el del rol: se lee el de cada miembro y el del líder.
        for id in std::iter::once(&lead).chain(miembros.iter()) {
            if id.is_empty() {
                continue;
            }
            let Some(persona) = persona_por_discord(store, id).await? else {
                continue;
            };
            if !persona.rol.is_empty() && !roles.contains(&persona.rol) {
                roles.push(persona.rol);
            }
        }
        equipos.push(Grupo {
            id: nombre_de_equipo(entity_id, name),
            entity_id: entity_id.to_string(),
            nombre: visible_de(entity_id, name, "team:"),
            lead,
            miembros,
            roles,
        });
    }
    Ok(equipos)
}

/// El id estable de un proyecto: el que está tras el prefijo.
///
/// El id es el que escriben los tickets y el que usa la gente; el nombre
/// visible es lo que se muestra. Si la entidad no tiene prefijo, el id es
/// su nombre.
fn nombre_de_proyecto(entity_id: &str, name: &str) -> String {
    match entity_id.strip_prefix("project:") {
        Some(rest) => rest.to_string(),
        None if !name.is_empty() => name.to_string(),
        None => entity_id.to_string(),
    }
}

/// El id estable de un equipo: el que está tras el prefijo.
fn nombre_de_equipo(entity_id: &str, name: &str) -> String {
    match entity_id.strip_prefix("team:") {
        Some(rest) => rest.to_string(),
        None if !name.is_empty() => name.to_string(),
        None => entity_id.to_string(),
    }
}

/// El nombre visible de una dimensión: el de la entidad, o el del id.
fn visible_de(entity_id: &str, name: &str, prefijo: &str) -> String {
    if !name.is_empty() {
        return name.to_string();
    }
    entity_id
        .strip_prefix(prefijo)
        .unwrap_or(entity_id)
        .to_string()
}

// ---------------------------------------------------------------------------
// El roster: las escrituras.
// ---------------------------------------------------------------------------

/// Escribe una dimensión del roster.
///
/// Si la entidad ya existe, se reescribe entera: el `feature_json` es un
/// JSON, no un parche. Si no existe, se crea.
async fn escribir_dimension(
    store: &Store,
    entity_id: &str,
    kind: &str,
    name: &str,
    features: &Value,
) -> Result<(), String> {
    let texto = features.to_string();
    if entidad(store, entity_id).await?.is_some() {
        store
            .execute(
                "UPDATE entities SET kind = ?, name = ?, feature_json = ? WHERE entity_id = ?",
                &[
                    Value::from(kind),
                    Value::from(name),
                    Value::from(texto),
                    Value::from(entity_id),
                ],
            )
            .await?;
        return Ok(());
    }
    store.execute(
        "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?, ?, ?, ?, ?)",
        &[
            Value::from(entity_id),
            Value::from(kind),
            Value::from(name),
            Value::from(texto),
            Value::from(super::store::timestamp()),
        ],
    ).await?;
    Ok(())
}

/// Escribe una lista de una dimensión: el `feature_json` entero, reescrito.
async fn escribir_lista(
    store: &Store,
    entity_id: &str,
    features: &Value,
    key: &str,
    valores: Vec<String>,
) -> Result<(), String> {
    let mut nuevo = features.clone();
    if !nuevo.is_object() {
        nuevo = json!({});
    }
    if let Some(atributos) = nuevo.as_object_mut() {
        atributos.insert(key.to_string(), json!(valores));
    }
    store
        .execute(
            "UPDATE entities SET feature_json = ? WHERE entity_id = ?",
            &[Value::from(nuevo.to_string()), Value::from(entity_id)],
        )
        .await?;
    Ok(())
}

/// La dimensión del roster que el nombre busca: la entidad y sus atributos.
///
/// El nombre puede ser el id estable (`alpha`), la entidad completa
/// (`project:alpha`) o el nombre visible.
async fn dimension_del_roster(
    store: &Store,
    kind: &str,
    prefijo: &str,
    nombre: &str,
) -> Result<Option<(String, Value)>, String> {
    let rows = store
        .query(
            "SELECT entity_id, name, feature_json FROM entities WHERE kind = ?",
            &[Value::from(kind)],
        )
        .await?;
    Ok(rows.iter().find_map(|row| {
        let entity_id = row[0].as_str().unwrap_or_default();
        let name = row[1].as_str().unwrap_or_default();
        let estable = entity_id.strip_prefix(prefijo).unwrap_or(entity_id);
        let visible = visible_de(entity_id, name, prefijo);
        if entity_id == nombre || estable == nombre || visible == nombre {
            Some((entity_id.to_string(), json_de(&row[2])))
        } else {
            None
        }
    }))
}

/// Registra a una persona: su id de Discord, su rol y su equipo.
///
/// La identidad es el id de Discord: el nombre de usuario cambia, el id no.
/// Si la persona ya está, se actualiza; lo que no se pasa, se conserva.
pub async fn upsert_persona(
    store: &Store,
    id: &str,
    nombre: &str,
    rol: &str,
    equipo: Option<&str>,
) -> Result<(), String> {
    let entity_id = format!("worker:{id}");
    let anterior = entidad(store, &entity_id).await?;
    let equipo = match equipo {
        Some(equipo) => equipo.to_string(),
        None => anterior
            .as_ref()
            .map(|entidad| texto_de(&entidad.features, "team"))
            .unwrap_or_default(),
    };
    let features = json!({"discord_id": id, "role": rol, "team": equipo});
    escribir_dimension(store, &entity_id, "worker", nombre, &features).await
}

/// Registra un proyecto: su espacio, su PO y sus miembros.
///
/// Los miembros no se pisan: los mantiene `miembro_de_proyecto`.
pub async fn upsert_proyecto(
    store: &Store,
    id: &str,
    nombre: &str,
    po: Option<&str>,
    canal: Option<&str>,
) -> Result<(), String> {
    let entity_id = format!("project:{id}");
    let anterior = entidad(store, &entity_id).await?;
    let po = match po {
        Some(po) => po.to_string(),
        None => anterior
            .as_ref()
            .map(|entidad| texto_de(&entidad.features, "po"))
            .unwrap_or_default(),
    };
    let canal = match canal {
        Some(canal) => canal.to_string(),
        None => anterior
            .as_ref()
            .map(|entidad| texto_de(&entidad.features, "discord_channel_id"))
            .unwrap_or_default(),
    };
    let miembros = anterior
        .as_ref()
        .map(|entidad| lista_de(&entidad.features, "members"))
        .unwrap_or_default();
    let features = json!({"discord_channel_id": canal, "po": po, "members": miembros});
    escribir_dimension(store, &entity_id, "project", nombre, &features).await
}

/// Registra un equipo: sus miembros y su líder.
///
/// Los miembros no se pisan: los mantiene `miembro_de_equipo`.
pub async fn upsert_equipo(
    store: &Store,
    id: &str,
    nombre: &str,
    lead: Option<&str>,
) -> Result<(), String> {
    let entity_id = format!("team:{id}");
    let anterior = entidad(store, &entity_id).await?;
    let lead = match lead {
        Some(lead) => lead.to_string(),
        None => anterior
            .as_ref()
            .map(|entidad| texto_de(&entidad.features, "lead"))
            .unwrap_or_default(),
    };
    let miembros = anterior
        .as_ref()
        .map(|entidad| lista_de(&entidad.features, "members"))
        .unwrap_or_default();
    let features = json!({"lead": lead, "members": miembros});
    escribir_dimension(store, &entity_id, "team", nombre, &features).await
}

/// Agrega o saca a una persona de un proyecto.
///
/// La fila se reescribe completa: el `feature_json` es un JSON, no un parche.
pub async fn miembro_de_proyecto(
    store: &Store,
    proyecto: &str,
    persona: &str,
    quitar: bool,
) -> Result<(), String> {
    let (entity_id, features) = dimension_del_roster(store, "project", "project:", proyecto)
        .await?
        .ok_or_else(|| format!("no está el proyecto {proyecto}"))?;
    let mut miembros = lista_de(&features, "members");
    if quitar {
        miembros.retain(|miembro| miembro != persona);
    } else if !miembros.iter().any(|miembro| miembro == persona) {
        miembros.push(persona.to_string());
    }
    escribir_lista(store, &entity_id, &features, "members", miembros).await
}

/// Agrega o saca a una persona de un equipo.
///
/// La fila se reescribe completa: el `feature_json` es un JSON, no un parche.
pub async fn miembro_de_equipo(
    store: &Store,
    equipo: &str,
    persona: &str,
    quitar: bool,
) -> Result<(), String> {
    let (entity_id, features) = dimension_del_roster(store, "team", "team:", equipo)
        .await?
        .ok_or_else(|| format!("no está el equipo {equipo}"))?;
    let mut miembros = lista_de(&features, "members");
    if quitar {
        miembros.retain(|miembro| miembro != persona);
    } else if !miembros.iter().any(|miembro| miembro == persona) {
        miembros.push(persona.to_string());
    }
    escribir_lista(store, &entity_id, &features, "members", miembros).await
}

// ---------------------------------------------------------------------------
// Los eventos.
// ---------------------------------------------------------------------------

/// Un evento de la cadena del ticket.
#[derive(Debug, Clone)]
pub struct Evento {
    /// El id del evento: el identificador del bloqueo cuando es un bloqueo.
    pub id: String,
    /// Cuándo pasó.
    pub ts: String,
    /// Qué pasó: el código del catálogo.
    pub kind: String,
    /// El rol del actor: `oas`, `cag` o `persona`.
    pub actor: String,
    /// La identidad del actor: el id de Discord o el nombre del agente.
    pub actor_id: String,
    /// El estado resultante.
    pub state: String,
    /// La nota: el motivo, el resumen o el comentario.
    pub note: String,
    /// El documento del contrato que estaba en vigor.
    pub ref_doc: String,
    /// Los atributos: el JSON de `feature_json`.
    pub features: Value,
}

/// El estado plegado del log.
#[derive(Debug, Clone, Default)]
pub struct Plegado {
    /// El estado actual: el del último evento.
    pub state: String,
    /// El estado del que venía: de ahí se vuelve desde `NEEDS_INFO`.
    pub state_before: String,
    /// Quién lo tomó.
    pub assignee: String,
    /// El veredicto de la entrega.
    pub verdict: String,
    /// Cuándo pasó el último evento.
    pub updated_at: String,
}

/// Pliega el log de un ticket.
///
/// El estado es el del último evento. El estado del que venía se guarda
/// cuando el ticket pasa a `NEEDS_INFO`: de ahí vuelve, y a ningún otro.
/// Los comentarios y los bloqueos parciales llevan el estado sin cambiar, así
/// que no lo mueven.
pub fn plegar(eventos: &[Evento]) -> Plegado {
    let mut plegado = Plegado::default();
    for evento in eventos {
        let nuevo = evento.state.clone();
        if !nuevo.is_empty() && nuevo != plegado.state {
            plegado.state_before = if nuevo == "NEEDS_INFO" {
                plegado.state.clone()
            } else {
                String::new()
            };
        }
        if !nuevo.is_empty() {
            plegado.state = nuevo;
        }
        let asignado = texto_de(&evento.features, "assignee");
        if !asignado.is_empty() {
            plegado.assignee = asignado;
        }
        let veredicto = texto_de(&evento.features, "verdict");
        if !veredicto.is_empty() {
            plegado.verdict = veredicto;
        }
        plegado.updated_at = evento.ts.clone();
    }
    plegado
}

/// La cadena de eventos de un ticket, del más viejo al más nuevo.
pub async fn eventos_de(store: &Store, entity_id: &str) -> Result<Vec<Evento>, String> {
    let rows = store.query(
        "SELECT event_id, ts, kind, feature_json, ref_doc FROM events WHERE entity = ? ORDER BY ts ASC, event_id ASC",
        &[Value::from(entity_id)],
    ).await?;
    Ok(rows.iter().map(|row| evento_de_row(row)).collect())
}

/// Un evento desde una fila.
fn evento_de_row(row: &[Value]) -> Evento {
    let features = json_de(&row[3]);
    Evento {
        id: row[0].as_str().unwrap_or_default().to_string(),
        ts: row[1].as_str().unwrap_or_default().to_string(),
        kind: row[2].as_str().unwrap_or_default().to_string(),
        actor: texto_de(&features, "actor_role"),
        actor_id: texto_de(&features, "actor_id"),
        state: texto_de(&features, "state"),
        note: texto_de(&features, "note"),
        ref_doc: row[4].as_str().unwrap_or_default().to_string(),
        features,
    }
}

/// Escribe un evento del ticket y devuelve su id.
///
/// El estado resultante va en `feature_json.state`: el estado del ticket es
/// el del último evento, y no hay columna. El `ref_doc` apunta a la versión
/// del contrato que estaba en vigor.
pub async fn escribir_evento(
    store: &Store,
    ticket: &Ticket,
    kind: &str,
    state: &str,
    actor: &Actor,
    note: &str,
    extra: &[(&str, Value)],
) -> Result<String, String> {
    let entity_id = format!("ticket:{}", ticket.id);
    let (ts, event_id) = ahora();
    let mut attributes = serde_json::Map::new();
    attributes.insert("state".to_string(), Value::from(state));
    attributes.insert("role".to_string(), Value::from(ticket.role.clone()));
    attributes.insert("actor_role".to_string(), Value::from(actor.role.clone()));
    attributes.insert("actor_id".to_string(), Value::from(actor.identidad()));
    if !note.is_empty() {
        attributes.insert("note".to_string(), Value::from(note));
    }
    for (key, value) in extra {
        attributes.insert((*key).to_string(), value.clone());
    }
    store.execute(
        "INSERT INTO events (event_id, tx_id, ts, entity, kind, account, amount, unit, feature_json, ref_doc, project_id, source, void_of) VALUES (?, ?, ?, ?, ?, NULL, 0, 'count', ?, ?, ?, 'cli', NULL)",
        &[
            Value::from(event_id.clone()),
            Value::from(event_id.clone()),
            Value::from(ts),
            Value::from(entity_id.clone()),
            Value::from(kind),
            Value::from(Value::Object(attributes).to_string()),
            Value::from(format!("{entity_id}@v{}", ticket.version)),
            Value::from(ticket.project.clone()),
        ],
    ).await?;
    Ok(event_id)
}

/// El instante y el id del evento.
///
/// El id lleva el reloj: dos eventos del mismo milisegundo se ordenan por
/// id, que es el orden en que pasaron.
fn ahora() -> (String, String) {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let millis = d.as_millis() as u64;
    (
        super::store::iso8601(millis),
        format!("ev-{millis:013}-{:09}", d.subsec_nanos()),
    )
}

/// El código del catálogo de una transición.
pub fn codigo_de_transicion(desde: &str, hasta: &str) -> Result<&'static str, String> {
    Ok(match (desde, hasta) {
        ("DRAFT", "NEEDS_INFO") => "ticket_needs_info",
        ("NEEDS_INFO", "DRAFT") => "ticket_defined",
        ("DRAFT", "APPROVED") => "ticket_approved",
        ("APPROVED", "READY") => "ticket_ready",
        ("READY", "IN_PROGRESS") => "ticket_taken",
        ("IN_PROGRESS", "BLOCKED") => "ticket_blocked",
        ("BLOCKED", "IN_PROGRESS") => "ticket_unblocked",
        ("IN_PROGRESS", "IN_REVIEW") => "ticket_in_review",
        ("IN_REVIEW", "IN_PROGRESS") => "ticket_in_review",
        ("IN_REVIEW", "DONE") => "ticket_closed",
        (_, "CANCELLED") => "ticket_cancelled",
        _ => {
            return Err(format!(
                "no hay un código de catálogo para la transición {desde} → {hasta}"
            ))
        }
    })
}

// ---------------------------------------------------------------------------
// Los bloqueos.
// ---------------------------------------------------------------------------

/// Un bloqueo de un ticket.
#[derive(Debug, Clone)]
pub struct Bloqueo {
    /// El id del evento del bloqueo: es lo que lo identifica.
    pub id: String,
    /// Cuándo se detectó.
    pub at: String,
    /// Quién lo detectó.
    pub actor: String,
    /// Qué falta, qué se intentó y quién puede decidir.
    pub note: String,
    /// El ticket que bloquea, si el bloqueo es una relación.
    ///
    /// Un bloqueo del ejecutor no tiene bloqueador: se levanta con el id de
    /// su evento. Un bloqueo por relación tiene bloqueador: se levanta con
    /// el id del ticket que bloquea.
    pub block_id: String,
}

/// Los bloqueos activos del ticket.
///
/// Un bloqueo es un evento `ticket_blocked`; se levanta con un evento
/// `ticket_unblocked` que lo referencia. Los que no tienen su levantamiento
/// siguen abiertos.
pub async fn bloqueos(store: &Store, id: &str) -> Result<Vec<Bloqueo>, String> {
    let entity_id = format!("ticket:{id}");
    let mut abiertos: Vec<Bloqueo> = Vec::new();
    for evento in eventos_de(store, &entity_id).await? {
        match evento.kind.as_str() {
            "ticket_blocked" => abiertos.push(Bloqueo {
                id: evento.id.clone(),
                at: evento.ts.clone(),
                actor: evento.actor_id.clone(),
                note: evento.note.clone(),
                block_id: texto_de(&evento.features, "block_id"),
            }),
            "ticket_unblocked" => {
                let bloqueado = texto_de(&evento.features, "block_id");
                abiertos.retain(|bloqueo| bloqueo.id != bloqueado && bloqueo.block_id != bloqueado);
            }
            _ => {}
        }
    }
    Ok(abiertos)
}

/// Los tickets que este bloquea.
///
/// La relación vive en los eventos: `blocks` declara y `unblocks` levanta.
/// El resultado es la diferencia de las dos listas.
pub async fn bloques_de(store: &Store, id: &str) -> Result<Vec<String>, String> {
    let entity_id = format!("ticket:{id}");
    let mut bloques: Vec<String> = Vec::new();
    let mut levantados: Vec<String> = Vec::new();
    for evento in eventos_de(store, &entity_id).await? {
        for ticket in lista_de(&evento.features, "blocks") {
            if !bloques.contains(&ticket) {
                bloques.push(ticket);
            }
        }
        for ticket in lista_de(&evento.features, "unblocks") {
            if !levantados.contains(&ticket) {
                levantados.push(ticket);
            }
        }
    }
    Ok(bloques
        .into_iter()
        .filter(|ticket| !levantados.contains(ticket))
        .collect())
}

// ---------------------------------------------------------------------------
// El contrato: un documento versionado.
// ---------------------------------------------------------------------------

/// El id del documento del contrato de un ticket.
fn documento_id(id: &str) -> String {
    format!("ticket:{id}")
}

/// La versión vigente del contrato y su huella.
pub async fn contrato_vigente(store: &Store, id: &str) -> Result<(i64, String), String> {
    let doc_id = documento_id(id);
    let rows = store
        .query(
            "SELECT version, content_hash FROM documents WHERE id = ? AND vigente = 1 LIMIT 1",
            &[Value::from(doc_id.clone())],
        )
        .await?;
    if let Some(row) = rows.first() {
        return Ok((
            row[0].as_i64().unwrap_or_default(),
            row[1].as_str().unwrap_or_default().to_string(),
        ));
    }
    let rows = store.query(
        "SELECT version, content_hash FROM documents WHERE id = ? ORDER BY version DESC LIMIT 1",
        &[Value::from(doc_id)],
    ).await?;
    Ok(rows
        .first()
        .map(|row| {
            (
                row[0].as_i64().unwrap_or_default(),
                row[1].as_str().unwrap_or_default().to_string(),
            )
        })
        .unwrap_or((0, String::new())))
}

/// El texto de la versión vigente del contrato.
pub async fn contrato_texto(store: &Store, id: &str) -> Result<Option<String>, String> {
    let doc_id = documento_id(id);
    let rows = store
        .query(
            "SELECT content FROM documents WHERE id = ? AND vigente = 1 LIMIT 1",
            &[Value::from(doc_id)],
        )
        .await?;
    Ok(rows
        .first()
        .map(|row| row[0].as_str().unwrap_or_default().to_string()))
}

/// Guarda una versión nueva del contrato y devuelve su número y su huella.
///
/// El mismo contrato no crea versión: si el hash no cambia, no hay versión
/// nueva y el ejecutor no se detiene.
pub async fn guardar_contrato(
    store: &Store,
    ticket: &Ticket,
    contract: &str,
    actor: &Actor,
    note: &str,
) -> Result<(i64, String), String> {
    let doc_id = documento_id(&ticket.id);
    let hash = super::store::hash(contract);
    let rows = store.query(
        "SELECT version, content_hash FROM documents WHERE id = ? ORDER BY version DESC LIMIT 1",
        &[Value::from(doc_id.clone())],
    ).await?;
    if let Some(row) = rows.first() {
        if row[1].as_str().unwrap_or_default() == hash {
            return Err("el contrato no cambió: no hay versión nueva".to_string());
        }
    }
    let version = rows.first().and_then(|row| row[0].as_i64()).unwrap_or(0) + 1;
    let ahora = super::store::timestamp();
    // La versión que estaba vigente pasa a histórica: va antes del insert,
    // o apagaría la versión nueva.
    store
        .execute(
            "UPDATE documents SET vigente = 0, superseded_by = ? WHERE id = ? AND vigente = 1",
            &[
                Value::from(version.to_string()),
                Value::from(doc_id.clone()),
            ],
        )
        .await?;
    store.execute(
        "INSERT INTO documents (id, version, vigente, scope, project, title, sender, received_at, source, source_ref, url_original, mime, pages, language, content, summary, content_hash, embedding, embedding_model, superseded_by, ingested_at, ingested_by) VALUES (?, ?, 1, 'ticket', ?, ?, ?, ?, 'ticket', ?, '', 'text/markdown', 0, 'es', ?, ?, ?, '[]', '', '', ?, ?)",
        &[
            Value::from(doc_id),
            Value::from(version),
            Value::from(ticket.project.clone()),
            Value::from(ticket.title.clone()),
            Value::from(actor.identidad()),
            Value::from(ahora.clone()),
            Value::from(format!("ticket:{}", ticket.id)),
            Value::from(contract),
            Value::from(note),
            Value::from(hash.clone()),
            Value::from(ahora),
            Value::from(actor.identidad()),
        ],
    ).await?;
    Ok((version, hash))
}

// ---------------------------------------------------------------------------
// Los tickets.
// ---------------------------------------------------------------------------

/// Los filtros de la lista de tickets.
#[derive(Debug, Clone, Default)]
pub struct Filtros {
    /// El estado.
    pub state: Option<String>,
    /// El ejecutor.
    pub executor: Option<String>,
    /// El proyecto.
    pub project: Option<String>,
    /// El rol del trabajo.
    pub role: Option<String>,
    /// El asignado.
    pub assignee: Option<String>,
}

/// El siguiente id de ticket: `T-001`, `T-002`, ...
pub async fn siguiente_id(store: &Store) -> Result<String, String> {
    let rows = store
        .query("SELECT entity_id FROM entities WHERE kind = 'ticket'", &[])
        .await?;
    let mayor = rows
        .iter()
        .filter_map(|row| row[0].as_str())
        .filter_map(|id| id.strip_prefix("ticket:"))
        .filter_map(|rest| rest.strip_prefix("T-"))
        .filter_map(|numero| numero.parse::<i64>().ok())
        .max()
        .unwrap_or(0);
    Ok(format!("T-{:03}", mayor + 1))
}

/// Crea el ticket: su entidad, su primera versión del contrato y su evento.
///
/// Los atributos de más del evento de apertura (`blocks`) viajan en `extra`.
pub async fn crear(
    store: &Store,
    ticket: &Ticket,
    contract: &str,
    actor: &Actor,
    extra: &[(&str, Value)],
) -> Result<(), String> {
    let entity_id = format!("ticket:{}", ticket.id);
    let features = json!({
        "kind": ticket.kind,
        "executor": ticket.executor,
        "role": ticket.role,
        "project": ticket.project,
        "risk": ticket.risk,
        "reversible": ticket.reversible,
        "origin": ticket.origin,
        "assignee": "",
    });
    store.execute(
        "INSERT INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?, 'ticket', ?, ?, ?)",
        &[
            Value::from(entity_id),
            Value::from(ticket.title.clone()),
            Value::from(features.to_string()),
            Value::from(super::store::timestamp()),
        ],
    ).await?;
    let (version, hash) =
        guardar_contrato(store, ticket, contract, actor, "version inicial").await?;
    let mut con_version = ticket.clone();
    con_version.version = version;
    con_version.contract_hash = hash;
    escribir_evento(
        store,
        &con_version,
        "ticket_opened",
        "DRAFT",
        actor,
        "ticket creado",
        extra,
    )
    .await?;
    Ok(())
}

/// Un ticket por su id: la entidad más el log plegado.
pub async fn get(store: &Store, id: &str) -> Result<Option<Ticket>, String> {
    let entity_id = format!("ticket:{id}");
    let Some(entidad) = entidad(store, &entity_id).await? else {
        return Ok(None);
    };
    if entidad.kind != "ticket" {
        return Ok(None);
    }
    let plegado = plegar(&eventos_de(store, &entity_id).await?);
    let (version, contract_hash) = contrato_vigente(store, id).await?;
    Ok(Some(ticket_de(&entidad, &plegado, version, contract_hash)))
}

/// El ticket desde su entidad y su log plegado.
fn ticket_de(entidad: &Entidad, plegado: &Plegado, version: i64, contract_hash: String) -> Ticket {
    let id = entidad
        .id
        .strip_prefix("ticket:")
        .unwrap_or_default()
        .to_string();
    let estado = if plegado.state.is_empty() {
        "DRAFT".to_string()
    } else {
        plegado.state.clone()
    };
    let asignado = if plegado.assignee.is_empty() {
        texto_de(&entidad.features, "assignee")
    } else {
        plegado.assignee.clone()
    };
    Ticket {
        id,
        title: entidad.name.clone(),
        kind: texto_de(&entidad.features, "kind"),
        executor: texto_de(&entidad.features, "executor"),
        role: texto_de(&entidad.features, "role"),
        project: texto_de(&entidad.features, "project"),
        state: estado,
        state_before: plegado.state_before.clone(),
        version,
        contract_hash,
        risk: texto_de(&entidad.features, "risk"),
        reversible: texto_de(&entidad.features, "reversible"),
        origin: texto_de(&entidad.features, "origin"),
        assignee: asignado,
        verdict: plegado.verdict.clone(),
        created_at: entidad.created_ts.clone(),
        updated_at: plegado.updated_at.clone(),
    }
}

/// Los tickets, del más viejo al más nuevo.
pub async fn list(store: &Store, filtros: &Filtros) -> Result<Vec<Ticket>, String> {
    let entidades = store.query(
        "SELECT entity_id, kind, name, feature_json, created_ts FROM entities WHERE kind = 'ticket' ORDER BY created_ts ASC, entity_id ASC",
        &[],
    ).await?;
    let filas = store.query(
        "SELECT event_id, ts, kind, feature_json, ref_doc, entity FROM events WHERE entity LIKE 'ticket:%' ORDER BY ts ASC, event_id ASC",
        &[],
    ).await?;
    let mut tickets: Vec<Ticket> = Vec::new();
    for row in &entidades {
        let entity_id = row[0].as_str().unwrap_or_default().to_string();
        let eventos: Vec<Evento> = filas
            .iter()
            .filter(|fila| fila[5].as_str().unwrap_or_default() == entity_id)
            .map(|fila| evento_de_row(fila))
            .collect();
        let plegado = plegar(&eventos);
        let id = entity_id.strip_prefix("ticket:").unwrap_or_default();
        let (version, contract_hash) = contrato_vigente(store, id).await?;
        let entidad = Entidad {
            id: entity_id,
            kind: row[1].as_str().unwrap_or_default().to_string(),
            name: row[2].as_str().unwrap_or_default().to_string(),
            features: json_de(&row[3]),
            created_ts: row[4].as_str().unwrap_or_default().to_string(),
        };
        let ticket = ticket_de(&entidad, &plegado, version, contract_hash);
        if !coincide(&ticket, filtros) {
            continue;
        }
        tickets.push(ticket);
    }
    Ok(tickets)
}

/// Si el ticket pasa los filtros.
fn coincide(ticket: &Ticket, filtros: &Filtros) -> bool {
    let pares: [(Option<&String>, &str); 5] = [
        (filtros.state.as_ref(), &ticket.state),
        (filtros.executor.as_ref(), &ticket.executor),
        (filtros.project.as_ref(), &ticket.project),
        (filtros.role.as_ref(), &ticket.role),
        (filtros.assignee.as_ref(), &ticket.assignee),
    ];
    pares
        .iter()
        .all(|(filtro, valor)| filtro.is_none_or(|filtro| filtro == valor))
}

// ---------------------------------------------------------------------------
// Las escrituras.
// ---------------------------------------------------------------------------

/// Mueve el ticket a otro estado y deja el evento.
pub async fn mover(
    store: &Store,
    ticket: &Ticket,
    destino: &str,
    actor: &Actor,
    note: &str,
) -> Result<(), String> {
    let kind = codigo_de_transicion(&ticket.state, destino)?;
    escribir_evento(store, ticket, kind, destino, actor, note, &[])
        .await
        .map(|_| ())
}

/// Publica una versión nueva del contrato: solo el OAS.
pub async fn nueva_version(
    store: &Store,
    ticket: &Ticket,
    contract: &str,
    actor: &Actor,
    note: &str,
) -> Result<(i64, String), String> {
    let (version, hash) = guardar_contrato(store, ticket, contract, actor, note).await?;
    let mut con_version = ticket.clone();
    con_version.version = version;
    con_version.contract_hash = hash.clone();
    escribir_evento(
        store,
        &con_version,
        "ticket_defined",
        &ticket.state,
        actor,
        note,
        &[],
    )
    .await?;
    Ok((version, hash))
}

/// Un comentario: no toca el contrato.
pub async fn comentario(
    store: &Store,
    ticket: &Ticket,
    actor: &Actor,
    note: &str,
) -> Result<String, String> {
    escribir_evento(
        store,
        ticket,
        "ticket_commented",
        &ticket.state,
        actor,
        note,
        &[],
    )
    .await
}

/// Anota un bloqueo y devuelve el id del evento: es lo que lo identifica.
///
/// El bloqueo parcial deja el ticket en `IN_PROGRESS`: la parte afectada se
/// anota y el ejecutor sigue con el resto. El total lo manda a `BLOCKED`.
pub async fn bloquear(
    store: &Store,
    ticket: &Ticket,
    actor: &Actor,
    note: &str,
    total: bool,
) -> Result<String, String> {
    let estado = if total {
        "BLOCKED".to_string()
    } else {
        ticket.state.clone()
    };
    escribir_evento(store, ticket, "ticket_blocked", &estado, actor, note, &[]).await
}

/// El bloqueo queda resuelto.
///
/// El evento de levantamiento referencia el del bloqueo. Si el ticket estaba
/// `BLOCKED`, sigue en `IN_PROGRESS`: el bloqueo total se levanta con el
/// ticket.
pub async fn resolver_bloqueo(
    store: &Store,
    ticket: &Ticket,
    bloqueado: &str,
    actor: &Actor,
) -> Result<(), String> {
    let entity_id = format!("ticket:{}", ticket.id);
    let eventos = eventos_de(store, &entity_id).await?;
    let existe = eventos.iter().any(|evento| {
        evento.kind == "ticket_blocked"
            && evento.id == bloqueado
            && !eventos.iter().any(|otro| {
                otro.kind == "ticket_unblocked" && texto_de(&otro.features, "block_id") == bloqueado
            })
    });
    if !existe {
        return Err(format!(
            "no está el bloqueo {bloqueado} abierto en {}",
            ticket.id
        ));
    }
    let estado = if ticket.state == "BLOCKED" {
        "IN_PROGRESS"
    } else {
        ticket.state.as_str()
    };
    escribir_evento(
        store,
        ticket,
        "ticket_unblocked",
        estado,
        actor,
        &format!("el bloqueo {bloqueado} está resuelto"),
        &[("block_id", Value::from(bloqueado))],
    )
    .await?;
    Ok(())
}

/// El veredicto de calidad: se escribe y el estado no se mueve.
///
/// Los tres valores son los de la skill `cierre`: `aprobado`,
/// `aprobado con reparos` y `rechazado`.
pub async fn veredicto(
    store: &Store,
    ticket: &Ticket,
    actor: &Actor,
    verdict: &str,
    note: &str,
) -> Result<String, String> {
    escribir_evento(
        store,
        ticket,
        "ticket_verdict",
        &ticket.state,
        actor,
        note,
        &[("verdict", Value::from(verdict))],
    )
    .await
}

/// La unificación: el duplicado queda en `CANCELLED` y dice en cuál quedó.
///
/// El ticket que sobrevive no se toca: solo cambia el que se unifica.
pub async fn unificar(
    store: &Store,
    ticket: &Ticket,
    actor: &Actor,
    hasta: &str,
    note: &str,
) -> Result<String, String> {
    escribir_evento(
        store,
        ticket,
        "ticket_merged",
        "CANCELLED",
        actor,
        note,
        &[("merged_into", Value::from(hasta))],
    )
    .await
}

/// El ticket bloqueado queda esperando al que lo destraba.
///
/// El bloqueo es un evento del ticket bloqueado, con el id del que bloquea.
pub async fn esperar_a(
    store: &Store,
    bloqueado: &Ticket,
    bloqueador: &Ticket,
    actor: &Actor,
    note: &str,
) -> Result<String, String> {
    escribir_evento(
        store,
        bloqueado,
        "ticket_blocked",
        &bloqueado.state,
        actor,
        note,
        &[("block_id", Value::from(bloqueador.id.clone()))],
    )
    .await
}

/// La pareja del bloqueo: el bloqueado espera y el bloqueador lo declara.
///
/// Cada lado queda en su propio log: el bloqueado con el evento del
/// bloqueo, el bloqueador con la lista de lo que bloquea.
pub async fn bloquear_por(
    store: &Store,
    bloqueado: &Ticket,
    bloqueador: &Ticket,
    actor: &Actor,
    note: &str,
) -> Result<(), String> {
    esperar_a(store, bloqueado, bloqueador, actor, note).await?;
    escribir_evento(
        store,
        bloqueador,
        "ticket_linked",
        &bloqueador.state,
        actor,
        note,
        &[("blocks", json!([bloqueado.id.clone()]))],
    )
    .await?;
    Ok(())
}

/// El bloqueo por relación se levanta.
///
/// El bloqueado deja de esperar y el bloqueador deja de bloquearlo.
pub async fn desbloquear_por(
    store: &Store,
    bloqueado: &Ticket,
    bloqueador: &Ticket,
    actor: &Actor,
    note: &str,
) -> Result<(), String> {
    escribir_evento(
        store,
        bloqueado,
        "ticket_unblocked",
        &bloqueado.state,
        actor,
        note,
        &[("block_id", Value::from(bloqueador.id.clone()))],
    )
    .await?;
    escribir_evento(
        store,
        bloqueador,
        "ticket_linked",
        &bloqueador.state,
        actor,
        note,
        &[("unblocks", json!([bloqueado.id.clone()]))],
    )
    .await?;
    Ok(())
}

/// Toma el ticket: el motor decide quién lo tomó.
///
/// La secuencia es de tres pasos: la guarda entra, el evento se escribe, la
/// guarda sale.
///
/// La fila de `ticket_claims` es transitoria a propósito: si queda, es una
/// segunda copia del responsable fuera del log, y el modelo dice que no hay
/// copias. Mientras está, sirve de arbitraje: el `PRIMARY KEY` hace que el
/// segundo `INSERT` falle en una sola sentencia, en SQLite y en Turso. El
/// que pierde el `INSERT` no escribe el evento, y el que entra después
/// encuentra el estado ya movido en el log.
pub async fn tomar(store: &Store, ticket: &Ticket, actor: &Actor) -> Result<(), String> {
    // El estado manda: quien entra después del take lo encuentra movido.
    if let Some(actual) = get(store, &ticket.id).await? {
        if actual.state != "READY" {
            return Err("el ticket ya lo tomó otro".to_string());
        }
    }
    let identidad = actor.identidad();
    insertar_guarda(store, &ticket.id, &identidad, &actor.role).await?;
    let asignado = Value::from(identidad.clone());
    match escribir_evento(
        store,
        ticket,
        "ticket_taken",
        "IN_PROGRESS",
        actor,
        "tomado",
        &[("assignee", asignado)],
    )
    .await
    {
        Ok(_) => {
            // La guarda sale: el log ya tiene al responsable y no queda copia.
            store
                .execute(
                    "DELETE FROM ticket_claims WHERE ticket_id = ?",
                    &[Value::from(ticket.id.clone())],
                )
                .await?;
            actualizar_asignado(store, ticket, &identidad).await?;
            Ok(())
        }
        Err(message) => {
            let _ = store
                .execute(
                    "DELETE FROM ticket_claims WHERE ticket_id = ?",
                    &[Value::from(ticket.id.clone())],
                )
                .await;
            Err(message)
        }
    }
}

/// El plazo que una guarda del "tomar" puede esperar antes de ser huérfana.
///
/// Si el proceso muere entre el `INSERT` de la guarda y su `DELETE`, la fila
/// queda y bloquea las tomas futuras del ticket hasta que alguien la limpia a
/// mano. Pasado este plazo, la fila se trata como guarda muerta: se borra y
/// el `INSERT` se reintenta una vez.
pub const PLAZO_DE_LA_GUARDA_MS: u64 = 5 * 60 * 1000;

/// Inserta la fila de la guarda del "tomar".
///
/// Si la fila ya existe, puede ser una guarda viva (otro está tomando el
/// ticket) o una guarda huérfana: el proceso que la puso murió antes de
/// borrarla. La huérfana es vieja —más de `PLAZO_DE_LA_GUARDA_MS`— y entonces
/// se borra y se reintenta el `INSERT` una vez. La viva bloquea: el error es
/// el de verdad, "el ticket ya lo tomó otro".
async fn insertar_guarda(
    store: &Store,
    ticket_id: &str,
    identidad: &str,
    rol: &str,
) -> Result<(), String> {
    let insertar =
        async || -> Result<(), String> {
            store.execute(
            "INSERT INTO ticket_claims (ticket_id, assignee, actor, at) VALUES (?, ?, ?, ?)",
            &[
                Value::from(ticket_id.to_string()),
                Value::from(identidad.to_string()),
                Value::from(rol.to_string()),
                Value::from(super::store::timestamp()),
            ],
        ).await
        };
    match insertar().await {
        Ok(()) => Ok(()),
        Err(message) => {
            let baja = message.to_lowercase();
            if !baja.contains("constraint") && !baja.contains("unique") {
                return Err(message);
            }
            // La fila existe: ¿es una guarda viva o una huérfana?
            let at = at_de_la_guarda(store, ticket_id).await?;
            let huérfana = match &at {
                Some(at) => guarda_es_vieja(at),
                // La fila se fue entre el INSERT y la lectura: se reintenta.
                None => true,
            };
            if !huérfana {
                return Err("el ticket ya lo tomó otro".to_string());
            }
            // Guarda huérfana: se borra y se reintenta una vez.
            store
                .execute(
                    "DELETE FROM ticket_claims WHERE ticket_id = ?",
                    &[Value::from(ticket_id.to_string())],
                )
                .await?;
            match insertar().await {
                Ok(()) => Ok(()),
                Err(message) => {
                    let baja = message.to_lowercase();
                    if baja.contains("constraint") || baja.contains("unique") {
                        return Err("el ticket ya lo tomó otro".to_string());
                    }
                    Err(message)
                }
            }
        }
    }
}

/// El `at` de la fila de la guarda, si está.
async fn at_de_la_guarda(store: &Store, ticket_id: &str) -> Result<Option<String>, String> {
    let filas = store
        .query(
            "SELECT at FROM ticket_claims WHERE ticket_id = ?",
            &[Value::from(ticket_id.to_string())],
        )
        .await?;
    Ok(filas
        .first()
        .and_then(|fila| fila[0].as_str().map(|at| at.to_string())))
}

/// Si la guarda es vieja: su `at` es anterior al plazo.
///
/// El `at` es un ISO-8601 UTC de ancho fijo, así que se compara como texto:
/// el orden del texto es el orden del tiempo. Una fila con un `at` que no
/// tiene la forma no se toca: no se sabe qué edad tiene.
fn guarda_es_vieja(at: &str) -> bool {
    if at.len() != 24 || !at.ends_with('Z') {
        return false;
    }
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    let corte = super::store::iso8601(ahora.saturating_sub(PLAZO_DE_LA_GUARDA_MS));
    at < corte.as_str()
}

/// El asignado del ticket queda en la entidad: es su atributo.
async fn actualizar_asignado(store: &Store, ticket: &Ticket, assignee: &str) -> Result<(), String> {
    let entity_id = format!("ticket:{}", ticket.id);
    let Some(entidad) = entidad(store, &entity_id).await? else {
        return Ok(());
    };
    let mut features = entidad.features.clone();
    if !features.is_object() {
        features = json!({});
    }
    if let Some(atributos) = features.as_object_mut() {
        atributos.insert("assignee".to_string(), Value::from(assignee));
    }
    store
        .execute(
            "UPDATE entities SET feature_json = ? WHERE entity_id = ?",
            &[Value::from(features.to_string()), Value::from(entity_id)],
        )
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Los helpers.
// ---------------------------------------------------------------------------

/// El JSON de una columna, si se puede leer.
fn json_de(value: &Value) -> Value {
    value
        .as_str()
        .and_then(|texto| serde_json::from_str(texto).ok())
        .unwrap_or(Value::Null)
}

/// Un atributo de texto del JSON de una dimensión.
fn texto_de(features: &Value, key: &str) -> String {
    features
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Un atributo de lista del JSON de una dimensión.
fn lista_de(features: &Value, key: &str) -> Vec<String> {
    features
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una base de prueba, en un archivo temporal.
    async fn base(nombre: &str) -> Store {
        let path = std::env::temp_dir().join(format!(
            "docs-tickets-{nombre}-{}.db",
            crate::domain::store::unique()
        ));
        let store = Store::open(&path.to_string_lossy()).expect("no se pudo abrir la base");
        store.migrate().await.expect("no se pudo crear el esquema");
        store
    }

    /// Un ticket de prueba.
    fn ticket(id: &str) -> Ticket {
        Ticket {
            id: id.to_string(),
            title: "algo".to_string(),
            kind: "codigo".to_string(),
            executor: "cag".to_string(),
            role: "developer".to_string(),
            project: "alpha".to_string(),
            state: "DRAFT".to_string(),
            state_before: String::new(),
            version: 1,
            contract_hash: crate::domain::store::hash("el contrato"),
            risk: "bajo".to_string(),
            reversible: String::new(),
            origin: String::new(),
            assignee: String::new(),
            verdict: String::new(),
            created_at: "2026-12-17T00:00:00.000Z".to_string(),
            updated_at: "2026-12-17T00:00:00.000Z".to_string(),
        }
    }

    /// El agente que hace de CAG.
    fn cag() -> Actor {
        Actor {
            role: "cag".to_string(),
            id: None,
            work_role: None,
        }
    }

    #[test]
    fn el_ticket_se_crea_como_entidad_y_con_su_primer_evento() {
        crate::bloquear(async {
            let store = base("crear").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");

            let entidad = entidad(&store, "ticket:T-001")
                .await
                .expect("no se pudo leer")
                .expect("no está");
            assert_eq!(entidad.kind, "ticket");
            assert_eq!(entidad.name, "algo");
            assert_eq!(texto_de(&entidad.features, "role"), "developer");

            let guardado = get(&store, "T-001")
                .await
                .expect("no se pudo leer")
                .expect("no está");
            assert_eq!(guardado.state, "DRAFT");
            assert_eq!(guardado.version, 1);
            assert_eq!(guardado.contract_hash, ticket.contract_hash);

            let eventos = eventos_de(&store, "ticket:T-001")
                .await
                .expect("no se pudo leer");
            assert_eq!(eventos.len(), 1);
            assert_eq!(eventos[0].kind, "ticket_opened");
            assert_eq!(eventos[0].state, "DRAFT");
            assert_eq!(eventos[0].ref_doc, "ticket:T-001@v1");
        })
    }

    #[test]
    fn el_estado_se_plega_del_log_y_no_de_la_entidad() {
        crate::bloquear(async {
            let store = base("plegar").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");

            mover(&store, &guardado, "APPROVED", &cag(), "aprobado")
                .await
                .expect("no se pudo mover");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "APPROVED");

            // La entidad no tiene estado: el estado sale del último evento.
            let entidad = entidad(&store, "ticket:T-001")
                .await
                .expect("lee")
                .expect("existe");
            assert!(entidad.features.get("state").is_none());
        })
    }

    #[test]
    fn el_estado_anterior_se_guarda_cuando_pide_informacion() {
        crate::bloquear(async {
            let store = base("needs-info").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            mover(&store, &guardado, "NEEDS_INFO", &cag(), "falta un dato")
                .await
                .expect("no se pudo mover");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "NEEDS_INFO");
            assert_eq!(guardado.state_before, "DRAFT");
        })
    }

    #[test]
    fn la_version_nueva_cambia_el_hash_y_la_otra_no() {
        crate::bloquear(async {
            let store = base("version").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            let (version, hash) =
                nueva_version(&store, &guardado, "otro contrato", &cag(), "cambio")
                    .await
                    .expect("no se pudo versionar");
            assert_eq!(version, 2);
            assert_ne!(hash, guardado.contract_hash);
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.version, 2);
            assert_eq!(guardado.contract_hash, hash);
            // El mismo contrato no crea versión.
            assert!(
                nueva_version(&store, &guardado, "otro contrato", &cag(), "nada")
                    .await
                    .is_err()
            );
        })
    }

    #[test]
    fn el_bloqueo_parcial_no_mueve_el_ticket_y_el_total_si() {
        crate::bloquear(async {
            let store = base("bloqueo").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");

            let parcial = bloquear(&store, &guardado, &cag(), "falta la clave", false)
                .await
                .expect("no se pudo bloquear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "DRAFT");

            let total = bloquear(&store, &guardado, &cag(), "no hay red", true)
                .await
                .expect("no se pudo");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "BLOCKED");

            // Los bloqueos activos son los que no tienen su levantamiento.
            let activos = bloqueos(&store, "T-001").await.expect("lee");
            assert_eq!(activos.len(), 2);
            resolver_bloqueo(&store, &guardado, &parcial, &cag())
                .await
                .expect("no se pudo resolver");
            let activos = bloqueos(&store, "T-001").await.expect("lee");
            assert_eq!(activos.len(), 1);
            assert_eq!(activos[0].id, total);
        })
    }

    #[test]
    fn dos_personas_no_toman_el_mismo_ticket() {
        crate::bloquear(async {
            let store = base("tomar").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            mover(&store, &guardado, "APPROVED", &cag(), "aprobado")
                .await
                .expect("no se pudo mover");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            mover(&store, &guardado, "READY", &cag(), "listo")
                .await
                .expect("no se pudo mover");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");

            let uno = Actor {
                role: "cag".to_string(),
                id: Some("111".to_string()),
                work_role: None,
            };
            let dos = Actor {
                role: "cag".to_string(),
                id: Some("222".to_string()),
                work_role: None,
            };
            tomar(&store, &guardado, &uno)
                .await
                .expect("no se pudo tomar");
            let error = tomar(&store, &guardado, &dos)
                .await
                .expect_err("no se puede tomar dos veces");
            assert!(error.contains("ya lo tomó"), "{error}");

            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "IN_PROGRESS");
            assert_eq!(guardado.assignee, "111");
            let eventos = eventos_de(&store, "ticket:T-001").await.expect("lee");
            assert_eq!(
                eventos.iter().filter(|e| e.kind == "ticket_taken").count(),
                1
            );
        })
    }

    #[test]
    fn el_catalogo_tiene_los_codigos_del_ciclo_de_vida() {
        crate::bloquear(async {
            let store = base("catalogo").await;
            for (code, _) in CATALOGO {
                let rows = store
                    .query(
                        "SELECT class FROM catalog WHERE code = ?",
                        &[Value::from(*code)],
                    )
                    .await
                    .expect("no se pudo leer");
                assert!(!rows.is_empty(), "falta el código {code}");
                assert_eq!(rows[0][0].as_str().unwrap_or_default(), "productivity");
            }
        })
    }

    #[test]
    fn los_ids_siguen_la_serie() {
        crate::bloquear(async {
            let store = base("ids").await;
            assert_eq!(
                siguiente_id(&store).await.expect("no se pudo calcular"),
                "T-001"
            );
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            assert_eq!(
                siguiente_id(&store).await.expect("no se pudo calcular"),
                "T-002"
            );
        })
    }

    // -----------------------------------------------------------------------
    // El roster: las personas, los proyectos y los equipos.
    // -----------------------------------------------------------------------

    #[test]
    fn el_roster_se_escribe_como_entidades_del_core() {
        crate::bloquear(async {
            let store = base("roster").await;
            upsert_persona(&store, "111", "Ana", "developer", Some("core"))
                .await
                .expect("no se pudo");
            upsert_proyecto(&store, "alpha", "Proyecto Alpha", Some("111"), Some("c1"))
                .await
                .expect("no se pudo");
            upsert_equipo(&store, "core", "Equipo Core", Some("111"))
                .await
                .expect("no se pudo");

            let persona = entidad(&store, "worker:111")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(persona.kind, "worker");
            assert_eq!(persona.name, "Ana");
            assert_eq!(texto_de(&persona.features, "discord_id"), "111");
            assert_eq!(texto_de(&persona.features, "role"), "developer");
            assert_eq!(texto_de(&persona.features, "team"), "core");

            let proyecto = entidad(&store, "project:alpha")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(proyecto.kind, "project");
            assert_eq!(texto_de(&proyecto.features, "discord_channel_id"), "c1");
            assert_eq!(texto_de(&proyecto.features, "po"), "111");
            assert!(lista_de(&proyecto.features, "members").is_empty());

            let equipo = entidad(&store, "team:core")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(equipo.kind, "team");
            assert_eq!(texto_de(&equipo.features, "lead"), "111");

            // El roster se lee como el runtime lo lee.
            let persona = persona_por_discord(&store, "111")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(persona.rol, "developer");
            assert_eq!(persona.equipo, "core");
            let proyectos = proyectos(&store).await.expect("lee");
            assert_eq!(proyectos.len(), 1);
            assert_eq!(proyectos[0].id, "alpha");
            assert_eq!(proyectos[0].po, "111");
        })
    }

    #[test]
    fn el_miembro_se_agrega_y_se_saca_con_el_json_entero() {
        crate::bloquear(async {
            let store = base("miembros").await;
            upsert_persona(&store, "111", "Ana", "developer", None)
                .await
                .expect("no se pudo");
            upsert_persona(&store, "222", "Beto", "qa", None)
                .await
                .expect("no se pudo");
            upsert_proyecto(&store, "alpha", "Alpha", None, None)
                .await
                .expect("no se pudo");
            upsert_equipo(&store, "core", "Core", None)
                .await
                .expect("no se pudo");

            miembro_de_proyecto(&store, "alpha", "111", false)
                .await
                .expect("no se pudo agregar");
            miembro_de_proyecto(&store, "alpha", "222", false)
                .await
                .expect("no se pudo agregar");
            let proyecto = entidad(&store, "project:alpha")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(
                lista_de(&proyecto.features, "members"),
                vec!["111".to_string(), "222".to_string()]
            );

            // Sacar a uno reescribe la lista entera: no queda el que estaba.
            miembro_de_proyecto(&store, "alpha", "111", true)
                .await
                .expect("no se pudo sacar");
            let proyecto = entidad(&store, "project:alpha")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(
                lista_de(&proyecto.features, "members"),
                vec!["222".to_string()]
            );

            miembro_de_equipo(&store, "core", "111", false)
                .await
                .expect("no se pudo agregar");
            let equipo = entidad(&store, "team:core")
                .await
                .expect("lee")
                .expect("no está");
            assert_eq!(
                lista_de(&equipo.features, "members"),
                vec!["111".to_string()]
            );

            // Un proyecto que no está no se inventa.
            assert!(miembro_de_proyecto(&store, "beta", "111", false)
                .await
                .is_err());
        })
    }

    // -----------------------------------------------------------------------
    // El veredicto, la unificación y la relación de bloqueo.
    // -----------------------------------------------------------------------

    #[test]
    fn el_veredicto_se_escribe_y_no_mueve_el_estado() {
        crate::bloquear(async {
            let store = base("veredicto").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            veredicto(
                &store,
                &guardado,
                &cag(),
                "aprobado con reparos",
                "falta la prueba",
            )
            .await
            .expect("no se pudo veredicto");

            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "DRAFT");
            assert_eq!(guardado.verdict, "aprobado con reparos");
            let eventos = eventos_de(&store, "ticket:T-001").await.expect("lee");
            let ultimo = eventos.last().expect("no hay evento");
            assert_eq!(ultimo.kind, "ticket_verdict");
            assert_eq!(
                texto_de(&ultimo.features, "verdict"),
                "aprobado con reparos"
            );
        })
    }

    #[test]
    fn la_unificacion_cancela_el_duplicado_y_deja_intacto_el_que_sobrevive() {
        crate::bloquear(async {
            let store = base("unificar").await;
            let duplicado = ticket("T-001");
            crear(&store, &duplicado, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let otro = ticket("T-002");
            crear(&store, &otro, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            unificar(&store, &guardado, &cag(), "T-002", "duplicado")
                .await
                .expect("no se pudo unificar");

            let duplicado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(duplicado.state, "CANCELLED");
            let sobreviviente = get(&store, "T-002").await.expect("lee").expect("existe");
            assert_eq!(sobreviviente.state, "DRAFT");

            let eventos = eventos_de(&store, "ticket:T-001").await.expect("lee");
            let ultimo = eventos.last().expect("no hay evento");
            assert_eq!(ultimo.kind, "ticket_merged");
            assert_eq!(texto_de(&ultimo.features, "merged_into"), "T-002");
        })
    }

    #[test]
    fn la_relacion_de_bloqueo_deja_la_pareja_en_el_log() {
        crate::bloquear(async {
            let store = base("relacion").await;
            let bloqueado = ticket("T-001");
            crear(&store, &bloqueado, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let bloqueador = ticket("T-002");
            crear(&store, &bloqueador, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let uno = get(&store, "T-001").await.expect("lee").expect("existe");
            let dos = get(&store, "T-002").await.expect("lee").expect("existe");

            bloquear_por(&store, &uno, &dos, &cag(), "falta la clave")
                .await
                .expect("no se pudo bloquear");

            // El bloqueado espera, y su bloqueo dice quién lo bloquea.
            let activos = bloqueos(&store, "T-001").await.expect("lee");
            assert_eq!(activos.len(), 1);
            assert_eq!(activos[0].block_id, "T-002");
            assert_eq!(activos[0].note, "falta la clave");

            // El bloqueador declara lo que bloquea.
            assert_eq!(
                bloques_de(&store, "T-002").await.expect("lee"),
                vec!["T-001".to_string()]
            );

            // El levantamiento limpia los dos lados.
            desbloquear_por(&store, &uno, &dos, &cag(), "resuelto")
                .await
                .expect("no se pudo");
            assert!(bloqueos(&store, "T-001").await.expect("lee").is_empty());
            assert!(bloques_de(&store, "T-002").await.expect("lee").is_empty());
        })
    }

    #[test]
    fn la_guarda_del_tomar_es_transitoria() {
        crate::bloquear(async {
            let store = base("guarda").await;
            let ticket = ticket("T-001");
            crear(&store, &ticket, "el contrato", &cag(), &[])
                .await
                .expect("no se pudo crear");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            mover(&store, &guardado, "APPROVED", &cag(), "aprobado")
                .await
                .expect("no se pudo mover");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            mover(&store, &guardado, "READY", &cag(), "listo")
                .await
                .expect("no se pudo mover");
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");

            assert_eq!(filas(&store).await, 0);

            tomar(&store, &guardado, &cag())
                .await
                .expect("no se pudo tomar");

            // La fila sale con el evento: no queda copia del responsable.
            assert_eq!(filas(&store).await, 0);
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "IN_PROGRESS");
            assert_eq!(guardado.assignee, "cag");
        })
    }

    /// Las filas de la guarda: cuántas quedan.
    async fn filas(store: &Store) -> i64 {
        store
            .query("SELECT COUNT(*) FROM ticket_claims", &[])
            .await
            .expect("no se pudo leer")[0][0]
            .as_i64()
            .unwrap_or_default()
    }

    /// Un ticket `READY`, listo para ser tomado.
    async fn listo(store: &Store) -> Ticket {
        let ticket = ticket("T-001");
        crear(store, &ticket, "el contrato", &cag(), &[])
            .await
            .expect("no se pudo crear");
        let guardado = get(store, "T-001").await.expect("lee").expect("existe");
        mover(store, &guardado, "APPROVED", &cag(), "aprobado")
            .await
            .expect("no se pudo mover");
        let guardado = get(store, "T-001").await.expect("lee").expect("existe");
        mover(store, &guardado, "READY", &cag(), "listo")
            .await
            .expect("no se pudo mover");
        get(store, "T-001").await.expect("lee").expect("existe")
    }

    /// La guarda huérfana: la fila de un proceso que murió antes de borrarla.
    async fn sembrar_guarda(store: &Store, at: &str) {
        store
            .execute(
                "INSERT INTO ticket_claims (ticket_id, assignee, actor, at) VALUES ('T-001', 'cag', 'cag', ?)",
                &[Value::from(at.to_string())],
            ).await
            .expect("no se pudo sembrar la guarda");
    }

    #[test]
    fn una_guarda_vieja_se_limpia_y_el_take_continua() {
        crate::bloquear(async {
            let store = base("guarda-vieja").await;
            let guardado = listo(&store).await;
            // La guarda tiene más de `PLAZO_DE_LA_GUARDA_MS`: está huérfana.
            sembrar_guarda(&store, "2020-01-01T00:00:00.000Z").await;

            tomar(&store, &guardado, &cag())
                .await
                .expect("la guarda vieja no bloqueó el take");

            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "IN_PROGRESS");
            let filas = store
                .query("SELECT COUNT(*) FROM ticket_claims", &[])
                .await
                .expect("no se pudo leer")[0][0]
                .as_i64()
                .unwrap_or_default();
            assert_eq!(filas, 0, "la guarda huérfana no queda en la base");
        })
    }

    #[test]
    fn una_guarda_fresca_bloquea_el_take() {
        crate::bloquear(async {
            let store = base("guarda-fresca").await;
            let guardado = listo(&store).await;
            // La guarda es de ahora: otro está tomando el ticket.
            sembrar_guarda(&store, &crate::domain::store::timestamp()).await;

            let error = tomar(&store, &guardado, &cag())
                .await
                .expect_err("la guarda fresca bloquea");
            assert!(error.contains("ya lo tomó otro"), "{error}");

            // El ticket no se movió.
            let guardado = get(&store, "T-001").await.expect("lee").expect("existe");
            assert_eq!(guardado.state, "READY");
        })
    }
}
