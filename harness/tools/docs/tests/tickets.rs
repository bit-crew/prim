//! El flujo del ticket por el binario: la misma escalera que usa un agente.
//!
//! Cada test corre el binario de verdad contra una base temporal, así que
//! cubre el contrato de salida: código 0 cuando todo bien, código 1 con una
//! línea `error: ` por problema.
//!
//! El ticket vive en el modelo del core: una entidad y una cadena de
//! eventos. Los tests lo comprueban contra la base, no contra la pantalla.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Un instante, para que cada test tenga su base.
fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

/// La base temporal de un test.
fn base(nombre: &str) -> PathBuf {
    let carpeta = std::env::temp_dir().join(format!("docs-cli-{nombre}-{}", unique()));
    std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
    carpeta.join("docs.db")
}

/// Corre el binario y devuelve el código, la salida y el error.
fn correr(dsn: &Path, args: &[&str]) -> (i32, String, String) {
    let salida = Command::new(env!("CARGO_BIN_EXE_docs"))
        .env("PRIM_DOCS_DSN", dsn)
        .env("HOME", dsn.parent().expect("la base no tiene carpeta"))
        .args(args)
        .output()
        .expect("no se pudo correr el binario");
    (
        salida.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&salida.stdout).to_string(),
        String::from_utf8_lossy(&salida.stderr).to_string(),
    )
}

/// El contrato de un ticket, en un archivo.
fn contrato(carpeta: &Path) -> PathBuf {
    let ruta = carpeta.join("contrato.md");
    std::fs::write(
        &ruta,
        "# Agregar el comando de tickets\n\nCriterio: el comando existe.\n",
    )
    .expect("no se pudo escribir el contrato");
    ruta
}

/// Crea un ticket y devuelve su id y su hash.
fn crear(dsn: &Path, carpeta: &Path) -> (String, String) {
    let (id, hash) = crear_ticket(dsn, carpeta, "Agregar el comando de tickets");
    assert_eq!(id, "T-001", "el primer ticket es T-001");
    (id, hash)
}

/// Crea un ticket con su título y devuelve su id y su hash.
fn crear_ticket(dsn: &Path, carpeta: &Path, titulo: &str) -> (String, String) {
    let ruta = contrato(carpeta);
    let (codigo, salida, error) = correr(
        dsn,
        &[
            "ticket",
            "create",
            "--file",
            ruta.to_str().expect("ruta invalida"),
            "--title",
            titulo,
            "--kind",
            "codigo",
            "--executor",
            "cag",
            "--project",
            "alpha",
            "--role",
            "developer",
            "--risk",
            "medio",
        ],
    );
    assert_eq!(codigo, 0, "no se pudo crear el ticket: {error}");
    let linea = salida.trim().to_string();
    let id = linea
        .split_whitespace()
        .next()
        .expect("sin id")
        .trim_end_matches(':')
        .to_string();
    let hash = linea
        .split_whitespace()
        .last()
        .expect("sin hash")
        .to_string();
    (id, hash)
}

/// Siembra el roster: la persona, su rol y el proyecto donde está.
///
/// El roster vive en las dimensiones del core; sin él, la persona no existe
/// para el runtime y no hay permiso que aplicar. `miembro` dice si la
/// persona está en el proyecto: hay quien tiene la entidad y no está.
fn roster(dsn: &Path, persona: &str, rol: &str, proyecto: &str, po: bool, miembro: bool) {
    let script = r#"
import json, sqlite3, sys
db = sqlite3.connect(sys.argv[1])
miembros = [sys.argv[2]] if sys.argv[6] == "1" else []
db.execute(
    "INSERT OR REPLACE INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?,?,?,?,?)",
    ("worker:" + sys.argv[2], "worker", sys.argv[2],
     json.dumps({"discord_id": sys.argv[2], "role": sys.argv[3], "team": "core"}),
     "2026-12-17T00:00:00.000Z"),
)
db.execute(
    "INSERT OR REPLACE INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?,?,?,?,?)",
    ("project:" + sys.argv[4], "project", sys.argv[4],
     json.dumps({"discord_channel_id": "c1", "po": sys.argv[5], "members": miembros}),
     "2026-12-17T00:00:00.000Z"),
)
db.commit()
"#;
    let salida = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(dsn)
        .arg(persona)
        .arg(rol)
        .arg(proyecto)
        .arg(if po { persona } else { "" })
        .arg(if miembro { "1" } else { "0" })
        .output()
        .expect("no se pudo correr python3");
    assert!(
        salida.status.success(),
        "no se pudo sembrar el roster: {}",
        String::from_utf8_lossy(&salida.stderr)
    );
}

