//! La base de los tickets: el estado, las versiones y la traza.
//!
//! El contrato de un ticket vive en la base —la fuente de verdad—. Cada
//! versión es una instantánea con su hash y cada cambio deja un evento, así
//! que el historial se puede leer sin depender de un archivo.

use serde_json::Value;

use super::tickets::Ticket;
use super::Store;

/// El esquema de los tickets.
///
/// `tickets` tiene el estado vigente; `ticket_versions` guarda cada versión
/// del contrato con su hash; `ticket_events` es la traza; `ticket_blockers`
/// son los bloqueos, con los que siguen abiertos.
pub const SCHEMA_TICKETS: &[&str] = &[
    r#"
CREATE TABLE IF NOT EXISTS tickets (
  id            TEXT    NOT NULL,
  title         TEXT    NOT NULL,
  kind          TEXT    NOT NULL,
  executor      TEXT    NOT NULL DEFAULT '',
  state         TEXT    NOT NULL,
  state_before  TEXT    NOT NULL DEFAULT '',
  version       INTEGER NOT NULL,
  contract_hash TEXT    NOT NULL,
  risk          TEXT    NOT NULL DEFAULT 'bajo',
  reversible    TEXT    NOT NULL DEFAULT '',
  origin        TEXT    NOT NULL DEFAULT '',
  created_at    TEXT    NOT NULL,
  updated_at    TEXT    NOT NULL,
  PRIMARY KEY (id)
);
"#,
    r#"
-- Las versiones del contrato: la vigente y las que quedaron atrás.
CREATE TABLE IF NOT EXISTS ticket_versions (
  ticket_id   TEXT    NOT NULL,
  version     INTEGER NOT NULL,
  contract    TEXT    NOT NULL,
  hash        TEXT    NOT NULL,
  note        TEXT    NOT NULL DEFAULT '',
  created_at  TEXT    NOT NULL,
  PRIMARY KEY (ticket_id, version)
);
"#,
    r#"
-- La traza: qué pasó, quién lo hizo y desde qué estado.
CREATE TABLE IF NOT EXISTS ticket_events (
  id         INTEGER NOT NULL,
  ticket_id  TEXT    NOT NULL,
  at         TEXT    NOT NULL,
  actor      TEXT    NOT NULL,
  kind       TEXT    NOT NULL,
  from_state TEXT    NOT NULL DEFAULT '',
  to_state   TEXT    NOT NULL DEFAULT '',
  note       TEXT    NOT NULL DEFAULT '',
  PRIMARY KEY (id)
);
"#,
    r#"
-- Los bloqueos: parciales (el ticket sigue) o totales (el ticket para).
CREATE TABLE IF NOT EXISTS ticket_blockers (
  id          INTEGER NOT NULL,
  ticket_id   TEXT    NOT NULL,
  at          TEXT    NOT NULL,
  actor       TEXT    NOT NULL,
  note        TEXT    NOT NULL,
  resolved    INTEGER NOT NULL DEFAULT 0,
  resolved_at TEXT    NOT NULL DEFAULT '',
  resolved_by TEXT    NOT NULL DEFAULT '',
  PRIMARY KEY (id)
);
"#,
];

/// Un evento de la traza.
#[derive(Debug, Clone)]
pub struct Evento {
    /// El número del evento.
    pub id: i64,
    /// Cuándo pasó.
    pub at: String,
    /// Quién lo hizo.
    pub actor: String,
    /// Qué pasó: create, transition, version, comment, block, resolve-block.
    pub kind: String,
    /// De qué estado salió.
    pub from_state: String,
    /// A qué estado llegó.
    pub to_state: String,
    /// La nota: el motivo, el resumen o el comentario.
    pub note: String,
}

/// Un bloqueo de un ticket.
#[derive(Debug, Clone)]
pub struct Bloqueo {
    /// El número del bloqueo.
    pub id: i64,
    /// Cuándo se detectó.
    pub at: String,
    /// Quién lo detectó.
    pub actor: String,
    /// Qué falta, qué se intentó y quién puede decidir.
    pub note: String,
    /// Si ya se resolvió.
    pub resolved: bool,
}

