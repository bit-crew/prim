//! La memoria compartida: el resumen y el contexto comun.
//!
//! La memoria es un servicio del Core (D10): una tabla, cinco operaciones y
//! un ambito que lo deriva de quien llama. No es un daemon ni una extension
//! del runtime: es la parte compartida de la memoria, la que consultan por
//! MCP el OAS y el agente de codigo.
//!
//! - El ambito (`project:<id>` compartido, `agent:<id>` privado) lo decide la
//!   sesion, no el cliente: el Core aplica el filtro, siempre, en su codigo.
//! - La busqueda es de texto completo: FTS5 en el motor embebido y el FTS
//!   nativo de Turso en la nube. Si el motor no tiene el indice, la busqueda
//!   cae a un `LIKE` y lo dice.
//! - Los tipos son un vocabulario cerrado: `decision`, `convencion`,
//!   `historial` y `traspaso`.

use serde_json::{json, Value};
use std::collections::HashMap;

use super::store::{timestamp, Store};
use super::tickets;

/// Los tipos de memoria: el vocabulario es cerrado.
pub const KINDS: &[&str] = &["decision", "convencion", "historial", "traspaso"];

/// El prefijo del id de una memoria: `M-001`.
pub const PREFIJO: &str = "M-";

/// El prefijo del ambito compartido.
pub const PREFIJO_PROYECTO: &str = "project:";

/// El prefijo del ambito privado.
pub const PREFIJO_AGENTE: &str = "agent:";

/// Una memoria: lo que se recuerda.
#[derive(Debug, Clone)]
pub struct Memoria {
    /// El identificador: `M-001`.
    pub id: String,
    /// El ambito: `project:<id>` o `agent:<id>`.
    pub scope: String,
    /// El tipo: `decision`, `convencion`, `historial` o `traspaso`.
    pub kind: String,
    /// El titulo: de que se trata, en una linea.
    pub title: String,
    /// El contenido: el texto completo.
    pub content: String,
    /// Las etiquetas: separadas por comas.
    pub tags: String,
    /// De donde salio: el ticket, la sesion, el agente.
    pub source: String,
    /// Quien la escribio.
    pub author: String,
    /// Cuando se creo.
    pub created_at: String,
    /// Cuando se movio por ultima vez.
    pub updated_at: String,
}

impl Memoria {
    /// La memoria, en JSON: lo que ve el cliente.
    pub fn a_json(&self) -> Value {
        json!({
            "id": self.id,
            "scope": self.scope,
            "kind": self.kind,
            "title": self.title,
            "content": self.content,
            "tags": self.tags,
            "source": self.source,
            "author": self.author,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
        })
    }
}

/// Una memoria nueva: lo que escribe quien recuerda.
#[derive(Debug, Clone, Default)]
pub struct Nueva {
    /// El ambito donde queda.
    pub scope: String,
    /// El tipo.
    pub kind: String,
    /// El titulo.
    pub title: String,
    /// El contenido.
    pub content: String,
    /// Las etiquetas.
    pub tags: String,
    /// De donde salio.
    pub source: String,
    /// Quien la escribe.
    pub author: String,
}

/// La sesion que llama: quien es y donde puede escribir.
#[derive(Debug, Clone)]
pub struct Sesion {
    /// El rol de quien llama: `oas`, `cag` o `persona`.
    pub rol: String,
    /// La identidad estable: el nombre del agente o el id de Discord.
    pub identidad: String,
    /// Los proyectos donde lo compartido es suyo.
    pub proyectos: Vec<String>,
}

impl Sesion {
    /// La sesion de quien llama, segun el actor de la sesion.
    pub fn de_actor(store: &Store, actor: &tickets::Actor) -> Result<Sesion, String> {
        if actor.role == "auto" {
            return Err("el rol «auto» no es una sesión de memoria".to_string());
        }
        if actor.role == "persona" && actor.id.as_deref().unwrap_or_default().is_empty() {
            return Err("la sesión de una persona necesita su identidad".to_string());
        }
        let ctx = tickets::Contexto::nuevo(store, actor.clone())?;
        Ok(Sesion::de_contexto(&ctx))
    }