/// Siembra un equipo: su líder y sus miembros.
fn equipo(dsn: &Path, id: &str, lead: &str, miembros: &[&str]) {
    let script = r#"
import json, sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute(
    "INSERT OR REPLACE INTO entities (entity_id, kind, name, feature_json, created_ts) VALUES (?,?,?,?,?)",
    ("team:" + sys.argv[2], "team", sys.argv[2],
     json.dumps({"lead": sys.argv[3], "members": sys.argv[4:]}),
     "2026-12-17T00:00:00.000Z"),
)
db.commit()
"#;
    let mut comando = Command::new("python3");
    comando.arg("-c").arg(script).arg(dsn).arg(id).arg(lead);
    for miembro in miembros {
        comando.arg(miembro);
    }
    let salida = comando.output().expect("no se pudo correr python3");
    assert!(
        salida.status.success(),
        "no se pudo sembrar el equipo: {}",
        String::from_utf8_lossy(&salida.stderr)
    );
}

/// Consulta la base y devuelve lo que sale.
fn consultar(dsn: &Path, sql: &str) -> String {
    let script = r#"
import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
for fila in db.execute(sys.argv[2]):
    print(" | ".join("" if v is None else str(v) for v in fila))
"#;
    let salida = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(dsn)
        .arg(sql)
        .output()
        .expect("no se pudo correr python3");
    assert!(
        salida.status.success(),
        "no se pudo consultar la base: {}",
        String::from_utf8_lossy(&salida.stderr)
    );
    String::from_utf8_lossy(&salida.stdout).to_string()
}

#[test]
fn el_ticket_nace_draft_y_el_codigo_lo_aprueba_una_persona() {
    let dsn = base("nace");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    roster(&dsn, "111", "developer", "alpha", true, true);

    let (codigo, salida, error) = correr(&dsn, &["tickets"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(
        salida.contains("DRAFT"),
        "el ticket no nació en DRAFT: {salida}"
    );

    // El OAS no aprueba código: lo aprueba una persona.
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "APPROVED", "--actor", "oas"],
    );
    assert_eq!(codigo, 1);
    assert!(error.contains("error: "), "{error}");

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "APPROVED",
            "--actor",
            "persona",
            "--as",
            "111",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    // De APPROVED a READY lo pasa el OAS.
    let (codigo, _, _) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "READY",
            "--actor",
            "persona",
            "--as",
            "111",
        ],
    );
    assert_eq!(codigo, 1, "solo el OAS pasa a READY");
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "READY", "--actor", "oas"],
    );
    assert_eq!(codigo, 0, "{error}");

    // De READY lo toma su ejecutor, no el OAS.
    let (codigo, _, _) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "oas",
        ],
    );
    assert_eq!(codigo, 1, "el OAS no toma el ticket de otro");
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
}