/// Crea el ticket y su primera versión.
pub fn crear(store: &Store, ticket: &Ticket, contract: &str, actor: &str) -> Result<(), String> {
    let ahora = super::timestamp();
    store.execute(
        "INSERT INTO tickets (id, title, kind, executor, state, state_before, version, contract_hash, risk, reversible, origin, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Value::from(ticket.id.clone()),
            Value::from(ticket.title.clone()),
            Value::from(ticket.kind.clone()),
            Value::from(ticket.executor.clone()),
            Value::from(ticket.state.clone()),
            Value::from(ticket.state_before.clone()),
            Value::from(ticket.version),
            Value::from(ticket.contract_hash.clone()),
            Value::from(ticket.risk.clone()),
            Value::from(ticket.reversible.clone()),
            Value::from(ticket.origin.clone()),
            Value::from(ticket.created_at.clone()),
            Value::from(ahora.clone()),
        ],
    )?;
    store.execute(
        "INSERT INTO ticket_versions (ticket_id, version, contract, hash, note, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        &[
            Value::from(ticket.id.clone()),
            Value::from(ticket.version),
            Value::from(contract),
            Value::from(ticket.contract_hash.clone()),
            Value::from("version inicial"),
            Value::from(ahora),
        ],
    )?;
    evento(
        store,
        &ticket.id,
        actor,
        "create",
        "",
        "DRAFT",
        "ticket creado",
    )
}

/// El siguiente id de ticket: `T-001`, `T-002`, ...
pub fn siguiente_id(store: &Store) -> Result<String, String> {
    let rows = store.query("SELECT id FROM tickets", &[])?;
    let mayor = rows
        .iter()
        .filter_map(|row| row[0].as_str())
        .filter_map(|id| id.strip_prefix("T-"))
        .filter_map(|numero| numero.parse::<i64>().ok())
        .max()
        .unwrap_or(0);
    Ok(format!("T-{:03}", mayor + 1))
}

/// Un ticket por su id.
pub fn get(store: &Store, id: &str) -> Result<Option<Ticket>, String> {
    let rows = store.query(
        "SELECT id, title, kind, executor, state, state_before, version, contract_hash, risk, reversible, origin, created_at, updated_at FROM tickets WHERE id = ?",
        &[Value::from(id)],
    )?;
    Ok(rows.first().map(|row| Ticket {
        id: row[0].as_str().unwrap_or_default().to_string(),
        title: row[1].as_str().unwrap_or_default().to_string(),
        kind: row[2].as_str().unwrap_or_default().to_string(),
        executor: row[3].as_str().unwrap_or_default().to_string(),
        state: row[4].as_str().unwrap_or_default().to_string(),
        state_before: row[5].as_str().unwrap_or_default().to_string(),
        version: row[6].as_i64().unwrap_or_default(),
        contract_hash: row[7].as_str().unwrap_or_default().to_string(),
        risk: row[8].as_str().unwrap_or_default().to_string(),
        reversible: row[9].as_str().unwrap_or_default().to_string(),
        origin: row[10].as_str().unwrap_or_default().to_string(),
        created_at: row[11].as_str().unwrap_or_default().to_string(),
        updated_at: row[12].as_str().unwrap_or_default().to_string(),
    }))
}