    /// La sesion, desde el contexto con el roster.
    ///
    /// Los proyectos de la sesion salen del roster: una persona tiene los
    /// proyectos donde esta; un agente tiene los de la organizacion, que es
    /// lo que administra. El ambito privado es siempre el suyo.
    pub fn de_contexto(ctx: &tickets::Contexto) -> Sesion {
        let identidad = match (ctx.actor.role.as_str(), ctx.persona.as_ref()) {
            ("persona", Some(persona)) => persona.id.clone(),
            _ => ctx
                .actor
                .id
                .clone()
                .unwrap_or_else(|| ctx.actor.role.clone()),
        };
        let proyectos = if ctx.actor.role == "persona" {
            ctx.proyectos
                .iter()
                .filter(|proyecto| ctx.en_proyecto(&proyecto.id))
                .map(|proyecto| proyecto.id.clone())
                .collect()
        } else {
            ctx.proyectos
                .iter()
                .map(|proyecto| proyecto.id.clone())
                .collect()
        };
        Sesion {
            rol: ctx.actor.role.clone(),
            identidad,
            proyectos,
        }
    }

    /// El ambito privado de la sesion: `agent:<identidad>`.
    pub fn scope_propio(&self) -> String {
        format!("{PREFIJO_AGENTE}{}", self.identidad)
    }

    /// Los ambitos que la sesion puede usar: el suyo y los de sus proyectos.
    pub fn scopes(&self) -> Vec<String> {
        let mut scopes = vec![self.scope_propio()];
        for proyecto in &self.proyectos {
            scopes.push(format!("{PREFIJO_PROYECTO}{proyecto}"));
        }
        scopes
    }

    /// Si la sesion puede usar ese ambito.
    pub fn permitido(&self, scope: &str) -> bool {
        self.scopes().iter().any(|propio| propio == scope)
    }

    /// El motivo del rechazo: lo que el que llama tiene que entender.
    pub fn motivo(&self, scope: &str) -> String {
        if !es_scope(scope) {
            return format!("el ámbito «{scope}» no es válido: es «project:<id>» o «agent:<id>»");
        }
        if scope.starts_with(PREFIJO_AGENTE) {
            return format!("el ámbito «{scope}» es de otro agente: cada agente solo usa el suyo");
        }
        format!(
            "no perteneces al proyecto «{}»: ese ámbito no es tuyo",
            scope.trim_start_matches(PREFIJO_PROYECTO)
        )
    }
}

/// La memoria nueva, en el ambito de la sesion.
///
/// El ambito lo aplica el dominio: si la sesion no puede usar ese ambito, no
/// se escribe nada y se dice por que.
pub fn recordar(store: &Store, sesion: &Sesion, nueva: &Nueva) -> Result<String, String> {
    if !KINDS.contains(&nueva.kind.as_str()) {
        return Err(format!(
            "tipo desconocido: {} (valores: {})",
            nueva.kind,
            KINDS.join(", ")
        ));
    }
    if !es_scope(&nueva.scope) {
        return Err(format!(
            "el ámbito «{}» no es válido: es «project:<id>» o «agent:<id>»",
            nueva.scope
        ));
    }
    if !sesion.permitido(&nueva.scope) {
        return Err(sesion.motivo(&nueva.scope));
    }
    if nueva.title.trim().is_empty() {
        return Err("el título está vacío".to_string());
    }
    if nueva.content.trim().is_empty() {
        return Err("el contenido está vacío".to_string());
    }
    let id = siguiente_id(store)?;
    let ahora = timestamp();
    let autor = if nueva.author.trim().is_empty() {
        sesion.identidad.clone()
    } else {
        nueva.author.clone()
    };
    store.execute(
        "INSERT INTO memories (id, scope, kind, title, content, tags, source, author, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Value::from(id.clone()),
            Value::from(nueva.scope.clone()),
            Value::from(nueva.kind.clone()),
            Value::from(nueva.title.clone()),
            Value::from(nueva.content.clone()),
            Value::from(nueva.tags.clone()),
            Value::from(nueva.source.clone()),
            Value::from(autor),
            Value::from(ahora.clone()),
            Value::from(ahora),
        ],
    )?;
    sincronizar_indice(store, &id, &nueva.title, &nueva.content, &nueva.tags);
    Ok(id)
}

/// Las memorias que matchean con el texto, y el motor que las trajo.
///
/// El ambito lo aplica el dominio: el filtro va en el codigo, nunca en el
/// texto de la consulta del cliente.
pub fn recuperar(
    store: &Store,
    sesion: &Sesion,
    texto: &str,
    scope: Option<&str>,
    limite: usize,
) -> Result<(Vec<Memoria>, &'static str), String> {
    let scopes = scopes_autorizados(sesion, scope)?;
    let limite = limite.clamp(1, 200);
    buscar(store, texto, &scopes, limite)
}