#[test]
fn dos_personas_no_toman_el_mismo_ticket() {
    let dsn = base("atomicidad");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    roster(&dsn, "111", "developer", "alpha", true, true);
    for (estado, actor) in [("APPROVED", "persona"), ("READY", "oas")] {
        let (codigo, _, error) = if actor == "persona" {
            correr(
                &dsn,
                &[
                    "ticket",
                    &id,
                    "--transition",
                    estado,
                    "--actor",
                    actor,
                    "--as",
                    "111",
                ],
            )
        } else {
            correr(
                &dsn,
                &["ticket", &id, "--transition", estado, "--actor", actor],
            )
        };
        assert_eq!(codigo, 0, "{estado}: {error}");
    }

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    // El segundo intento falla: el motor ya tiene la guarda.
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 1, "el ticket ya estaba tomado");
    assert!(error.contains("error: "), "{error}");

    // Y en el log hay un solo evento de toma.
    let eventos = consultar(
        &dsn,
        "SELECT kind FROM events WHERE entity = 'ticket:T-001' AND kind = 'ticket_taken'",
    );
    assert_eq!(eventos.lines().count(), 1, "{eventos}");
}

#[test]
fn una_guarda_vieja_no_bloquea_el_take() {
    let dsn = base("guarda-vieja-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    roster(&dsn, "111", "developer", "alpha", true, true);

    for (estado, actor) in [("APPROVED", "persona"), ("READY", "oas")] {
        let (codigo, _, error) = if actor == "persona" {
            correr(
                &dsn,
                &[
                    "ticket",
                    &id,
                    "--transition",
                    estado,
                    "--actor",
                    actor,
                    "--as",
                    "111",
                ],
            )
        } else {
            correr(
                &dsn,
                &["ticket", &id, "--transition", estado, "--actor", actor],
            )
        };
        assert_eq!(codigo, 0, "{estado}: {error}");
    }

    // La guarda huérfana: el proceso murió entre el INSERT y su DELETE.
    // Es más vieja que el plazo, así que no bloquea el take.
    let script = r#"
import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute(
    "INSERT OR REPLACE INTO ticket_claims (ticket_id, assignee, actor, at) VALUES (?,?,?,?)",
    ("T-001", "cag", "cag", "2020-01-01T00:00:00.000Z"),
)
db.commit()
"#;
    let salida = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(&dsn)
        .output()
        .expect("no se pudo correr python3");
    assert!(salida.status.success());

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 0, "la guarda vieja bloqueó el take: {error}");

    // Y no queda: la guarda sale con el evento.
    let filas = consultar(&dsn, "SELECT COUNT(*) FROM ticket_claims");
    assert_eq!(filas.trim(), "0", "{filas}");
}