/// Los tickets, del más viejo al más nuevo.
///
/// Con `state` y `executor` se filtra; sin filtro salen todos.
pub fn list(
    store: &Store,
    state: Option<&str>,
    executor: Option<&str>,
    limit: usize,
) -> Result<Vec<Ticket>, String> {
    let mut clauses = Vec::new();
    let mut params: Vec<Value> = Vec::new();
    if let Some(state) = state {
        clauses.push("state = ?".to_string());
        params.push(Value::from(state));
    }
    if let Some(executor) = executor {
        clauses.push("executor = ?".to_string());
        params.push(Value::from(executor));
    }
    let where_clause = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };
    let sql = format!(
        "SELECT id, title, kind, executor, state, state_before, version, contract_hash, risk, reversible, origin, created_at, updated_at FROM tickets{where_clause} ORDER BY created_at ASC LIMIT {limit}"
    );
    Ok(store
        .query(&sql, &params)?
        .iter()
        .map(|row| Ticket {
            id: row[0].as_str().unwrap_or_default().to_string(),
            title: row[1].as_str().unwrap_or_default().to_string(),
            kind: row[2].as_str().unwrap_or_default().to_string(),
            executor: row[3].as_str().unwrap_or_default().to_string(),
            state: row[4].as_str().unwrap_or_default().to_string(),
            state_before: row[5].as_str().unwrap_or_default().to_string(),
            version: row[6].as_i64().unwrap_or_default(),
            contract_hash: row[7].as_str().unwrap_or_default().to_string(),
            risk: row[8].as_str().unwrap_or_default().to_string(),
            reversible: row[9].as_str().unwrap_or_default().to_string(),
            origin: row[10].as_str().unwrap_or_default().to_string(),
            created_at: row[11].as_str().unwrap_or_default().to_string(),
            updated_at: row[12].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

/// Mueve el ticket a otro estado y deja el evento.
///
/// Al pasar por `NEEDS_INFO` se guarda el estado del que venía: de ahí se
/// vuelve, y a ningún otro.
pub fn mover(
    store: &Store,
    ticket: &Ticket,
    destino: &str,
    actor: &str,
    note: &str,
) -> Result<(), String> {
    let ahora = super::timestamp();
    let previo = if destino == "NEEDS_INFO" {
        ticket.state.clone()
    } else {
        String::new()
    };
    store.execute(
        "UPDATE tickets SET state = ?, state_before = ?, updated_at = ? WHERE id = ?",
        &[
            Value::from(destino),
            Value::from(previo),
            Value::from(ahora),
            Value::from(ticket.id.clone()),
        ],
    )?;
    evento(
        store,
        &ticket.id,
        actor,
        "transition",
        &ticket.state,
        destino,
        note,
    )
}

/// Publica una versión nueva del contrato.
///
/// El mismo contrato no crea versión: si el hash no cambia, no hay versión
/// nueva y el ejecutor no se detiene.
pub fn nueva_version(
    store: &Store,
    ticket: &Ticket,
    contract: &str,
    note: &str,
) -> Result<(i64, String), String> {
    let hash = super::hash(contract);
    if hash == ticket.contract_hash {
        return Err("el contrato no cambió: no hay versión nueva".to_string());
    }
    let version = ticket.version + 1;
    let ahora = super::timestamp();
    store.execute(
        "INSERT INTO ticket_versions (ticket_id, version, contract, hash, note, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        &[
            Value::from(ticket.id.clone()),
            Value::from(version),
            Value::from(contract),
            Value::from(hash.clone()),
            Value::from(note),
            Value::from(ahora.clone()),
        ],
    )?;
    store.execute(
        "UPDATE tickets SET version = ?, contract_hash = ?, updated_at = ? WHERE id = ?",
        &[
            Value::from(version),
            Value::from(hash.clone()),
            Value::from(ahora),
            Value::from(ticket.id.clone()),
        ],
    )?;
    evento(
        store,
        &ticket.id,
        "oas",
        "version",
        &ticket.state,
        &ticket.state,
        note,
    )?;
    Ok((version, hash))
}

/// Un comentario: no toca el contrato.
pub fn comentario(store: &Store, id: &str, actor: &str, note: &str) -> Result<(), String> {
    evento(store, id, actor, "comment", "", "", note)
}

/// Anota un bloqueo y devuelve su número.
///
/// El bloqueo parcial deja el ticket en `IN_PROGRESS`: la parte afectada se
/// anota y el ejecutor sigue con el resto.
pub fn bloquear(store: &Store, id: &str, actor: &str, note: &str) -> Result<i64, String> {
    let ahora = super::timestamp();
    let numero = siguiente_numero(store, "ticket_blockers")?;
    store.execute(
        "INSERT INTO ticket_blockers (id, ticket_id, at, actor, note, resolved, resolved_at, resolved_by) VALUES (?, ?, ?, ?, ?, 0, '', '')",
        &[
            Value::from(numero),
            Value::from(id),
            Value::from(ahora),
            Value::from(actor),
            Value::from(note),
        ],
    )?;
    evento(store, id, actor, "block", "", "", note)?;
    Ok(numero)
}

/// El bloqueo queda resuelto.
pub fn resolver_bloqueo(store: &Store, id: &str, numero: i64, actor: &str) -> Result<(), String> {
    let rows = store.query(
        "SELECT id FROM ticket_blockers WHERE id = ? AND ticket_id = ? AND resolved = 0",
        &[Value::from(numero), Value::from(id)],
    )?;
    if rows.is_empty() {
        return Err(format!("no está el bloqueo {numero} abierto en {id}"));
    }
    let ahora = super::timestamp();
    store.execute(
        "UPDATE ticket_blockers SET resolved = 1, resolved_at = ?, resolved_by = ? WHERE id = ?",
        &[Value::from(ahora), Value::from(actor), Value::from(numero)],
    )?;
    evento(
        store,
        id,
        actor,
        "resolve-block",
        "",
        "",
        &format!("bloqueo {numero} resuelto"),
    )
}

/// El contrato de una versión: el texto y su hash.
pub fn version(store: &Store, id: &str, version: i64) -> Result<Option<(String, String)>, String> {
    let rows = store.query(
        "SELECT contract, hash FROM ticket_versions WHERE ticket_id = ? AND version = ?",
        &[Value::from(id), Value::from(version)],
    )?;
    Ok(rows.first().map(|row| {
        (
            row[0].as_str().unwrap_or_default().to_string(),
            row[1].as_str().unwrap_or_default().to_string(),
        )
    }))
}

/// La traza del ticket, del más viejo al más nuevo.
pub fn eventos(store: &Store, id: &str) -> Result<Vec<Evento>, String> {
    let rows = store.query(
        "SELECT id, at, actor, kind, from_state, to_state, note FROM ticket_events WHERE ticket_id = ? ORDER BY id ASC",
        &[Value::from(id)],
    )?;
    Ok(rows
        .iter()
        .map(|row| Evento {
            id: row[0].as_i64().unwrap_or_default(),
            at: row[1].as_str().unwrap_or_default().to_string(),
            actor: row[2].as_str().unwrap_or_default().to_string(),
            kind: row[3].as_str().unwrap_or_default().to_string(),
            from_state: row[4].as_str().unwrap_or_default().to_string(),
            to_state: row[5].as_str().unwrap_or_default().to_string(),
            note: row[6].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

/// Los bloqueos del ticket: los abiertos primero.
pub fn bloqueos(store: &Store, id: &str) -> Result<Vec<Bloqueo>, String> {
    let rows = store.query(
        "SELECT id, at, actor, note, resolved FROM ticket_blockers WHERE ticket_id = ? ORDER BY resolved ASC, id ASC",
        &[Value::from(id)],
    )?;
    Ok(rows
        .iter()
        .map(|row| Bloqueo {
            id: row[0].as_i64().unwrap_or_default(),
            at: row[1].as_str().unwrap_or_default().to_string(),
            actor: row[2].as_str().unwrap_or_default().to_string(),
            note: row[3].as_str().unwrap_or_default().to_string(),
            resolved: row[4].as_i64().unwrap_or_default() != 0,
        })
        .collect())
}

/// Anota un evento en la traza.
fn evento(
    store: &Store,
    id: &str,
    actor: &str,
    kind: &str,
    from_state: &str,
    to_state: &str,
    note: &str,
) -> Result<(), String> {
    let ahora = super::timestamp();
    let numero = siguiente_numero(store, "ticket_events")?;
    store.execute(
        "INSERT INTO ticket_events (id, ticket_id, at, actor, kind, from_state, to_state, note) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Value::from(numero),
            Value::from(id),
            Value::from(ahora),
            Value::from(actor),
            Value::from(kind),
            Value::from(from_state),
            Value::from(to_state),
            Value::from(note),
        ],
    )
}

/// El siguiente número de una tabla con id numérico.
fn siguiente_numero(store: &Store, tabla: &str) -> Result<i64, String> {
    let sql = format!("SELECT COALESCE(MAX(id), 0) + 1 FROM {tabla}");
    let rows = store.query(&sql, &[])?;
    Ok(rows.first().and_then(|row| row[0].as_i64()).unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una base de prueba, en un archivo temporal.
    fn base(nombre: &str) -> Store {
        let path = std::env::temp_dir().join(format!(
            "docs-tickets-{nombre}-{}.db",
            super::super::unique()
        ));
        let store = Store::open(&path.to_string_lossy()).expect("no se pudo abrir la base");
        store.migrate().expect("no se pudo crear el esquema");
        store
    }

    /// Un ticket de prueba.
    fn ticket(id: &str) -> Ticket {
        Ticket {
            id: id.to_string(),
            title: "algo".to_string(),
            kind: "codigo".to_string(),
            executor: "cag".to_string(),
            state: "DRAFT".to_string(),
            state_before: String::new(),
            version: 1,
            contract_hash: super::super::hash("el contrato"),
            risk: "bajo".to_string(),
            reversible: String::new(),
            origin: String::new(),
            created_at: "2026-12-17T00:00:00.000Z".to_string(),
            updated_at: "2026-12-17T00:00:00.000Z".to_string(),
        }
    }

    #[test]
    fn el_ticket_se_crea_con_su_primera_version() {
        let store = base("crear");
        let ticket = ticket("T-001");
        crear(&store, &ticket, "el contrato", "oas").expect("no se pudo crear");
        let guardado = get(&store, "T-001")
            .expect("no se pudo leer")
            .expect("no está");
        assert_eq!(guardado.state, "DRAFT");
        assert_eq!(guardado.version, 1);
        let (contract, hash) = version(&store, "T-001", 1)
            .expect("no se pudo leer")
            .expect("no está");
        assert_eq!(contract, "el contrato");
        assert_eq!(hash, ticket.contract_hash);
        let eventos = eventos(&store, "T-001").expect("no se pudo leer");
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].kind, "create");
    }

    #[test]
    fn la_version_nueva_cambia_el_hash_y_la_otra_no() {
        let store = base("version");
        let ticket = ticket("T-001");
        crear(&store, &ticket, "el contrato", "oas").expect("no se pudo crear");
        let (version, hash) = nueva_version(&store, &ticket, "otro contrato", "cambio el alcance")
            .expect("no se pudo versionar");
        assert_eq!(version, 2);
        assert_ne!(hash, ticket.contract_hash);
        let guardado = get(&store, "T-001")
            .expect("no se pudo leer")
            .expect("no está");
        assert_eq!(guardado.version, 2);
        assert_eq!(guardado.contract_hash, hash);
        // El mismo contrato no crea versión.
        let repetido = nueva_version(&store, &guardado, "otro contrato", "nada");
        assert!(repetido.is_err());
    }

    #[test]
    fn el_bloqueo_parcial_no_mueve_el_ticket() {
        let store = base("bloqueo");
        let ticket = ticket("T-001");
        crear(&store, &ticket, "el contrato", "oas").expect("no se pudo crear");
        let numero = bloquear(&store, "T-001", "cag", "falta la clave de la API")
            .expect("no se pudo bloquear");
        let guardado = get(&store, "T-001")
            .expect("no se pudo leer")
            .expect("no está");
        assert_eq!(guardado.state, "DRAFT");
        let lista = bloqueos(&store, "T-001").expect("no se pudo leer");
        assert_eq!(lista.len(), 1);
        assert!(!lista[0].resolved);
        resolver_bloqueo(&store, "T-001", numero, "oas").expect("no se pudo resolver");
        let resueltos = bloqueos(&store, "T-001").expect("no se pudo leer");
        assert!(resueltos[0].resolved);
    }

    #[test]
    fn needs_info_guarda_el_estado_del_que_venia() {
        let store = base("needs-info");
        let ticket = ticket("T-001");
        crear(&store, &ticket, "el contrato", "oas").expect("no se pudo crear");
        mover(&store, &ticket, "NEEDS_INFO", "oas", "falta un dato").expect("no se pudo mover");
        let guardado = get(&store, "T-001")
            .expect("no se pudo leer")
            .expect("no está");
        assert_eq!(guardado.state, "NEEDS_INFO");
        assert_eq!(guardado.state_before, "DRAFT");
    }

    #[test]
    fn los_ids_siguen_la_serie() {
        let store = base("ids");
        assert_eq!(siguiente_id(&store).expect("no se pudo calcular"), "T-001");
        let ticket = ticket("T-001");
        crear(&store, &ticket, "el contrato", "oas").expect("no se pudo crear");
        assert_eq!(siguiente_id(&store).expect("no se pudo calcular"), "T-002");
    }
}
