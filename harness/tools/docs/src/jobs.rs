//! Los trabajos: pedidos que alguien deja y el OAS toma, resuelve y cierra.
//!
//! El ciclo de vida es `pendiente` -> `corriendo` -> `hecho` (o `fallo`, con
//! el motivo). El registro es la verdad: el despertar del que pidió es una
//! cortesía, el trabajo queda con su estado y su resumen para siempre.

use crate::db::Store;
use serde_json::Value;

/// El trabajo está pendiente: nadie lo tomó.
pub const PENDIENTE: &str = "pendiente";
/// El trabajo lo está haciendo alguien.
pub const CORRIENDO: &str = "corriendo";
/// El trabajo está hecho: tiene resumen.
pub const HECHO: &str = "hecho";
/// El trabajo no se pudo hacer: el motivo está en el resumen.
pub const FALLO: &str = "fallo";

/// Un trabajo.
#[derive(Debug, Clone)]
pub struct Job {
    /// El identificador.
    pub id: String,
    /// Qué tipo de trabajo es.
    pub kind: String,
    /// La pregunta o el pedido.
    pub question: String,
    /// En qué estado está.
    pub status: String,
    /// Quién lo pidió.
    pub requested_by: String,
    /// Por dónde llegó: `mcp`, `discord`, `email`.
    pub channel: String,
    /// El resumen (o el motivo, si falló).
    pub summary: String,
    /// Los documentos que salieron de él.
    pub document_ids: String,
    /// Cuándo se creó.
    pub created_at: String,
    /// Cuándo se cerró.
    pub finished_at: String,
}

/// Crea un trabajo pendiente y devuelve su id.
///
/// El id lleva los nanos: dos pedidos iguales en el mismo segundo son dos
/// trabajos, no uno con id repetido.
pub fn create(
    store: &Store,
    kind: &str,
    question: &str,
    requested_by: &str,
    channel: &str,
) -> Result<String, String> {
    let now = timestamp();
    let salt = unique();
    let id = format!(
        "job-{}",
        &crate::ingest::hash(&format!("{kind}{question}{now}{salt}"))[..12]
    );
    store.execute(
        "INSERT INTO jobs (id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at) VALUES (?, ?, ?, ?, ?, ?, '', '', ?, '')",
        &[
            Value::from(id.clone()),
            Value::from(kind),
            Value::from(question),
            Value::from(PENDIENTE),
            Value::from(requested_by),
            Value::from(channel),
            Value::from(now),
        ],
    )?;
    Ok(id)
}