#[test]
fn el_po_y_el_lider_ven_los_tickets_sin_asignar() {
    let dsn = base("po-lider-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear_ticket(&dsn, &carpeta, "Sin asignar");

    // El PO del proyecto, con un rol que no es el del ticket.
    roster(&dsn, "111", "diseñador", "alpha", true, false);
    let (codigo, salida, error) = correr(&dsn, &["tickets", "--actor", "persona", "--as", "111"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(
        salida.contains(&id),
        "el PO no ve el ticket sin asignar: {salida}"
    );

    // El líder del equipo, con un rol que no es el del ticket: el equipo es
    // el del rol, así que el ticket es suyo aunque no tenga responsable.
    roster(&dsn, "222", "developer", "alpha", false, false);
    equipo(&dsn, "core", "222", &["222"]);
    let (codigo, salida, error) = correr(&dsn, &["tickets", "--actor", "persona", "--as", "222"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(
        salida.contains(&id),
        "el líder no ve el ticket sin asignar de su equipo: {salida}"
    );
}

#[test]
fn el_hash_detecta_el_contrato_cambiado() {
    let dsn = base("hash");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, hash) = crear(&dsn, &carpeta);

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--verify", "--hash", &hash]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&hash), "{salida}");

    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--verify", "--hash", "0000000000000000"],
    );
    assert_eq!(
        codigo, 1,
        "un hash que no es el del contrato tiene que fallar"
    );
    assert!(error.contains("error: "), "{error}");
}

#[test]
fn el_bloqueo_parcial_no_mueve_el_ticket_y_el_total_si() {
    let dsn = base("bloqueo");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    roster(&dsn, "111", "developer", "alpha", true, true);

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "APPROVED",
            "--actor",
            "persona",
            "--as",
            "111",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "READY", "--actor", "oas"],
    );
    assert_eq!(codigo, 0, "{error}");
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, salida, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--block",
            "--actor",
            "cag",
            "--note",
            "falta la clave de la API",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
    let parcial = salida
        .split_whitespace()
        .last()
        .expect("sin id de bloqueo")
        .to_string();

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(
        salida.trim(),
        "IN_PROGRESS",
        "el bloqueo parcial no mueve el ticket"
    );

    // El total manda el ticket a BLOCKED.
    let (codigo, salida, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--block",
            "--actor",
            "cag",
            "--note",
            "no hay red",
            "--total",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
    let total = salida
        .split_whitespace()
        .last()
        .expect("sin id de bloqueo")
        .to_string();

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(salida.trim(), "BLOCKED", "el bloqueo total para el ticket");

    // Los bloqueos activos son los que no tienen su levantamiento.
    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "blockers"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&parcial), "{salida}");
    assert!(salida.contains(&total), "{salida}");

    // Levantar el total devuelve el ticket a IN_PROGRESS: lo hace el OAS.
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--resolve-block", &total, "--actor", "cag"],
    );
    assert_eq!(codigo, 1, "desbloquear un ticket bloqueado es del OAS");
    assert!(error.contains("error: "), "{error}");

    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--resolve-block", &total, "--actor", "oas"],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(salida.trim(), "IN_PROGRESS", "el ticket sigue");
}

#[test]
fn el_ticket_vive_en_el_modelo_del_core() {
    let dsn = base("modelo");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);

    // La entidad del ticket.
    let entidad = consultar(
        &dsn,
        "SELECT kind, name FROM entities WHERE entity_id = 'ticket:T-001'",
    );
    assert!(entidad.contains("ticket"), "{entidad}");
    assert!(
        entidad.contains("Agregar el comando de tickets"),
        "{entidad}"
    );

    // El evento que lo abrió.
    let evento = consultar(
        &dsn,
        "SELECT kind, source, ref_doc, feature_json FROM events WHERE entity = 'ticket:T-001'",
    );
    assert!(evento.contains("ticket_opened"), "{evento}");
    assert!(evento.contains("cli"), "{evento}");
    assert!(evento.contains("ticket:T-001@v1"), "{evento}");
    assert!(evento.contains("\"state\":\"DRAFT\""), "{evento}");

    // El catálogo tiene el código del ciclo de vida.
    let catalogo = consultar(
        &dsn,
        "SELECT code FROM catalog WHERE code = 'ticket_opened'",
    );
    assert!(catalogo.contains("ticket_opened"), "{catalogo}");

    // El contrato es un documento, con su huella.
    let documento = consultar(
        &dsn,
        "SELECT scope, project, vigente, content_hash FROM documents WHERE id = 'ticket:T-001'",
    );
    assert!(documento.contains("ticket"), "{documento}");
    assert!(documento.contains("alpha"), "{documento}");
    assert!(documento.contains("1"), "{documento}");

    // Las tablas viejas no están: el ticket no tiene tablas propias.
    let viejas = consultar(
        &dsn,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('tickets','ticket_versions','ticket_events','ticket_blockers')",
    );
    assert!(viejas.trim().is_empty(), "{viejas}");
    let _ = id;
}

