//! La traza de peticiones: cada pedido que llega queda como una fila.
//!
//! No es un log de texto: es una tabla consultable. Cada fila dice el tipo
//! de la ruta, un resumen corto y quién pidió. Con eso se ven las peticiones
//! más frecuentes: el primer paso para saber si hay una optimización que
//! evite el sobreuso de tokens.

use serde_json::Value;

use super::store::{option, print_line, timestamp, Store};

/// El esquema de la traza de peticiones.
///
/// El `id` es un correlativo, como en la traza de los tickets: se calcula
/// con `MAX(id) + 1`, no con el rowid.
pub const SCHEMA_REQUESTS: &[&str] = &[r#"
-- La traza de peticiones: cada pedido que llega, como fila consultable.
CREATE TABLE IF NOT EXISTS requests (
  id    INTEGER NOT NULL,
  at    TEXT    NOT NULL,
  kind  TEXT    NOT NULL,
  slug  TEXT    NOT NULL DEFAULT '',
  actor TEXT    NOT NULL DEFAULT '',
  PRIMARY KEY (id)
);
"#];

/// Los tipos de la ruta: los mismos que clasifica el router.
pub const TIPOS: &[&str] = &[
    "consulta",
    "investigacion",
    "cambio-pequeno",
    "cambio-grande",
    "explicacion",
];

/// Quién puede pedir.
pub const ACTORES: &[&str] = &["persona", "oas", "cag"];

/// El largo máximo del resumen corto.
const SLUG_MAX: usize = 120;

/// Valida el tipo de la ruta.
///
/// Un tipo que no es de la ruta no es una petición: es un error.
pub fn validar_tipo(kind: &str) -> Result<(), String> {
    if TIPOS.contains(&kind) {
        Ok(())
    } else {
        Err(format!(
            "tipo desconocido: {kind} (valores: {})",
            TIPOS.join(", ")
        ))
    }
}

/// Valida quién pidió.
///
/// Vacío vale: la petición no dice quién la hizo.
pub fn validar_actor(actor: &str) -> Result<(), String> {
    if actor.is_empty() || ACTORES.contains(&actor) {
        Ok(())
    } else {
        Err(format!(
            "actor desconocido: {actor} (valores: {})",
            ACTORES.join(", ")
        ))
    }
}

/// Registra una petición y devuelve su id.
///
/// El tipo tiene que ser uno de la ruta: si no, no es una petición.
pub async fn add(store: &Store, kind: &str, slug: &str, actor: &str) -> Result<i64, String> {
    validar_tipo(kind)?;
    validar_actor(actor)?;
    let id = siguiente_id(store).await?;
    store
        .execute(
            "INSERT INTO requests (id, at, kind, slug, actor) VALUES (?, ?, ?, ?, ?)",
            &[
                Value::from(id),
                Value::from(timestamp()),
                Value::from(kind),
                Value::from(recortar(slug, SLUG_MAX)),
                Value::from(actor),
            ],
        )
        .await?;
    Ok(id)
}

/// Las peticiones más frecuentes por tipo, de más a menos.
///
/// A igual conteo, ordena por tipo: la salida es estable.
pub async fn top(
    store: &Store,
    kind: Option<&str>,
    limit: usize,
) -> Result<Vec<(String, i64)>, String> {
    let mut params: Vec<Value> = Vec::new();
    let where_clause = match kind {
        Some(kind) => {
            params.push(Value::from(kind));
            " WHERE kind = ?".to_string()
        }
        None => String::new(),
    };
    let sql = format!(
        "SELECT kind, COUNT(*) FROM requests{where_clause} GROUP BY kind ORDER BY COUNT(*) DESC, kind ASC LIMIT {limit}"
    );
    Ok(store
        .query(&sql, &params)
        .await?
        .iter()
        .map(|row| {
            (
                row[0].as_str().unwrap_or_default().to_string(),
                row[1].as_i64().unwrap_or_default(),
            )
        })
        .collect())
}

/// El siguiente id: el correlativo, como en la traza de los tickets.
async fn siguiente_id(store: &Store) -> Result<i64, String> {
    let rows = store
        .query("SELECT COALESCE(MAX(id), 0) + 1 FROM requests", &[])
        .await?;
    Ok(rows.first().and_then(|row| row[0].as_i64()).unwrap_or(1))
}

/// Recorta el resumen corto al largo máximo.
fn recortar(texto: &str, max: usize) -> String {
    texto.chars().take(max).collect()
}

/// `docs requests`: registra una petición o lista las más frecuentes.
pub async fn command_requests(args: &[String]) -> u8 {
    if args.iter().any(|a| a == "--add") {
        return agregar(args).await;
    }
    if args.iter().any(|a| a == "--top") {
        return contar(args).await;
    }
    eprintln!("error: falta --add o --top (qué hacer con la traza)");
    2
}

/// Registra una petición: queda la fila y se imprime el id.
async fn agregar(args: &[String]) -> u8 {
    let Some(kind) = option(args, "--kind") else {
        eprintln!("error: falta --kind (el tipo de la ruta)");
        return 2;
    };
    if let Err(motivo) = validar_tipo(&kind) {
        eprintln!("error: {motivo}");
        return 2;
    }
    let slug = option(args, "--slug").unwrap_or_default();
    let actor = option(args, "--actor").unwrap_or_default();
    if let Err(motivo) = validar_actor(&actor) {
        eprintln!("error: {motivo}");
        return 2;
    }
    let store = match super::store::open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match add(&store, &kind, &slug, &actor).await {
        Ok(id) => {
            print_line(&id.to_string());
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// Lista las peticiones más frecuentes, con su conteo.
async fn contar(args: &[String]) -> u8 {
    let limit = match limite(args) {
        Ok(limit) => limit,
        Err(mensaje) => {
            eprintln!("error: {mensaje}");
            return 2;
        }
    };
    let kind = option(args, "--kind");
    if let Some(kind) = &kind {
        if let Err(motivo) = validar_tipo(kind) {
            eprintln!("error: {motivo}");
            return 2;
        }
    }
    let store = match super::store::open().await {
        Ok(store) => store,
        Err(message) => {
            eprintln!("error: {message}");
            return 1;
        }
    };
    match top(&store, kind.as_deref(), limit).await {
        Ok(conteos) => {
            for (kind, conteo) in conteos {
                print_line(&format!("{kind}\t{conteo}"));
            }
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

/// El número de `--top`: por defecto, diez.
fn limite(args: &[String]) -> Result<usize, String> {
    match option(args, "--top") {
        None => Ok(10),
        Some(valor) if valor.starts_with("--") => Ok(10),
        Some(valor) => valor
            .parse::<usize>()
            .map_err(|_| format!("--top no es un número: {valor}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una base de prueba, en un archivo temporal.
    ///
    /// Devuelve la base y la ruta: al terminar, la prueba borra el archivo.
    async fn base(nombre: &str) -> (Store, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "docs-requests-{nombre}-{}.db",
            crate::domain::store::unique()
        ));
        let store = Store::open(&path.to_string_lossy()).expect("no se pudo abrir la base");
        store.migrate().await.expect("no se pudo crear el esquema");
        (store, path)
    }

    /// Borra la base de prueba.
    fn limpiar(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn una_peticion_queda_registrada_y_el_top_cuenta_las_mas_frecuentes() {
        crate::bloquear(async {
            let (store, path) = base("top").await;
            let uno = add(&store, "consulta", "cuánto factura el mes", "persona")
                .await
                .expect("alta");
            let dos = add(&store, "consulta", "qué hora es", "cag")
                .await
                .expect("alta");
            let tres = add(&store, "investigacion", "comparar bases", "oas")
                .await
                .expect("alta");
            assert_eq!(uno, 1);
            assert_eq!(dos, 2);
            assert_eq!(tres, 3);
            let conteos = top(&store, None, 10).await.expect("top");
            assert_eq!(conteos.len(), 2);
            assert_eq!(conteos[0], ("consulta".to_string(), 2));
            assert_eq!(conteos[1], ("investigacion".to_string(), 1));
            limpiar(&path);
        })
    }

    #[test]
    fn un_tipo_desconocido_no_se_registra() {
        crate::bloquear(async {
            let (store, path) = base("tipo").await;
            let error = add(&store, "codigo", "algo", "persona")
                .await
                .expect_err("no es un tipo");
            assert!(error.contains("tipo desconocido"), "{error}");
            let conteos = top(&store, None, 10).await.expect("top");
            assert!(conteos.is_empty());
            limpiar(&path);
        })
    }

    #[test]
    fn un_actor_desconocido_es_error() {
        assert!(validar_actor("").is_ok());
        assert!(validar_actor("persona").is_ok());
        let error = validar_actor("agente").expect_err("no es un actor");
        assert!(error.contains("actor desconocido"), "{error}");
    }

    #[test]
    fn un_actor_desconocido_no_se_registra() {
        crate::bloquear(async {
            let (store, path) = base("actor").await;
            let error = add(&store, "consulta", "algo", "agente")
                .await
                .expect_err("no es un actor");
            assert!(error.contains("actor desconocido"), "{error}");
            let conteos = top(&store, None, 10).await.expect("top");
            assert!(conteos.is_empty());
            limpiar(&path);
        })
    }

    #[test]
    fn el_filtro_por_tipo_cuenta_solo_lo_de_ese_tipo() {
        crate::bloquear(async {
            let (store, path) = base("filtro").await;
            add(&store, "consulta", "a", "persona").await.expect("alta");
            add(&store, "consulta", "b", "persona").await.expect("alta");
            add(&store, "explicacion", "c", "oas").await.expect("alta");
            let conteos = top(&store, Some("consulta"), 10).await.expect("top");
            assert_eq!(conteos.len(), 1);
            assert_eq!(conteos[0], ("consulta".to_string(), 2));
            limpiar(&path);
        })
    }

    #[test]
    fn el_resumen_corto_se_recorta() {
        crate::bloquear(async {
            let (store, path) = base("slug").await;
            let largo = "x".repeat(200);
            let id = add(&store, "consulta", &largo, "").await.expect("alta");
            let rows = store
                .query("SELECT slug FROM requests WHERE id = ?", &[Value::from(id)])
                .await
                .expect("no se pudo leer");
            assert_eq!(
                rows[0][0].as_str().unwrap_or_default().chars().count(),
                SLUG_MAX
            );
            limpiar(&path);
        })
    }

    #[test]
    fn el_tope_por_defecto_es_diez() {
        assert_eq!(limite(&[]).expect("tope"), 10);
        assert_eq!(limite(&["--top".to_string()]).expect("tope"), 10);
        assert_eq!(
            limite(&["--top".to_string(), "3".to_string()]).expect("tope"),
            3
        );
        assert!(limite(&["--top".to_string(), "tres".to_string()]).is_err());
    }
}