/// Las memorias del ambito, de la mas nueva a la mas vieja.
pub fn listar(
    store: &Store,
    sesion: &Sesion,
    scope: Option<&str>,
    limite: usize,
) -> Result<Vec<Memoria>, String> {
    let scopes = scopes_autorizados(sesion, scope)?;
    let limite = limite.clamp(1, 200);
    let (placeholders, mut params) = in_clause(&scopes);
    let sql = format!(
        "SELECT id, scope, kind, title, content, tags, source, author, created_at, updated_at FROM memories WHERE scope IN ({placeholders}) ORDER BY updated_at DESC, id DESC LIMIT ?"
    );
    params.push(Value::from(limite as i64));
    let rows = store.query(&sql, &params)?;
    Ok(rows
        .iter()
        .map(|fila| memoria_de(fila))
        .filter(|memoria| scopes.contains(&memoria.scope))
        .collect())
}

/// Sube una memoria al ambito compartido.
///
/// La promocion es explicita: la memoria cambia de ambito, no se copia, y su
/// id no cambia. El destino es el compartido del proyecto: lo privado no es
/// un destino.
pub fn publicar(
    store: &Store,
    sesion: &Sesion,
    id: &str,
    scope_destino: &str,
) -> Result<String, String> {
    let memoria = obtener(store, id)?;
    if !sesion.permitido(&memoria.scope) {
        return Err(sesion.motivo(&memoria.scope));
    }
    if !scope_destino.starts_with(PREFIJO_PROYECTO) {
        return Err(format!(
            "publicar es para la compartida: el destino es «project:<id>», no «{scope_destino}»"
        ));
    }
    if !es_scope(scope_destino) {
        return Err(format!(
            "el ámbito «{scope_destino}» no es válido: es «project:<id>» o «agent:<id>»"
        ));
    }
    if !sesion.permitido(scope_destino) {
        return Err(sesion.motivo(scope_destino));
    }
    if memoria.scope == scope_destino {
        return Err(format!(
            "la memoria {id} ya es compartida: está en «{scope_destino}»"
        ));
    }
    store.execute(
        "UPDATE memories SET scope = ?, updated_at = ? WHERE id = ?",
        &[
            Value::from(scope_destino),
            Value::from(timestamp()),
            Value::from(id),
        ],
    )?;
    Ok(id.to_string())
}

/// Olvida una memoria.
///
/// Se olvida lo propio y lo que se escribio; lo demas es del OAS.
pub fn olvidar(store: &Store, sesion: &Sesion, id: &str) -> Result<(), String> {
    let memoria = obtener(store, id)?;
    if !sesion.permitido(&memoria.scope) {
        return Err(sesion.motivo(&memoria.scope));
    }
    let propia = memoria.scope == sesion.scope_propio();
    let autor = !memoria.author.is_empty() && memoria.author == sesion.identidad;
    if !(propia || autor || sesion.rol == "oas") {
        return Err(format!("la memoria {id} no es tuya: no la podés olvidar"));
    }
    store.execute("DELETE FROM memories WHERE id = ?", &[Value::from(id)])?;
    quitar_del_indice(store, id);
    Ok(())
}

// ---------------------------------------------------------------------------
// La busqueda: el indice del motor, o el LIKE de reserva.
// ---------------------------------------------------------------------------

/// La busqueda de texto completo, con el filtro de ambito del dominio.
///
/// El motor decide: FTS5 en el embebido, el FTS nativo de Turso en la nube.
/// Si el motor no tiene el indice, o no lo puede usar, la busqueda cae a un
/// `LIKE` y lo dice en el motor que devuelve.
fn buscar(
    store: &Store,
    texto: &str,
    scopes: &[String],
    limite: usize,
) -> Result<(Vec<Memoria>, &'static str), String> {
    let consulta = consulta_fts(texto);
    if consulta.is_empty() {
        return Ok((Vec::new(), "like"));
    }
    match indexar(store) {
        Ok(motor) => match candidatos(store, motor, &consulta, limite) {
            Ok(ids) => {
                let memorias = cargar(store, &ids, scopes)?;
                Ok((memorias.into_iter().take(limite).collect(), motor))
            }
            Err(_) => Ok((buscar_con_like(store, texto, scopes, limite)?, "like")),
        },
        Err(_) => Ok((buscar_con_like(store, texto, scopes, limite)?, "like")),
    }
}

/// Los ids que matchean con la consulta, en el orden del indice.
///
/// El indice no trae el ambito: el filtro va en el codigo, en `cargar`. Por
/// eso se piden mas candidatos: los que no son del ambito se descartan
/// despues.
fn candidatos(
    store: &Store,
    motor: &str,
    consulta: &str,
    limite: usize,
) -> Result<Vec<String>, String> {
    let sql = match motor {
        "fts5" => {
            "SELECT id FROM memories_fts WHERE memories_fts MATCH ? ORDER BY memories_fts.rank LIMIT ?"
        }
        _ => {
            "SELECT id FROM memories_fts WHERE fts_match(memories_fts, 'title content tags', ?) ORDER BY fts_score(memories_fts) DESC LIMIT ?"
        }
    };
    let filas = store.query(
        sql,
        &[
            Value::from(consulta),
            Value::from((limite * 4).max(50) as i64),
        ],
    )?;
    Ok(ids_de(&filas))
}

