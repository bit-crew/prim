//! El roster: las personas, los proyectos y los equipos.
//!
//! Son las escrituras de la identidad de la organización. El Core las
//! aplica: el permiso sale de la sesión —el rol y la identidad de quien
//! llama— y no de lo que pida el cliente.
//!
//! - El roster lo escribe el OAS.
//! - Los miembros de un proyecto, su PO (o el OAS).
//! - Los miembros de un equipo, su líder (o el OAS).
//!
//! Las reglas son las mismas que las de los tickets: quien manda en un
//! grupo es su PO o su líder.

use super::store::{option, print_line, Store};
use super::ticket_store;
use super::tickets::{abrir_contexto, Contexto};

// ---------------------------------------------------------------------------
// Los permisos: quién puede escribir qué.
// ---------------------------------------------------------------------------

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
            if ctx.persona.is_none() {
                return Err("no se sabe quién sos".to_string());
            }
            // La regla del lider vive en el dominio: el roster la usa.
            if ctx.es_lider(equipo) {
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
/// Si el roster no se puede leer, es un error: no se asume que la persona no
/// existe.
async fn persona_existe(store: &Store, id: &str) -> Result<(), String> {
    match ticket_store::persona_por_discord(store, id).await? {
        Some(_) => Ok(()),
        None => Err(format!("no está la persona {id} en el roster")),
    }
}

// ---------------------------------------------------------------------------
// Las escrituras del roster.
// ---------------------------------------------------------------------------

/// Registra a una persona: su id de Discord, su nombre, su rol y su equipo.
///
/// Lo escribe el OAS: la identidad de la organización no se escribe a mano.
pub async fn persona_upsert(
    ctx: &Contexto,
    store: &Store,
    id: &str,
    nombre: &str,
    rol: &str,
    equipo: Option<&str>,
) -> Result<(), String> {
    permiso_roster(ctx)?;
    ticket_store::upsert_persona(store, id, nombre, rol, equipo).await
}

/// Registra un proyecto: su espacio, su PO y sus miembros.
///
/// Los miembros no se pisan: los mantiene `proyecto_miembro`.
pub async fn proyecto_upsert(
    ctx: &Contexto,
    store: &Store,
    id: &str,
    nombre: &str,
    po: Option<&str>,
    canal: Option<&str>,
) -> Result<(), String> {
    permiso_roster(ctx)?;
    // El PO es una persona: si no está en el roster, no lo es.
    if let Some(po) = po {
        persona_existe(store, po).await?;
    }
    ticket_store::upsert_proyecto(store, id, nombre, po, canal).await
}

/// Agrega o saca a una persona de un proyecto.
///
/// Lo hace el OAS o el PO del proyecto: quien no es, no escribe.
pub async fn proyecto_miembro(
    ctx: &Contexto,
    store: &Store,
    proyecto: &str,
    persona: &str,
    quitar: bool,
) -> Result<(), String> {
    permiso_miembros_proyecto(ctx, proyecto)?;
    // Si la persona no existe, no hay nada que agregar.
    persona_existe(store, persona).await?;
    ticket_store::miembro_de_proyecto(store, proyecto, persona, quitar).await
}

/// Registra un equipo: sus miembros y su líder.
///
/// Los miembros no se pisan: los mantiene `equipo_miembro`.
pub async fn equipo_upsert(
    ctx: &Contexto,
    store: &Store,
    id: &str,
    nombre: &str,
    lider: Option<&str>,
) -> Result<(), String> {
    permiso_roster(ctx)?;
    // El líder es una persona: si no está en el roster, no lo es.
    if let Some(lider) = lider {
        persona_existe(store, lider).await?;
    }
    ticket_store::upsert_equipo(store, id, nombre, lider).await
}

/// Agrega o saca a una persona de un equipo.
///
/// Lo hace el OAS o el líder del equipo: quien no es, no escribe.
pub async fn equipo_miembro(
    ctx: &Contexto,
    store: &Store,
    equipo: &str,
    persona: &str,
    quitar: bool,
) -> Result<(), String> {
    permiso_miembros_equipo(ctx, equipo)?;
    persona_existe(store, persona).await?;
    ticket_store::miembro_de_equipo(store, equipo, persona, quitar).await
}

// ---------------------------------------------------------------------------
// El actor: el rol y la identidad de quien llama.
// ---------------------------------------------------------------------------

// El actor y la sesion son los del dominio: `tickets::actor_de` y
// `tickets::abrir_contexto`. Aca no hay otra copia.

// ---------------------------------------------------------------------------
// Los comandos: el roster desde la terminal.
// ---------------------------------------------------------------------------

/// El roster de las personas.
pub async fn command_person(args: &[String]) -> u8 {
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
    let (store, ctx) = match abrir_contexto(args).await {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = persona_upsert(&ctx, &store, &id, &nombre, &rol, equipo.as_deref()).await {
        eprintln!("error: {motivo}");
        return 1;
    }
    print_line(&format!("persona {id}: {nombre} ({rol})"));
    0
}

/// El roster de los proyectos.
pub async fn command_project(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        Some("add") => command_project_add(&args[1..]).await,
        Some("member") => command_project_member(&args[1..]).await,
        _ => {
            eprintln!(
                "error: uso: docs project add --id <proyecto> --name <nombre> [--po <discord_id>] [--channel <canal>] | docs project member --project <p> --person <discord_id> [--remove]"
            );
            2
        }
    }
}

/// Registra un proyecto: su espacio, su PO y sus miembros.
async fn command_project_add(args: &[String]) -> u8 {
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
    let (store, ctx) = match abrir_contexto(args).await {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) =
        proyecto_upsert(&ctx, &store, &id, &nombre, po.as_deref(), canal.as_deref()).await
    {
        eprintln!("error: {motivo}");
        return 1;
    }
    print_line(&format!("proyecto {id}: {nombre}"));
    0
}

/// Agrega o saca a una persona de un proyecto.
async fn command_project_member(args: &[String]) -> u8 {
    let Some(proyecto) = option(args, "--project").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --project (el proyecto)");
        return 2;
    };
    let Some(persona) = option(args, "--person").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --person (el id de Discord de la persona)");
        return 2;
    };
    let quitar = args.iter().any(|a| a == "--remove");
    let (store, ctx) = match abrir_contexto(args).await {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = proyecto_miembro(&ctx, &store, &proyecto, &persona, quitar).await {
        eprintln!("error: {motivo}");
        return 1;
    }
    print_line(&format!(
        "proyecto {proyecto}: {persona} {}",
        if quitar { "sacado" } else { "agregado" }
    ));
    0
}