#[test]
fn una_persona_ve_su_proyecto_y_su_rol() {
    let dsn = base("visibilidad");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    roster(&dsn, "111", "developer", "alpha", true, true);

    // La persona del proyecto y de su rol ve el ticket.
    let (codigo, salida, error) = correr(&dsn, &["tickets", "--actor", "persona", "--as", "111"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&id), "{salida}");

    // Una persona de otro proyecto no lo ve.
    roster(&dsn, "222", "developer", "beta", false, false);
    let (codigo, salida, error) = correr(&dsn, &["tickets", "--actor", "persona", "--as", "222"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(!salida.contains(&id), "{salida}");

    // Y no puede ni abrirlo ahí.
    let ruta = contrato(&carpeta);
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            "create",
            "--file",
            ruta.to_str().expect("ruta invalida"),
            "--title",
            "Otro",
            "--kind",
            "codigo",
            "--executor",
            "cag",
            "--project",
            "beta",
            "--role",
            "developer",
            "--actor",
            "persona",
            "--as",
            "222",
        ],
    );
    assert_eq!(
        codigo, 1,
        "no puede abrir un ticket en un proyecto donde no está"
    );
    assert!(error.contains("error: "), "{error}");
}

#[test]
fn un_estado_que_no_existe_da_error() {
    let dsn = base("estado");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--transition", "HECHO", "--actor", "oas"],
    );
    assert_eq!(codigo, 1);
    assert!(error.contains("error: "), "{error}");
    assert!(error.contains("estado desconocido"), "{error}");
}