/// Las memorias de los ids, en el orden de los ids y del ambito.
///
/// El ambito se verifica aca: el filtro es del Core, no del cliente.
fn cargar(store: &Store, ids: &[String], scopes: &[String]) -> Result<Vec<Memoria>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let (placeholders, params) = in_clause(ids);
    let sql = format!(
        "SELECT id, scope, kind, title, content, tags, source, author, created_at, updated_at FROM memories WHERE id IN ({placeholders})"
    );
    let filas = store.query(&sql, &params)?;
    let mut por_id: HashMap<String, Memoria> = HashMap::new();
    for fila in &filas {
        let memoria = memoria_de(fila);
        por_id.insert(memoria.id.clone(), memoria);
    }
    Ok(ids
        .iter()
        .filter_map(|id| por_id.get(id))
        .filter(|memoria| scopes.contains(&memoria.scope))
        .cloned()
        .collect())
}

/// La busqueda de reserva: un `LIKE` sobre el titulo, el contenido y las
/// etiquetas. No necesita indice: funciona en cualquier motor.
fn buscar_con_like(
    store: &Store,
    texto: &str,
    scopes: &[String],
    limite: usize,
) -> Result<Vec<Memoria>, String> {
    let (placeholders, mut params) = in_clause(scopes);
    let patron = patron_de(texto);
    let sql = format!(
        "SELECT id FROM memories WHERE scope IN ({placeholders}) AND (title LIKE ? ESCAPE '\\' OR content LIKE ? ESCAPE '\\' OR tags LIKE ? ESCAPE '\\') ORDER BY updated_at DESC, id DESC LIMIT ?"
    );
    params.push(Value::from(patron.clone()));
    params.push(Value::from(patron.clone()));
    params.push(Value::from(patron));
    params.push(Value::from(limite as i64));
    let filas = store.query(&sql, &params)?;
    let ids = ids_de(&filas);
    cargar(store, &ids, scopes)
}

/// El indice de texto completo del motor, listo para buscar.
///
/// En SQLite es FTS5: una tabla con el id, el titulo, el contenido y las
/// etiquetas. En Turso es el FTS nativo, con la misma forma. El indice se
/// crea y se puebla desde la base: asi no queda ninguna memoria afuera.
fn indexar(store: &Store) -> Result<&'static str, String> {
    match store {
        Store::Sqlite(_) => indexar_sqlite(store),
        Store::Turso { .. } => indexar_turso(store),
    }
}

/// El indice FTS5 de SQLite.
fn indexar_sqlite(store: &Store) -> Result<&'static str, String> {
    if !existe_indice(store)? {
        store.execute(
            "CREATE VIRTUAL TABLE memories_fts USING fts5(id UNINDEXED, title, content, tags)",
            &[],
        )?;
        poblar_indice(store)?;
    }
    Ok("fts5")
}

/// El indice nativo de Turso: se crea y se puebla desde la base.
fn indexar_turso(store: &Store) -> Result<&'static str, String> {
    if !existe_indice(store)? {
        store.execute(
            "CREATE VIRTUAL TABLE memories_fts USING fts(id, title, content, tags)",
            &[],
        )?;
        poblar_indice(store)?;
    }
    Ok("turso")
}

/// Pone todas las memorias de la base en el indice.
fn poblar_indice(store: &Store) -> Result<(), String> {
    let filas = store.query("SELECT id, title, content, tags FROM memories", &[])?;
    for fila in &filas {
        insertar_en_indice(
            store,
            &texto_de(fila, 0),
            &texto_de(fila, 1),
            &texto_de(fila, 2),
            &texto_de(fila, 3),
        )?;
    }
    Ok(())
}

/// El indice al dia con la base.
///
/// El FTS de SQLite se actualiza fila por fila. El de Turso no: se rehace
/// entero, que es lo que garantiza que el indice y la base digan lo mismo.
fn sincronizar_indice(store: &Store, id: &str, titulo: &str, contenido: &str, tags: &str) {
    match store {
        Store::Sqlite(_) => {
            // Si el indice no existe, se crea y se puebla desde la base: la
            // memoria nueva ya entra en el.
            match indexar(store) {
                Ok(_) => {}
                Err(error) => {
                    eprintln!("aviso: no se pudo crear el índice de la memoria: {error}");
                    tirar_indice(store);
                    return;
                }
            }
            if let Err(error) = insertar_en_indice(store, id, titulo, contenido, tags) {
                eprintln!("aviso: no se pudo actualizar el índice de la memoria: {error}");
                // Un indice que no se puede actualizar no sirve: se tira y la
                // proxima busqueda lo rehace desde la base.
                tirar_indice(store);
            }
        }
        Store::Turso { .. } => {
            if let Err(error) = rehacer_indice(store) {
                eprintln!("aviso: no se pudo rehacer el índice de la memoria: {error}");
                tirar_indice(store);
            }
        }
    }
}