/// El roster de los equipos.
pub async fn command_team(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        Some("add") => command_team_add(&args[1..]).await,
        Some("member") => command_team_member(&args[1..]).await,
        _ => {
            eprintln!(
                "error: uso: docs team add --id <equipo> --name <nombre> [--lead <discord_id>] | docs team member --team <t> --person <discord_id> [--remove]"
            );
            2
        }
    }
}

/// Registra un equipo: sus miembros y su líder.
async fn command_team_add(args: &[String]) -> u8 {
    let Some(id) = option(args, "--id").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --id (el id del equipo)");
        return 2;
    };
    let Some(nombre) = option(args, "--name").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --name (el nombre del equipo)");
        return 2;
    };
    let lead = option(args, "--lead");
    let (store, ctx) = match abrir_contexto(args).await {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = equipo_upsert(&ctx, &store, &id, &nombre, lead.as_deref()).await {
        eprintln!("error: {motivo}");
        return 1;
    }
    print_line(&format!("equipo {id}: {nombre}"));
    0
}

/// Agrega o saca a una persona de un equipo.
async fn command_team_member(args: &[String]) -> u8 {
    let Some(equipo) = option(args, "--team").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --team (el equipo)");
        return 2;
    };
    let Some(persona) = option(args, "--person").filter(|valor| !valor.is_empty()) else {
        eprintln!("error: falta --person (el id de Discord de la persona)");
        return 2;
    };
    let quitar = args.iter().any(|a| a == "--remove");
    let (store, ctx) = match abrir_contexto(args).await {
        Ok(valores) => valores,
        Err((code, message)) => {
            eprintln!("error: {message}");
            return code;
        }
    };
    if let Err(motivo) = equipo_miembro(&ctx, &store, &equipo, &persona, quitar).await {
        eprintln!("error: {motivo}");
        return 1;
    }
    print_line(&format!(
        "equipo {equipo}: {persona} {}",
        if quitar { "sacado" } else { "agregado" }
    ));
    0
}