#[test]
fn una_base_con_las_tablas_viejas_no_rompe() {
    let dsn = base("vieja");
    // La base vieja: las cuatro tablas del store anterior.
    let script = r#"
import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute("CREATE TABLE IF NOT EXISTS tickets (id TEXT PRIMARY KEY, title TEXT, state TEXT)")
db.execute("CREATE TABLE IF NOT EXISTS ticket_versions (ticket_id TEXT, version INTEGER)")
db.execute("CREATE TABLE IF NOT EXISTS ticket_events (id INTEGER, ticket_id TEXT)")
db.execute("CREATE TABLE IF NOT EXISTS ticket_blockers (id INTEGER, ticket_id TEXT)")
db.commit()
"#;
    let salida = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(&dsn)
        .output()
        .expect("no se pudo correr python3");
    assert!(salida.status.success());

    let (codigo, salida, error) = correr(&dsn, &["tickets"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.trim().is_empty(), "{salida}");
    // Avisa por stderr y no borra nada.
    assert!(error.contains("tablas viejas"), "{error}");

    let viejas = consultar(
        &dsn,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'tickets'",
    );
    assert!(viejas.contains("tickets"), "las tablas viejas no se borran");
}

#[test]
fn el_roster_se_escribe_por_el_binario() {
    let dsn = base("roster-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();

    let (codigo, salida, error) = correr(
        &dsn,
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
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains("111"), "{salida}");

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "project",
            "add",
            "--id",
            "alpha",
            "--name",
            "Proyecto Alpha",
            "--po",
            "111",
            "--channel",
            "c1",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, _, error) = correr(
        &dsn,
        &["project", "member", "--project", "alpha", "--person", "111"],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, _, error) = correr(
        &dsn,
        &[
            "team",
            "add",
            "--id",
            "core",
            "--name",
            "Equipo Core",
            "--lead",
            "111",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, _, error) = correr(
        &dsn,
        &["team", "member", "--team", "core", "--person", "111"],
    );
    assert_eq!(codigo, 0, "{error}");

    // El roster vive en las dimensiones del core.
    let persona = consultar(
        &dsn,
        "SELECT kind, name, feature_json FROM entities WHERE entity_id = 'worker:111'",
    );
    assert!(persona.contains("worker"), "{persona}");
    assert!(persona.contains("Ana"), "{persona}");
    assert!(persona.contains("developer"), "{persona}");
    assert!(persona.contains("core"), "{persona}");

    let proyecto = consultar(
        &dsn,
        "SELECT kind, feature_json FROM entities WHERE entity_id = 'project:alpha'",
    );
    assert!(proyecto.contains("project"), "{proyecto}");
    assert!(proyecto.contains("111"), "{proyecto}");

    let equipo = consultar(
        &dsn,
        "SELECT kind, feature_json FROM entities WHERE entity_id = 'team:core'",
    );
    assert!(equipo.contains("team"), "{equipo}");
    assert!(equipo.contains("111"), "{equipo}");

    // Quien no existe en el roster no se agrega.
    let (codigo, _, error) = correr(
        &dsn,
        &["project", "member", "--project", "alpha", "--person", "999"],
    );
    assert_eq!(codigo, 1, "la persona no existe");
    assert!(error.contains("error: "), "{error}");

    // Y ahora la persona existe para el runtime: puede aprobar su ticket.
    let (id, _) = crear(&dsn, &carpeta);
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "APPROVED",
            "--actor",
            "persona",
            "--as",
            "111",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
}

#[test]
fn el_veredicto_se_escribe_por_el_binario() {
    let dsn = base("veredicto-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);

    let (codigo, salida, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--verdict",
            "aprobado con reparos",
            "--actor",
            "oas",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains("aprobado con reparos"), "{salida}");

    // El veredicto no mueve el estado.
    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(salida.trim(), "DRAFT");

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "verdict"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(salida.trim(), "aprobado con reparos");

    // Y queda en el log.
    let evento = consultar(
        &dsn,
        "SELECT kind, feature_json FROM events WHERE entity = 'ticket:T-001' AND kind = 'ticket_verdict'",
    );
    assert!(evento.contains("ticket_verdict"), "{evento}");
    assert!(evento.contains("aprobado con reparos"), "{evento}");

    // Un veredicto fuera del vocabulario no pasa.
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--verdict", "bueno", "--actor", "oas"],
    );
    assert_eq!(codigo, 2, "el veredicto tiene un vocabulario cerrado");
    assert!(error.contains("error: "), "{error}");
}

#[test]
fn la_unificacion_cancela_el_duplicado() {
    let dsn = base("unificar-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    let (otro, _) = crear_ticket(&dsn, &carpeta, "Destrabar");

    // Solo el OAS unifica.
    roster(&dsn, "111", "developer", "alpha", true, true);
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket", &id, "--merge", "--into", &otro, "--actor", "persona", "--as", "111",
        ],
    );
    assert_eq!(codigo, 1, "unificar es del OAS");
    assert!(error.contains("error: "), "{error}");

    let (codigo, salida, error) = correr(
        &dsn,
        &["ticket", &id, "--merge", "--into", &otro, "--actor", "oas"],
    );
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&otro), "{salida}");

    // El duplicado queda cancelado.
    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(salida.trim(), "CANCELLED");

    // El que sobrevive no cambia.
    let (codigo, salida, error) = correr(&dsn, &["ticket", &otro, "--field", "state"]);
    assert_eq!(codigo, 0, "{error}");
    assert_eq!(salida.trim(), "DRAFT");

    let evento = consultar(
        &dsn,
        "SELECT kind, feature_json FROM events WHERE entity = 'ticket:T-001' AND kind = 'ticket_merged'",
    );
    assert!(evento.contains(&otro), "{evento}");
}

#[test]
fn la_relacion_de_bloqueo_deja_la_pareja() {
    let dsn = base("relacion-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    let (otro, _) = crear_ticket(&dsn, &carpeta, "Destrabar");

    let (codigo, salida, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--blocked-by",
            &otro,
            "--actor",
            "oas",
            "--note",
            "falta la clave",
        ],
    );
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&otro), "{salida}");

    // El bloqueado espera: su bloqueo dice quién lo bloquea.
    let espera = consultar(
        &dsn,
        "SELECT kind, feature_json FROM events WHERE entity = 'ticket:T-001' AND kind = 'ticket_blocked'",
    );
    assert!(espera.contains(&otro), "{espera}");
    assert!(espera.contains("falta la clave"), "{espera}");

    // El bloqueador declara lo que bloquea.
    let declara = consultar(
        &dsn,
        "SELECT kind, feature_json FROM events WHERE entity = 'ticket:T-002' AND kind = 'ticket_linked'",
    );
    assert!(declara.contains(&id), "{declara}");

    // El bloqueo activo se ve.
    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "blockers"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&otro), "{salida}");
    let (codigo, salida, error) = correr(&dsn, &["ticket", &otro, "--field", "blocks"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&id), "{salida}");

    // El bloqueo se levanta.
    let (codigo, _, error) = correr(
        &dsn,
        &["ticket", &id, "--unblocks", &otro, "--actor", "oas"],
    );
    assert_eq!(codigo, 0, "{error}");

    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "blockers"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.trim().is_empty(), "{salida}");
    let (codigo, salida, error) = correr(&dsn, &["ticket", &otro, "--field", "blocks"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.trim().is_empty(), "{salida}");
}