/// Saca una memoria del indice.
fn quitar_del_indice(store: &Store, id: &str) {
    match store {
        Store::Sqlite(_) => {
            if let Err(error) = store.execute(
                "DELETE FROM memories_fts WHERE rowid = ?",
                &[Value::from(rowid_de(id))],
            ) {
                eprintln!("aviso: no se pudo actualizar el índice de la memoria: {error}");
                tirar_indice(store);
            }
        }
        Store::Turso { .. } => {
            if let Err(error) = rehacer_indice(store) {
                eprintln!("aviso: no se pudo rehacer el índice de la memoria: {error}");
                tirar_indice(store);
            }
        }
    }
}

/// Rehace el indice de Turso: se tira y se puebla desde la base.
fn rehacer_indice(store: &Store) -> Result<(), String> {
    store.execute("DROP TABLE IF EXISTS memories_fts", &[])?;
    store.execute(
        "CREATE VIRTUAL TABLE memories_fts USING fts(id, title, content, tags)",
        &[],
    )?;
    poblar_indice(store)
}

/// Tira el indice: la proxima busqueda lo rehace desde la base.
fn tirar_indice(store: &Store) {
    let _ = store.execute("DROP TABLE IF EXISTS memories_fts", &[]);
}

/// Inserta una memoria en el indice.
fn insertar_en_indice(
    store: &Store,
    id: &str,
    titulo: &str,
    contenido: &str,
    tags: &str,
) -> Result<(), String> {
    match store {
        Store::Sqlite(_) => store.execute(
            "INSERT INTO memories_fts (rowid, id, title, content, tags) VALUES (?, ?, ?, ?, ?)",
            &[
                Value::from(rowid_de(id)),
                Value::from(id),
                Value::from(titulo),
                Value::from(contenido),
                Value::from(tags),
            ],
        ),
        Store::Turso { .. } => store.execute(
            "INSERT INTO memories_fts (id, title, content, tags) VALUES (?, ?, ?, ?)",
            &[
                Value::from(id),
                Value::from(titulo),
                Value::from(contenido),
                Value::from(tags),
            ],
        ),
    }
}

/// Si el indice existe en la base.
fn existe_indice(store: &Store) -> Result<bool, String> {
    let filas = store.query(
        "SELECT COUNT(*) FROM sqlite_master WHERE name = 'memories_fts'",
        &[],
    )?;
    Ok(filas
        .first()
        .and_then(|fila| fila[0].as_i64())
        .unwrap_or_default()
        > 0)
}

/// El numero del id: el `M-001` es el 1. Es el rowid del indice.
fn rowid_de(id: &str) -> i64 {
    id.strip_prefix(PREFIJO)
        .and_then(|numero| numero.parse::<i64>().ok())
        .unwrap_or_default()
}

/// La consulta del indice: cada palabra entre comillas, unida con AND.
///
/// Las comillas sacan del medio la sintaxis del indice: lo que escribe el
/// cliente se busca, no se ejecuta.
fn consulta_fts(texto: &str) -> String {
    texto
        .split_whitespace()
        .map(|token| {
            token
                .chars()
                .filter(|caracter| caracter.is_alphanumeric() || *caracter == '_')
                .collect::<String>()
        })
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{token}\""))
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// El patron del `LIKE`: el texto en el medio, con los comodines escapados.
fn patron_de(texto: &str) -> String {
    let escapado = texto
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escapado}%")
}

// ---------------------------------------------------------------------------
// Los helpers.
// ---------------------------------------------------------------------------

/// Los ambitos que la sesion puede usar.
///
/// Con ambito: solo ese, y tiene que ser suyo. Sin ambito: todos los que
/// puede usar.
fn scopes_autorizados(sesion: &Sesion, scope: Option<&str>) -> Result<Vec<String>, String> {
    match scope {
        Some(scope) => {
            if !sesion.permitido(scope) {
                return Err(sesion.motivo(scope));
            }
            Ok(vec![scope.to_string()])
        }
        None => Ok(sesion.scopes()),
    }
}