/// Los trabajos, del más viejo al más nuevo.
///
/// Con `status` se filtran; sin filtro salen todos.
pub fn list(store: &Store, status: Option<&str>, limit: usize) -> Result<Vec<Job>, String> {
    let mut clauses = Vec::new();
    let mut params: Vec<Value> = Vec::new();
    if let Some(status) = status {
        clauses.push("status = ?".to_string());
        params.push(Value::from(status));
    }
    let where_clause = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };
    let sql = format!(
        "SELECT id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at FROM jobs{where_clause} ORDER BY created_at ASC LIMIT {limit}"
    );
    Ok(store
        .query(&sql, &params)?
        .iter()
        .map(|row| Job {
            id: row[0].as_str().unwrap_or_default().to_string(),
            kind: row[1].as_str().unwrap_or_default().to_string(),
            question: row[2].as_str().unwrap_or_default().to_string(),
            status: row[3].as_str().unwrap_or_default().to_string(),
            requested_by: row[4].as_str().unwrap_or_default().to_string(),
            channel: row[5].as_str().unwrap_or_default().to_string(),
            summary: row[6].as_str().unwrap_or_default().to_string(),
            document_ids: row[7].as_str().unwrap_or_default().to_string(),
            created_at: row[8].as_str().unwrap_or_default().to_string(),
            finished_at: row[9].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

/// Un trabajo por su id.
pub fn get(store: &Store, id: &str) -> Result<Option<Job>, String> {
    let rows = store.query(
        "SELECT id, kind, question, status, requested_by, channel, summary, document_ids, created_at, finished_at FROM jobs WHERE id = ?",
        &[Value::from(id)],
    )?;
    Ok(rows.first().map(|row| Job {
        id: row[0].as_str().unwrap_or_default().to_string(),
        kind: row[1].as_str().unwrap_or_default().to_string(),
        question: row[2].as_str().unwrap_or_default().to_string(),
        status: row[3].as_str().unwrap_or_default().to_string(),
        requested_by: row[4].as_str().unwrap_or_default().to_string(),
        channel: row[5].as_str().unwrap_or_default().to_string(),
        summary: row[6].as_str().unwrap_or_default().to_string(),
        document_ids: row[7].as_str().unwrap_or_default().to_string(),
        created_at: row[8].as_str().unwrap_or_default().to_string(),
        finished_at: row[9].as_str().unwrap_or_default().to_string(),
    }))
}

/// El OAS toma el trabajo: queda corriendo.
///
/// Solo un trabajo pendiente se puede tomar.
pub fn take(store: &Store, id: &str) -> Result<(), String> {
    let job = get(store, id)?.ok_or_else(|| format!("no está el trabajo {id}"))?;
    if job.status != PENDIENTE {
        return Err(format!(
            "el trabajo {id} no está pendiente (está {})",
            job.status
        ));
    }
    store.execute(
        "UPDATE jobs SET status = ? WHERE id = ?",
        &[Value::from(CORRIENDO), Value::from(id)],
    )?;
    Ok(())
}

/// El OAS cierra el trabajo: queda hecho, con su resumen y sus documentos.
///
/// Un trabajo ya cerrado no se vuelve a cerrar.
pub fn close(store: &Store, id: &str, summary: &str, document_ids: &str) -> Result<(), String> {
    finish(store, id, HECHO, summary, document_ids)
}

/// El trabajo no se pudo hacer: queda en fallo, con el motivo.
pub fn fail(store: &Store, id: &str, reason: &str) -> Result<(), String> {
    finish(store, id, FALLO, reason, "")
}

/// Cierra el trabajo con un estado final.
fn finish(
    store: &Store,
    id: &str,
    status: &str,
    summary: &str,
    document_ids: &str,
) -> Result<(), String> {
    let job = get(store, id)?.ok_or_else(|| format!("no está el trabajo {id}"))?;
    if job.status == HECHO || job.status == FALLO {
        return Err(format!(
            "el trabajo {id} ya está cerrado (está {})",
            job.status
        ));
    }
    store.execute(
        "UPDATE jobs SET status = ?, summary = ?, document_ids = ?, finished_at = ? WHERE id = ?",
        &[
            Value::from(status),
            Value::from(summary),
            Value::from(document_ids),
            Value::from(timestamp()),
            Value::from(id),
        ],
    )?;
    Ok(())
}

/// La hora de ahora, en ISO-8601 UTC con milisegundos.
///
/// Formato de longitud fija: el orden lexicografico es el orden del tiempo, y
/// dos trabajos del mismo milisegundo no se confunden.
fn timestamp() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    iso8601(millis)
}

/// Un instante en milisegundos, en ISO-8601 UTC (`2026-12-04T10:28:25.123Z`).
fn iso8601(millis: u64) -> String {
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
fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los escenarios del ciclo de vida: (nombre, estado inicial, operación,
    /// estado final esperado).
    const CICLO: &[(&str, &str, &str, &str)] = &[
        ("tomar", PENDIENTE, "tomar", CORRIENDO),
        ("cerrar sin tomar", PENDIENTE, "cerrar", HECHO),
        ("cerrar después de tomar", CORRIENDO, "cerrar", HECHO),
        ("fallar sin tomar", PENDIENTE, "fallar", FALLO),
        ("fallar después de tomar", CORRIENDO, "fallar", FALLO),
    ];

    /// Una base propia para cada prueba, con el esquema listo.
    fn store(name: &str) -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("docs_jobs_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directorio");
        let path = dir.join("docs.db");
        let store = Store::open(path.to_str().unwrap_or("docs.db")).expect("base");
        store.migrate().expect("esquema");
        (store, dir)
    }

    /// Deja un trabajo en el estado inicial del escenario.
    fn job_en(store: &Store, status: &str) -> String {
        let id = create(store, "investigar", "¿qué más?", "cag", "mcp").expect("crea");
        if status == CORRIENDO {
            take(store, &id).expect("toma");
        }
        id
    }

    #[test]
    fn un_trabajo_nace_pendiente_con_quien_lo_pidio() {
        let (store, dir) = store("nace");
        let id = create(&store, "investigar", "qué es X", "cag", "mcp").expect("crea");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.status, PENDIENTE);
        assert_eq!(job.question, "qué es X");
        assert_eq!(job.requested_by, "cag");
        assert_eq!(job.channel, "mcp");
        assert_eq!(job.summary, "");
        assert_eq!(job.finished_at, "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dos_pedidos_iguales_son_dos_trabajos() {
        let (store, dir) = store("iguales");
        let uno = create(&store, "investigar", "qué es X", "cag", "mcp").expect("crea");
        let otro = create(&store, "investigar", "qué es X", "cag", "mcp").expect("crea");
        assert_ne!(uno, otro);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn los_trabajos_se_listan_y_se_filtran_por_estado() {
        let (store, dir) = store("lista");
        let pendiente = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        let hecho = create(&store, "investigar", "b", "cag", "mcp").expect("crea");
        close(&store, &hecho, "el resumen", "doc-1").expect("cierra");
        let todos = list(&store, None, 10).expect("lista");
        assert_eq!(todos.len(), 2);
        let hechos = list(&store, Some(HECHO), 10).expect("lista");
        assert_eq!(hechos.len(), 1);
        assert_eq!(hechos[0].id, hecho);
        let pendientes = list(&store, Some(PENDIENTE), 10).expect("lista");
        assert_eq!(pendientes.len(), 1);
        assert_eq!(pendientes[0].id, pendiente);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_ciclo_de_vida_cambia_el_estado_como_corresponde() {
        for (name, inicial, operacion, esperado) in CICLO {
            let (store, dir) = store(name);
            let id = job_en(&store, inicial);
            let resultado = match *operacion {
                "tomar" => take(&store, &id),
                "cerrar" => close(&store, &id, "el resumen", "doc-1"),
                _ => fail(&store, &id, "no se pudo"),
            };
            assert!(resultado.is_ok(), "{name}: {resultado:?}");
            let job = get(&store, &id).expect("lee").expect("existe");
            assert_eq!(job.status, *esperado, "{name}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn cerrar_deja_el_resumen_los_documentos_y_la_hora() {
        let (store, dir) = store("cierra");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        take(&store, &id).expect("toma");
        close(&store, &id, "el resumen", "doc-1,doc-2").expect("cierra");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.status, HECHO);
        assert_eq!(job.summary, "el resumen");
        assert_eq!(job.document_ids, "doc-1,doc-2");
        assert!(!job.finished_at.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fallar_deja_el_motivo() {
        let (store, dir) = store("falla");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        fail(&store, &id, "no hay red").expect("falla");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.status, FALLO);
        assert_eq!(job.summary, "no hay red");
        assert!(!job.finished_at.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trabajo_cerrado_no_se_cierra_dos_veces() {
        let (store, dir) = store("recierra");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        close(&store, &id, "el resumen", "").expect("cierra");
        let error = close(&store, &id, "otro resumen", "").expect_err("no se puede");
        assert!(error.contains("ya está cerrado"), "{error}");
        let job = get(&store, &id).expect("lee").expect("existe");
        assert_eq!(job.summary, "el resumen");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trabajo_ya_tomado_no_se_toma_dos_veces() {
        let (store, dir) = store("retoma");
        let id = create(&store, "investigar", "a", "cag", "mcp").expect("crea");
        take(&store, &id).expect("toma");
        let error = take(&store, &id).expect_err("no se puede");
        assert!(error.contains("no está pendiente"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trabajo_que_no_existe_da_error() {
        let (store, dir) = store("fantasma");
        let error = get(&store, "job-nada").expect("lee");
        assert!(error.is_none());
        let error = take(&store, "job-nada").expect_err("no se puede tomar");
        assert!(error.contains("no está el trabajo"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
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