// ---------------------------------------------------------------------------
// Las pruebas.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tickets::{actor_de, Actor};
    use std::path::PathBuf;

    /// Una base nueva, con su carpeta: se borra cuando se cae.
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
                "prim-roster-{nombre}-{}",
                crate::domain::store::unique()
            ));
            std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
            let ruta = carpeta.join("docs.db");
            let store = Store::open(&ruta.to_string_lossy()).expect("no se pudo abrir la base");
            store.migrate().await.expect("no se pudo crear el esquema");
            BaseTemporal { store, carpeta }
        }
    }

    impl Drop for BaseTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.carpeta);
        }
    }

    /// El contexto de una sesión.
    async fn contexto(store: &Store, rol: &str, id: Option<&str>) -> Contexto {
        Contexto::nuevo(
            store,
            Actor {
                role: rol.to_string(),
                id: id.map(|id| id.to_string()),
                work_role: None,
            },
        )
        .await
        .expect("contexto")
    }

    #[test]
    fn el_roster_lo_escribe_el_oas() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("permiso").await;
            let ctx = contexto(&base.store, "oas", None).await;
            persona_upsert(&ctx, &base.store, "111", "Ana", "developer", Some("core"))
                .await
                .expect("la persona se escribe");
            // Y la persona está en el roster.
            let personas = crate::domain::tickets::buscar_personas(&base.store, "ana")
                .await
                .expect("busca");
            assert_eq!(personas.len(), 1);
            assert_eq!(personas[0].id, "111");
            // Un agente que no es el OAS no escribe el roster.
            let ctx = contexto(&base.store, "cag", None).await;
            let error = persona_upsert(&ctx, &base.store, "222", "Beto", "developer", None)
                .await
                .expect_err("no se puede");
            assert!(error.contains("el roster lo escribe el OAS"), "{error}");
        })
    }

    #[test]
    fn el_po_escribe_los_miembros_de_su_proyecto() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("po").await;
            let ctx = contexto(&base.store, "oas", None).await;
            persona_upsert(&ctx, &base.store, "111", "Ana", "developer", None)
                .await
                .expect("persona");
            persona_upsert(&ctx, &base.store, "222", "Beto", "developer", None)
                .await
                .expect("persona");
            proyecto_upsert(&ctx, &base.store, "alpha", "Alpha", Some("111"), None)
                .await
                .expect("proyecto");

            // El PO agrega a alguien y lo saca.
            let ctx = contexto(&base.store, "persona", Some("111")).await;
            proyecto_miembro(&ctx, &base.store, "alpha", "222", false)
                .await
                .expect("miembro");
            proyecto_miembro(&ctx, &base.store, "alpha", "222", true)
                .await
                .expect("miembro");
            // Otra persona del proyecto no puede: no es el PO.
            let ctx = contexto(&base.store, "persona", Some("222")).await;
            let error = proyecto_miembro(&ctx, &base.store, "alpha", "111", false)
                .await
                .expect_err("no se puede");
            assert!(error.contains("no sos el PO"), "{error}");
        })
    }

    #[test]
    fn una_persona_que_no_existe_no_se_agrega() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("fantasma").await;
            let ctx = contexto(&base.store, "oas", None).await;
            proyecto_upsert(&ctx, &base.store, "alpha", "Alpha", None, None)
                .await
                .expect("proyecto");
            let error = proyecto_miembro(&ctx, &base.store, "alpha", "999", false)
                .await
                .expect_err("no se puede");
            assert!(error.contains("no está la persona 999"), "{error}");
        })
    }

    #[test]
    fn el_lider_escribe_los_miembros_de_su_equipo() {
        crate::bloquear(async {
            let base = BaseTemporal::nueva("lider").await;
            let ctx = contexto(&base.store, "oas", None).await;
            persona_upsert(&ctx, &base.store, "111", "Ana", "developer", None)
                .await
                .expect("persona");
            persona_upsert(&ctx, &base.store, "222", "Beto", "developer", None)
                .await
                .expect("persona");
            equipo_upsert(&ctx, &base.store, "core", "Core", Some("111"))
                .await
                .expect("equipo");

            let ctx = contexto(&base.store, "persona", Some("111")).await;
            equipo_miembro(&ctx, &base.store, "core", "222", false)
                .await
                .expect("miembro");
            // Otra persona del equipo no puede.
            let ctx = contexto(&base.store, "persona", Some("222")).await;
            let error = equipo_miembro(&ctx, &base.store, "core", "111", true)
                .await
                .expect_err("no se puede");
            assert!(error.contains("no sos el líder"), "{error}");
        })
    }

    #[test]
    fn el_actor_por_defecto_es_el_oas() {
        let actor = actor_de(&[]).expect("actor");
        assert_eq!(actor.role, "oas");
        assert!(actor.id.is_none());
        // Una persona sin identidad: no se sabe de quién es.
        let error =
            actor_de(&["--actor".to_string(), "persona".to_string()]).expect_err("no se puede");
        assert!(error.contains("falta --as"), "{error}");
    }
}