/// El siguiente id de memoria: `M-001`, `M-002`, ...
fn siguiente_id(store: &Store) -> Result<String, String> {
    let filas = store.query("SELECT id FROM memories", &[])?;
    let mayor = filas
        .iter()
        .filter_map(|fila| fila[0].as_str())
        .filter_map(|id| id.strip_prefix(PREFIJO))
        .filter_map(|numero| numero.parse::<i64>().ok())
        .max()
        .unwrap_or(0);
    Ok(format!("{PREFIJO}{:03}", mayor + 1))
}

/// Una memoria por su id.
fn obtener(store: &Store, id: &str) -> Result<Memoria, String> {
    let filas = store.query(
        "SELECT id, scope, kind, title, content, tags, source, author, created_at, updated_at FROM memories WHERE id = ?",
        &[Value::from(id)],
    )?;
    filas
        .first()
        .map(|fila| memoria_de(fila))
        .ok_or_else(|| format!("no está la memoria {id}"))
}

/// La memoria de una fila.
fn memoria_de(fila: &[Value]) -> Memoria {
    Memoria {
        id: texto_de(fila, 0),
        scope: texto_de(fila, 1),
        kind: texto_de(fila, 2),
        title: texto_de(fila, 3),
        content: texto_de(fila, 4),
        tags: texto_de(fila, 5),
        source: texto_de(fila, 6),
        author: texto_de(fila, 7),
        created_at: texto_de(fila, 8),
        updated_at: texto_de(fila, 9),
    }
}