#[test]
fn un_ticket_nuevo_puede_destrabar_a_otro() {
    let dsn = base("destructrar-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);

    let ruta = contrato(&carpeta);
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            "create",
            "--file",
            ruta.to_str().expect("ruta invalida"),
            "--title",
            "Destrabar",
            "--kind",
            "codigo",
            "--executor",
            "cag",
            "--project",
            "alpha",
            "--role",
            "developer",
            "--blocks",
            &id,
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    // El ticket nuevo declara lo que bloquea.
    let declara = consultar(
        &dsn,
        "SELECT kind, feature_json FROM events WHERE entity = 'ticket:T-002' AND kind = 'ticket_opened'",
    );
    assert!(declara.contains(&id), "{declara}");

    // Y el ticket bloqueado queda esperando.
    let espera = consultar(
        &dsn,
        "SELECT kind, feature_json FROM events WHERE entity = 'ticket:T-001' AND kind = 'ticket_blocked'",
    );
    assert!(espera.contains("T-002"), "{espera}");

    // El bloqueo activo se ve desde los dos lados.
    let (codigo, salida, error) = correr(&dsn, &["ticket", &id, "--field", "blockers"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains("T-002"), "{salida}");
    let (codigo, salida, error) = correr(&dsn, &["ticket", "T-002", "--field", "blocks"]);
    assert_eq!(codigo, 0, "{error}");
    assert!(salida.contains(&id), "{salida}");
}

#[test]
fn la_guarda_del_tomar_no_deja_copia_del_responsable() {
    let dsn = base("guarda-cli");
    let carpeta = dsn
        .parent()
        .expect("la base no tiene carpeta")
        .to_path_buf();
    let (id, _) = crear(&dsn, &carpeta);
    roster(&dsn, "111", "developer", "alpha", true, true);

    for (estado, actor) in [("APPROVED", "persona"), ("READY", "oas")] {
        let (codigo, _, error) = if actor == "persona" {
            correr(
                &dsn,
                &[
                    "ticket",
                    &id,
                    "--transition",
                    estado,
                    "--actor",
                    actor,
                    "--as",
                    "111",
                ],
            )
        } else {
            correr(
                &dsn,
                &["ticket", &id, "--transition", estado, "--actor", actor],
            )
        };
        assert_eq!(codigo, 0, "{estado}: {error}");
    }
    let (codigo, _, error) = correr(
        &dsn,
        &[
            "ticket",
            &id,
            "--transition",
            "IN_PROGRESS",
            "--actor",
            "cag",
        ],
    );
    assert_eq!(codigo, 0, "{error}");

    // La fila de la guarda sale con el evento: no queda copia del
    // responsable fuera del log.
    let filas = consultar(&dsn, "SELECT COUNT(*) FROM ticket_claims");
    assert_eq!(filas.trim(), "0", "{filas}");

    // Y el log tiene un solo evento de toma.
    let eventos = consultar(
        &dsn,
        "SELECT kind FROM events WHERE entity = 'ticket:T-001' AND kind = 'ticket_taken'",
    );
    assert_eq!(eventos.lines().count(), 1, "{eventos}");
}