/// El texto de una celda.
fn texto_de(fila: &[Value], indice: usize) -> String {
    fila.get(indice)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Los ids de una lista de filas.
fn ids_de(filas: &[Vec<Value>]) -> Vec<String> {
    filas
        .iter()
        .filter_map(|fila| fila[0].as_str().map(str::to_string))
        .collect()
}

/// Los placeholders y los parametros de un `IN (...)`.
fn in_clause(valores: &[String]) -> (String, Vec<Value>) {
    let placeholders = valores.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
    let params = valores.iter().map(|v| Value::from(v.clone())).collect();
    (placeholders, params)
}

/// Si el ambito tiene la forma del ambito.
fn es_scope(scope: &str) -> bool {
    for prefijo in [PREFIJO_PROYECTO, PREFIJO_AGENTE] {
        if let Some(rest) = scope.strip_prefix(prefijo) {
            return !rest.trim().is_empty();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ticket_store;
    use std::path::PathBuf;

    /// Una base de prueba, en una carpeta temporal que se borra al caerse.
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
                "prim-memoria-{nombre}-{}",
                crate::domain::store::unique()
            ));
            std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
            let ruta = carpeta.join("memoria.db");
            let store = Store::open(&ruta.to_string_lossy()).expect("no se pudo abrir la base");
            store.migrate().expect("no se pudo crear el esquema");
            BaseTemporal { store, carpeta }
        }
    }

    impl Drop for BaseTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.carpeta);
        }
    }

    /// La sesion de un agente.
    fn agente(store: &Store, rol: &str) -> Sesion {
        Sesion::de_actor(
            store,
            &tickets::Actor {
                role: rol.to_string(),
                id: None,
                work_role: None,
            },
        )
        .expect("sesión")
    }

    /// La sesion de una persona, con su roster.
    fn persona(store: &Store, id: &str) -> Sesion {
        Sesion::de_actor(
            store,
            &tickets::Actor {
                role: "persona".to_string(),
                id: Some(id.to_string()),
                work_role: None,
            },
        )
        .expect("sesión")
    }

    /// Una memoria nueva, del titulo y del contenido.
    fn nueva(scope: &str, kind: &str, titulo: &str, contenido: &str) -> Nueva {
        Nueva {
            scope: scope.to_string(),
            kind: kind.to_string(),
            title: titulo.to_string(),
            content: contenido.to_string(),
            tags: String::new(),
            source: String::new(),
            author: String::new(),
        }
    }

    /// Un roster minimo: la persona 111 es del proyecto alpha.
    fn roster(store: &Store) {
        ticket_store::upsert_persona(store, "111", "Ana", "developer", Some("core"))
            .expect("persona");
        ticket_store::upsert_proyecto(store, "alpha", "Alpha", Some("111"), None)
            .expect("proyecto");
        ticket_store::miembro_de_proyecto(store, "alpha", "111", false).expect("miembro");
        ticket_store::upsert_proyecto(store, "beta", "Beta", Some("222"), None).expect("proyecto");
        ticket_store::miembro_de_proyecto(store, "beta", "222", false).expect("miembro");
    }

    #[test]
    fn recordar_devuelve_el_id_y_guarda_la_memoria() {
        let base = BaseTemporal::nueva("recordar");
        let sesion = agente(&base.store, "oas");
        let id = recordar(
            &base.store,
            &sesion,
            &nueva(
                "agent:oas",
                "decision",
                "Se decide usar Turso",
                "La memoria compartida vive en Turso, en el Core.",
            ),
        )
        .expect("recuerda");
        assert_eq!(id, "M-001");
        let (memorias, _) = recuperar(&base.store, &sesion, "Turso", None, 10).expect("recupera");
        assert_eq!(memorias.len(), 1);
        assert_eq!(memorias[0].kind, "decision");
        assert_eq!(memorias[0].scope, "agent:oas");
    }

    #[test]
    fn el_id_de_la_memoria_es_correlativo() {
        let base = BaseTemporal::nueva("ids");
        let sesion = agente(&base.store, "oas");
        let primero = recordar(
            &base.store,
            &sesion,
            &nueva("agent:oas", "decision", "Uno", "El primero."),
        )
        .expect("recuerda");
        let segundo = recordar(
            &base.store,
            &sesion,
            &nueva("agent:oas", "decision", "Dos", "El segundo."),
        )
        .expect("recuerda");
        assert_eq!(primero, "M-001");
        assert_eq!(segundo, "M-002");
    }

    #[test]
    fn una_persona_sin_identidad_no_tiene_sesion() {
        let base = BaseTemporal::nueva("persona-sin-identidad");
        let error = Sesion::de_actor(
            &base.store,
            &tickets::Actor {
                role: "persona".to_string(),
                id: None,
                work_role: None,
            },
        )
        .expect_err("debería fallar");
        assert!(error.contains("identidad"), "{error}");
    }

    #[test]
    fn el_tipo_es_un_vocabulario_cerrado() {
        let base = BaseTemporal::nueva("tipo");
        let sesion = agente(&base.store, "oas");
        let error = recordar(
            &base.store,
            &sesion,
            &nueva("agent:oas", "inventado", "Uno", "El primero."),
        )
        .expect_err("el tipo deberia estar rejected");
        assert!(error.contains("inventado"), "{error}");
    }

    #[test]
    fn nadie_escribe_en_el_ambito_de_otro_agente() {
        let base = BaseTemporal::nueva("agente");
        let oas = agente(&base.store, "oas");
        let error = recordar(
            &base.store,
            &oas,
            &nueva("agent:cag", "decision", "Uno", "El primero."),
        )
        .expect_err("el ambito deberia estar rechazado");
        assert!(error.contains("agent:cag"), "{error}");
    }

    #[test]
    fn una_persona_no_escribe_en_el_proyecto_de_otro() {
        let base = BaseTemporal::nueva("proyecto");
        roster(&base.store);
        let ana = persona(&base.store, "111");
        let error = recordar(
            &base.store,
            &ana,
            &nueva("project:beta", "decision", "Uno", "El primero."),
        )
        .expect_err("el ambito deberia estar rechazado");
        assert!(error.contains("beta"), "{error}");
        // En su propio proyecto, si.
        recordar(
            &base.store,
            &ana,
            &nueva("project:alpha", "decision", "Uno", "El primero."),
        )
        .expect("recuerda");
    }

    #[test]
    fn la_busqueda_respeta_el_ambito() {
        let base = BaseTemporal::nueva("busqueda");
        let oas = agente(&base.store, "oas");
        // Una memoria de otro agente, escrita por la puerta de atrás.
        base.store
            .execute(
                "INSERT INTO memories (id, scope, kind, title, content, tags, source, author, created_at, updated_at) VALUES ('M-999', 'agent:cag', 'decision', 'Decisión de otro', 'Turso en la nube', '', '', 'cag', '2026-12-17T00:00:00.000Z', '2026-12-17T00:00:00.000Z')",
                &[],
            )
            .expect("inserción");
        let (memorias, _) = recuperar(&base.store, &oas, "Turso", None, 10).expect("recupera");
        assert!(memorias.is_empty(), "{memorias:?}");
        // Con su ambito, la ve.
        let error = recuperar(&base.store, &oas, "Turso", Some("agent:cag"), 10)
            .expect_err("el ambito deberia estar rechazado");
        assert!(error.contains("agent:cag"), "{error}");
    }

    #[test]
    fn la_busqueda_cae_a_like_sin_indice() {
        let base = BaseTemporal::nueva("like");
        let oas = agente(&base.store, "oas");
        recordar(
            &base.store,
            &oas,
            &nueva(
                "agent:oas",
                "decision",
                "Turso",
                "La memoria vive en Turso.",
            ),
        )
        .expect("recuerda");
        // El motor no tiene un indice usable: la busqueda tiene que caer al
        // LIKE y seguir funcionando.
        base.store
            .execute("DROP TABLE IF EXISTS memories_fts", &[])
            .expect("drop");
        base.store
            .execute("CREATE TABLE memories_fts (x TEXT)", &[])
            .expect("tabla rota");
        let (memorias, motor) = recuperar(&base.store, &oas, "Turso", None, 10).expect("recupera");
        assert_eq!(motor, "like");
        assert_eq!(memorias.len(), 1);
    }

    #[test]
    fn listar_solo_devuelve_lo_autorizado() {
        let base = BaseTemporal::nueva("listar");
        roster(&base.store);
        let ana = persona(&base.store, "111");
        recordar(
            &base.store,
            &ana,
            &nueva("project:alpha", "decision", "De Ana", "Lo de Ana."),
        )
        .expect("recuerda");
        base.store
            .execute(
                "INSERT INTO memories (id, scope, kind, title, content, tags, source, author, created_at, updated_at) VALUES ('M-900', 'project:beta', 'decision', 'De otro', 'Lo de otro.', '', '', '222', '2026-12-17T00:00:00.000Z', '2026-12-17T00:00:00.000Z')",
                &[],
            )
            .expect("inserción");
        let listado = listar(&base.store, &ana, None, 10).expect("lista");
        assert_eq!(listado.len(), 1);
        assert_eq!(listado[0].scope, "project:alpha");
    }

    #[test]
    fn publicar_sube_la_memoria_al_proyecto() {
        let base = BaseTemporal::nueva("publicar");
        roster(&base.store);
        let oas = agente(&base.store, "oas");
        let id = recordar(
            &base.store,
            &oas,
            &nueva(
                "agent:oas",
                "decision",
                "Turso",
                "La memoria vive en Turso.",
            ),
        )
        .expect("recuerda");
        let id_publicado = publicar(&base.store, &oas, &id, "project:alpha").expect("publica");
        assert_eq!(id_publicado, id);
        let (memorias, _) =
            recuperar(&base.store, &oas, "Turso", Some("project:alpha"), 10).expect("recupera");
        assert_eq!(memorias.len(), 1);
        assert_eq!(memorias[0].scope, "project:alpha");
    }

    #[test]
    fn publicar_una_memoria_ya_compartida_falla() {
        let base = BaseTemporal::nueva("publicar-ya");
        roster(&base.store);
        let oas = agente(&base.store, "oas");
        let id = recordar(
            &base.store,
            &oas,
            &nueva(
                "agent:oas",
                "decision",
                "Turso",
                "La memoria vive en Turso.",
            ),
        )
        .expect("recuerda");
        publicar(&base.store, &oas, &id, "project:alpha").expect("publica");
        let error = publicar(&base.store, &oas, &id, "project:alpha")
            .expect_err("publicar dos veces deberia fallar");
        assert!(error.contains("compartida"), "{error}");
    }

    #[test]
    fn publicar_a_un_ambito_ajeno_falla() {
        let base = BaseTemporal::nueva("publicar-ajeno");
        roster(&base.store);
        let ana = persona(&base.store, "111");
        let id = recordar(
            &base.store,
            &ana,
            &nueva(
                "agent:111",
                "decision",
                "Turso",
                "La memoria vive en Turso.",
            ),
        )
        .expect("recuerda");
        let error = publicar(&base.store, &ana, &id, "project:beta")
            .expect_err("publicar fuera deberia fallar");
        assert!(error.contains("beta"), "{error}");
    }

    #[test]
    fn olvidar_saca_la_memoria_de_la_base() {
        let base = BaseTemporal::nueva("olvidar");
        let oas = agente(&base.store, "oas");
        let id = recordar(
            &base.store,
            &oas,
            &nueva(
                "agent:oas",
                "decision",
                "Turso",
                "La memoria vive en Turso.",
            ),
        )
        .expect("recuerda");
        olvidar(&base.store, &oas, &id).expect("olvida");
        let (memorias, _) = recuperar(&base.store, &oas, "Turso", None, 10).expect("recupera");
        assert!(memorias.is_empty(), "{memorias:?}");
        let listado = listar(&base.store, &oas, None, 10).expect("lista");
        assert!(listado.is_empty());
    }

    #[test]
    fn una_memoria_que_no_existe_no_se_puede_olvidar() {
        let base = BaseTemporal::nueva("olvidar-no-existe");
        let oas = agente(&base.store, "oas");
        let error = olvidar(&base.store, &oas, "M-999").expect_err("deberia fallar");
        assert!(error.contains("M-999"), "{error}");
    }
}
