//! La memoria compartida: el cuaderno del repositorio de la organizacion.
//!
//! La memoria ya no es una tabla: es un archivo JSONL, en el repositorio de
//! la organizacion, y vive en git.
//!
//! - El que escribe es el **agente de codigo**, en su maquina: hace append de
//!   una linea y commitea. No hay credenciales nuevas: el agente ya tiene
//!   las del repo.
//! - El Core **solo lee**: baja el archivo por la API de la plataforma, lo
//!   filtra por los proyectos de quien llama y busca por texto.
//! - El camino de escritura del Core todavia no existe: cuando exista, el
//!   OAS podra publicar al cuaderno. Por ahora no.
//!
//! La linea de una memoria es un JSON sin esquema:
//! `{"project", "kind", "title", "content", "tags", "author", "at"}`. No hay
//! migraciones: lo que no esta, no esta.

use serde_json::{json, Value};

use super::store::Store;
use super::tickets;

/// Los tipos de memoria: el vocabulario es cerrado.
pub const KINDS: &[&str] = &["decision", "convencion", "historial", "traspaso"];

/// El nombre del cuaderno: `memoria.jsonl`.
pub const ARCHIVO: &str = "memoria.jsonl";

/// La rama por defecto del cuaderno.
pub const RAMA_POR_DEFECTO: &str = "main";

/// Las plataformas que el Core sabe leer.
pub const PLATAFORMAS: &[&str] = &["github", "gitlab", "codeberg"];

/// Una memoria: una linea del cuaderno.
#[derive(Debug, Clone, Default)]
pub struct Memoria {
    /// El proyecto al que pertenece: vacio es de la organizacion.
    pub project: String,
    /// El tipo: `decision`, `convencion`, `historial` o `traspaso`.
    pub kind: String,
    /// El titulo: de que se trata, en una linea.
    pub title: String,
    /// El contenido: el texto completo.
    pub content: String,
    /// Las etiquetas: separadas por comas.
    pub tags: String,
    /// Quien la escribio.
    pub author: String,
    /// Cuando se escribio, en ISO 8601.
    pub at: String,
}

impl Memoria {
    /// La memoria, en JSON: lo que ve el cliente.
    pub fn a_json(&self) -> Value {
        json!({
            "project": self.project,
            "kind": self.kind,
            "title": self.title,
            "content": self.content,
            "tags": self.tags,
            "author": self.author,
            "at": self.at,
        })
    }

    /// El texto donde se busca: el titulo, el contenido y las etiquetas.
    fn texto(&self) -> String {
        format!("{}\n{}\n{}", self.title, self.content, self.tags).to_lowercase()
    }
}

/// El repositorio de la organizacion: donde vive el cuaderno.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Repositorio {
    /// La plataforma: `github`, `gitlab` o `codeberg`.
    pub platform: String,
    /// El repositorio: `dueno/nombre`.
    pub repo: String,
    /// El camino del cuaderno dentro del repositorio.
    pub path: String,
    /// La rama donde vive.
    pub branch: String,
    /// El token de lectura. Nunca se imprime.
    pub token: String,
    /// La base de la API, si se declara: una plataforma propia.
    pub base: String,
}

impl std::fmt::Debug for Repositorio {
    /// El token no se imprime: un `Debug` no es un lugar para un secreto.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Repositorio")
            .field("platform", &self.platform)
            .field("repo", &self.repo)
            .field("path", &self.path)
            .field("branch", &self.branch)
            .field(
                "token",
                &if self.token.is_empty() {
                    "(sin token)"
                } else {
                    "(presente)"
                },
            )
            .field("base", &self.base)
            .finish()
    }
}

impl Repositorio {
    /// La URL del archivo en la API de la plataforma.
    ///
    /// El token nunca viaja en la URL: va en la cabecera, y la URL se puede
    /// mostrar sin filtrar nada.
    pub fn url(&self) -> Result<String, String> {
        let base = if self.base.trim().is_empty() {
            base_de(&self.platform)?
        } else {
            self.base.trim().trim_end_matches('/').to_string()
        };
        let rama = codificar(self.branch.trim());
        let ruta = codificar_segmentos(self.path.trim());
        Ok(match self.platform.trim() {
            "github" | "codeberg" => {
                format!(
                    "{base}/repos/{}/contents/{ruta}?ref={rama}",
                    self.repo.trim()
                )
            }
            "gitlab" => format!(
                "{base}/projects/{}/repository/files/{}/raw?ref={rama}",
                codificar(self.repo.trim()),
                codificar(self.path.trim())
            ),
            otra => {
                return Err(format!(
                    "plataforma desconocida: {otra} (valores: {})",
                    PLATAFORMAS.join(", ")
                ))
            }
        })
    }

    /// Las cabeceras de la peticion: el tipo de contenido y el token.
    pub fn cabeceras(&self) -> Vec<(&'static str, String)> {
        let mut cabeceras: Vec<(&'static str, String)> = Vec::new();
        match self.platform.trim() {
            "github" => cabeceras.push(("Accept", "application/vnd.github.raw".to_string())),
            "gitlab" => cabeceras.push(("Accept", "text/plain".to_string())),
            "codeberg" => cabeceras.push(("Accept", "application/vnd.gitea.raw".to_string())),
            _ => {}
        }
        let token = self.token.trim();
        if !token.is_empty() {
            match self.platform.trim() {
                "gitlab" => cabeceras.push(("PRIVATE-TOKEN", token.to_string())),
                "codeberg" => cabeceras.push(("Authorization", format!("token {token}"))),
                _ => cabeceras.push(("Authorization", format!("Bearer {token}"))),
            }
        }
        cabeceras
    }
}

/// La base de la API de cada plataforma.
fn base_de(platform: &str) -> Result<String, String> {
    match platform.trim() {
        "github" => Ok("https://api.github.com".to_string()),
        "gitlab" => Ok("https://gitlab.com/api/v4".to_string()),
        "codeberg" => Ok("https://codeberg.org/api/v1".to_string()),
        otra => Err(format!(
            "plataforma desconocida: {otra} (valores: {})",
            PLATAFORMAS.join(", ")
        )),
    }
}

/// El codigo de un caracter en un porcentaje de la URL.
fn codificar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    for byte in texto.as_bytes() {
        let caracter = *byte as char;
        if caracter.is_ascii_alphanumeric() || "-._~".contains(caracter) {
            salida.push(caracter);
        } else {
            salida.push_str(&format!("%{byte:02X}"));
        }
    }
    salida
}

/// El codigo de una ruta: cada segmento, con las barras enteras.
fn codificar_segmentos(ruta: &str) -> String {
    ruta.split('/').map(codificar).collect::<Vec<_>>().join("/")
}

/// El cuaderno: las memorias y las lineas que no se pudieron leer.
#[derive(Debug, Clone, Default)]
pub struct Cuaderno {
    /// Las memorias, en el orden del archivo.
    pub memorias: Vec<Memoria>,
    /// Cuantas lineas se saltaron por no ser una memoria.
    pub descartadas: usize,
}

/// Lee el cuaderno: una memoria por linea.
///
/// Una linea que no se puede leer no tapa el archivo: se salta y se cuenta.
pub fn leer(texto: &str) -> Cuaderno {
    let mut cuaderno = Cuaderno::default();
    for linea in texto.lines() {
        let linea = linea.trim();
        if linea.is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(linea) {
            Ok(valor) => match memoria_de(&valor) {
                Some(memoria) => cuaderno.memorias.push(memoria),
                None => cuaderno.descartadas += 1,
            },
            Err(_) => cuaderno.descartadas += 1,
        }
    }
    cuaderno
}

/// La memoria de un JSON: sin `project`, `kind`, `title` y `content` no hay
/// memoria.
fn memoria_de(valor: &Value) -> Option<Memoria> {
    let project = valor.get("project")?.as_str()?.to_string();
    let kind = valor.get("kind")?.as_str()?.to_string();
    let title = valor.get("title")?.as_str()?.to_string();
    let content = valor.get("content")?.as_str()?.to_string();
    Some(Memoria {
        project,
        kind,
        title,
        content,
        tags: texto_opcional(valor, "tags"),
        author: texto_opcional(valor, "author"),
        at: texto_opcional(valor, "at"),
    })
}

/// Un texto del JSON, si esta.
fn texto_opcional(valor: &Value, clave: &str) -> String {
    valor
        .get(clave)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// La sesion que llama: quien es y que proyectos ve.
#[derive(Debug, Clone)]
pub struct Sesion {
    /// El rol de quien llama: `oas`, `cag` o `persona`.
    pub rol: String,
    /// La identidad estable: el nombre del agente o el id de Discord.
    pub identidad: String,
    /// Los proyectos donde lo compartido es suyo.
    pub proyectos: Vec<String>,
    /// Si es un agente de la organizacion: ve el cuaderno entero.
    ///
    /// Un agente pertenece a la organizacion, y la organizacion es duena del
    /// cuaderno. Una persona ve solo los proyectos donde esta.
    pub organizacion: bool,
}

impl Sesion {
    /// La sesion de quien llama, segun el actor de la sesion.
    pub async fn de_actor(store: &Store, actor: &tickets::Actor) -> Result<Sesion, String> {
        if actor.role == "auto" {
            return Err("el rol «auto» no es una sesión de memoria".to_string());
        }
        if actor.role == "persona" && actor.id.as_deref().unwrap_or_default().is_empty() {
            return Err("la sesión de una persona necesita su identidad".to_string());
        }
        let ctx = tickets::Contexto::nuevo(store, actor.clone()).await?;
        Ok(Sesion::de_contexto(&ctx))
    }

    /// La sesion, desde el contexto con el roster.
    ///
    /// Los proyectos de la sesion salen del roster: una persona tiene los
    /// proyectos donde esta; un agente tiene los de la organizacion, que es
    /// lo que administra.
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
            organizacion: ctx.actor.role != "persona",
        }
    }
}

/// Las memorias que quien llama puede ver.
///
/// El filtro lo aplica el Core, nunca el cliente: las memorias de los
/// proyectos donde no esta quien llama no existen para ella. Una memoria sin
/// proyecto es de la organizacion: la ven todos.
pub fn visibles(memorias: &[Memoria], sesion: &Sesion) -> Vec<Memoria> {
    memorias
        .iter()
        .filter(|memoria| {
            sesion.organizacion
                || memoria.project.is_empty()
                || sesion.proyectos.contains(&memoria.project)
        })
        .cloned()
        .collect()
}

/// Las memorias que matchean con el texto.
///
/// Cada palabra del texto tiene que aparecer en el titulo, el contenido o las
/// etiquetas. Sin texto: todas.
pub fn buscar(memorias: &[Memoria], texto: &str) -> Vec<Memoria> {
    let palabras: Vec<String> = texto
        .split_whitespace()
        .map(|palabra| palabra.to_lowercase())
        .collect();
    memorias
        .iter()
        .filter(|memoria| {
            let texto = memoria.texto();
            palabras
                .iter()
                .all(|palabra| texto.contains(palabra.as_str()))
        })
        .cloned()
        .collect()
}

/// La consulta: lo que se leyo, lo que se vio y de donde salio.
#[derive(Debug, Clone)]
pub struct Consulta {
    /// Las memorias que matchean, de la mas nueva a la mas vieja.
    pub memorias: Vec<Memoria>,
    /// De donde salio: el repositorio.
    pub repo: String,
    /// De donde salio: la rama.
    pub rama: String,
    /// De donde salio: la plataforma.
    pub plataforma: String,
    /// De donde salio: el archivo.
    pub ruta: String,
    /// Cuantas lineas del cuaderno no se pudieron leer.
    pub descartadas: usize,
}

/// La consulta completa: filtra lo visible, busca el texto y ordena.
///
/// El filtro de proyecto lo aplica el dominio: si quien llama pide uno que no
/// es suyo, la consulta se rechaza.
pub fn consultar(
    repo: &Repositorio,
    sesion: &Sesion,
    texto: &str,
    proyecto: Option<&str>,
    kind: Option<&str>,
    limite: usize,
    cuaderno: &str,
) -> Result<Consulta, String> {
    if let Some(proyecto) = proyecto {
        if !sesion.organizacion && !sesion.proyectos.iter().any(|propio| propio == proyecto) {
            return Err(format!(
                "no perteneces al proyecto «{proyecto}»: ese filtro no es tuyo"
            ));
        }
    }
    let leido = leer(cuaderno);
    let mut memorias = visibles(&leido.memorias, sesion);
    if let Some(proyecto) = proyecto {
        memorias.retain(|memoria| memoria.project == proyecto);
    }
    if let Some(kind) = kind {
        memorias.retain(|memoria| memoria.kind == kind);
    }
    let mut memorias = buscar(&memorias, texto);
    memorias.sort_by(|a, b| b.at.cmp(&a.at));
    let limite = limite.clamp(1, 200);
    Ok(Consulta {
        memorias: memorias.into_iter().take(limite).collect(),
        repo: repo.repo.clone(),
        rama: repo.branch.clone(),
        plataforma: repo.platform.clone(),
        ruta: repo.path.clone(),
        descartadas: leido.descartadas,
    })
}

/// Baja el cuaderno del repositorio: el texto crudo.
///
/// Si la plataforma no lo da crudo y lo manda en base64, se decodifica a
/// mano: no hacen falta dependencias nuevas.
pub async fn bajar(repo: &Repositorio) -> Result<String, String> {
    let url = repo.url()?;
    // La peticion sale por el cliente del runtime: en el binario es `ureq`,
    // en el Worker es la Fetch API.
    let respuesta = super::store::cliente()
        .pedir(super::store::PeticionHttp {
            metodo: "GET",
            url: &url,
            cabeceras: repo.cabeceras(),
            cuerpo: None,
        })
        .await
        .map_err(|e| format!("no se pudo leer {ARCHIVO} de {}: {e}", repo.repo))?;
    if !(200..300).contains(&respuesta.estado) {
        return Err(format!(
            "la plataforma respondió {} al pedir {url}",
            respuesta.estado
        ));
    }
    Ok(contenido_crudo(&respuesta.cuerpo))
}

/// El contenido crudo: si la plataforma lo mando en base64, se decodifica.
fn contenido_crudo(cuerpo: &str) -> String {
    let Ok(valor) = serde_json::from_str::<Value>(cuerpo.trim()) else {
        return cuerpo.to_string();
    };
    let es_base64 = valor.get("encoding").and_then(Value::as_str) == Some("base64");
    match (es_base64, valor.get("content").and_then(Value::as_str)) {
        (true, Some(contenido)) => {
            decodificar_base64(contenido).unwrap_or_else(|_| cuerpo.to_string())
        }
        _ => cuerpo.to_string(),
    }
}

/// El base64 de ahi: se decodifica a mano, sin dependencias.
///
/// El alfabeto es el de siempre, con los espacios y el relleno de `=`saltados.
fn decodificar_base64(texto: &str) -> Result<String, String> {
    let mut salida: Vec<u8> = Vec::new();
    let mut acumulado: u32 = 0;
    let mut bits: u32 = 0;
    for caracter in texto.chars() {
        if caracter.is_whitespace() || caracter == '=' {
            continue;
        }
        let valor =
            valor_de_base64(caracter).ok_or_else(|| format!("base64 inválido: {caracter}"))?;
        acumulado = ((acumulado << 6) | valor) & 0x00ff_ffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            salida.push(((acumulado >> bits) & 0xff) as u8);
        }
    }
    String::from_utf8(salida).map_err(|e| format!("el base64 no es texto UTF-8: {e}"))
}

/// El valor de un caracter del alfabeto base64.
fn valor_de_base64(caracter: char) -> Option<u32> {
    match caracter {
        'A'..='Z' => Some(caracter as u32 - 'A' as u32),
        'a'..='z' => Some(caracter as u32 - 'a' as u32 + 26),
        '0'..='9' => Some(caracter as u32 - '0' as u32 + 52),
        '+' => Some(62),
        '/' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Una linea de memoria, tal como la escribe el agente.
    fn linea(proyecto: &str, kind: &str, titulo: &str, contenido: &str, at: &str) -> String {
        json!({
            "project": proyecto,
            "kind": kind,
            "title": titulo,
            "content": contenido,
            "tags": "memoria",
            "author": "cag",
            "at": at,
        })
        .to_string()
    }

    /// Un cuaderno con tres memorias: de dos proyectos y una de la
    /// organizacion.
    fn cuaderno() -> String {
        [
            linea(
                "alpha",
                "decision",
                "La memoria vive en el repo",
                "El cuaderno es un archivo JSONL en git.",
                "2026-12-17T10:00:00Z",
            ),
            linea(
                "beta",
                "convencion",
                "Los comentarios en espanol",
                "El codigo se comenta en espanol.",
                "2026-12-18T10:00:00Z",
            ),
            linea(
                "",
                "traspaso",
                "El traspaso de la semana",
                "Lo que el otro agente tiene que saber.",
                "2026-12-19T10:00:00Z",
            ),
        ]
        .join("\n")
    }

    /// Una sesion de persona: los proyectos que se le pasan.
    fn sesion(proyectos: &[&str]) -> Sesion {
        Sesion {
            rol: "persona".to_string(),
            identidad: "111".to_string(),
            proyectos: proyectos.iter().map(|p| p.to_string()).collect(),
            organizacion: false,
        }
    }

    /// Una sesion de agente: ve el cuaderno entero.
    fn agente() -> Sesion {
        Sesion {
            rol: "cag".to_string(),
            identidad: "cag".to_string(),
            proyectos: Vec::new(),
            organizacion: true,
        }
    }

    /// El repositorio de la organizacion.
    fn repo() -> Repositorio {
        Repositorio {
            platform: "github".to_string(),
            repo: "acme/prim".to_string(),
            path: ARCHIVO.to_string(),
            branch: RAMA_POR_DEFECTO.to_string(),
            token: "secreto".to_string(),
            base: String::new(),
        }
    }

    // -----------------------------------------------------------------------
    // La linea y el cuaderno.
    // -----------------------------------------------------------------------

    #[test]
    fn el_cuaderno_se_lee_linea_por_linea() {
        let leido = leer(&cuaderno());
        assert_eq!(leido.memorias.len(), 3);
        assert_eq!(leido.descartadas, 0);
        assert_eq!(leido.memorias[0].project, "alpha");
        assert_eq!(leido.memorias[0].kind, "decision");
        assert_eq!(leido.memorias[0].author, "cag");
        assert_eq!(leido.memorias[2].project, "");
    }

    #[test]
    fn una_linea_rota_no_tapa_el_cuaderno() {
        let texto = format!(
            "{}\nesto no es json\n{{}}\n",
            linea("alpha", "decision", "T", "C", "2026-12-17T10:00:00Z")
        );
        let leido = leer(&texto);
        assert_eq!(leido.memorias.len(), 1);
        assert_eq!(leido.descartadas, 2);
    }

    // -----------------------------------------------------------------------
    // El filtro: lo que quien llama puede ver.
    // -----------------------------------------------------------------------

    #[test]
    fn una_persona_solo_ve_los_proyectos_suyos() {
        let leido = leer(&cuaderno());
        let visibles = visibles(&leido.memorias, &sesion(&["alpha"]));
        assert_eq!(visibles.len(), 2);
        // La de alpha y la de la organizacion.
        assert_eq!(visibles[0].project, "alpha");
        assert_eq!(visibles[1].project, "");
    }

    #[test]
    fn un_agente_ve_el_cuaderno_entero() {
        let leido = leer(&cuaderno());
        let visibles = visibles(&leido.memorias, &agente());
        assert_eq!(visibles.len(), 3);
    }

    #[test]
    fn el_filtro_de_proyecto_lo_aplica_el_core() {
        let error = consultar(
            &repo(),
            &sesion(&["alpha"]),
            "",
            Some("beta"),
            None,
            10,
            &cuaderno(),
        )
        .expect_err("el filtro deberia estar rechazado");
        assert!(error.contains("beta"), "{error}");
    }

    // -----------------------------------------------------------------------
    // La busqueda.
    // -----------------------------------------------------------------------

    #[test]
    fn la_busqueda_encuentra_por_texto() {
        let leido = leer(&cuaderno());
        let encontradas = buscar(&leido.memorias, "JSONL");
        assert_eq!(encontradas.len(), 1);
        assert_eq!(encontradas[0].title, "La memoria vive en el repo");
    }

    #[test]
    fn la_busqueda_exige_todas_las_palabras() {
        let leido = leer(&cuaderno());
        let encontradas = buscar(&leido.memorias, "memoria jsonl");
        assert_eq!(encontradas.len(), 1);
        assert!(buscar(&leido.memorias, "memoria inexistente").is_empty());
    }

    #[test]
    fn la_consulta_devuelve_las_memorias_y_de_donde_salieron() {
        let consulta = consultar(
            &repo(),
            &sesion(&["alpha", "beta"]),
            "",
            None,
            None,
            10,
            &cuaderno(),
        )
        .expect("consulta");
        assert_eq!(consulta.memorias.len(), 3);
        // De la mas nueva a la mas vieja.
        assert_eq!(consulta.memorias[0].at, "2026-12-19T10:00:00Z");
        assert_eq!(consulta.repo, "acme/prim");
        assert_eq!(consulta.rama, "main");
        assert_eq!(consulta.plataforma, "github");
    }

    #[test]
    fn la_consulta_filtra_por_tipo() {
        let consulta = consultar(
            &repo(),
            &sesion(&["alpha", "beta"]),
            "",
            None,
            Some("decision"),
            10,
            &cuaderno(),
        )
        .expect("consulta");
        assert_eq!(consulta.memorias.len(), 1);
        assert_eq!(consulta.memorias[0].kind, "decision");
    }

    // -----------------------------------------------------------------------
    // La plataforma: la URL, las cabeceras y el cuerpo.
    // -----------------------------------------------------------------------

    #[test]
    fn la_url_de_github_pide_el_archivo_crudo() {
        let url = repo().url().expect("url");
        assert_eq!(
            url,
            "https://api.github.com/repos/acme/prim/contents/memoria.jsonl?ref=main"
        );
    }

    #[test]
    fn la_url_de_gitlab_pide_el_archivo_crudo() {
        let mut repo = repo();
        repo.platform = "gitlab".to_string();
        let url = repo.url().expect("url");
        assert_eq!(
            url,
            "https://gitlab.com/api/v4/projects/acme%2Fprim/repository/files/memoria.jsonl/raw?ref=main"
        );
    }

    #[test]
    fn la_url_de_codeberg_pide_el_archivo_crudo() {
        let mut repo = repo();
        repo.platform = "codeberg".to_string();
        let url = repo.url().expect("url");
        assert_eq!(
            url,
            "https://codeberg.org/api/v1/repos/acme/prim/contents/memoria.jsonl?ref=main"
        );
    }

    #[test]
    fn el_token_va_en_la_cabecera_y_no_en_la_url() {
        let repo = repo();
        let cabeceras = repo.cabeceras();
        assert!(repo.url().expect("url").contains("secreto") == false);
        let autorizacion = cabeceras
            .iter()
            .find(|(nombre, _)| *nombre == "Authorization")
            .map(|(_, valor)| valor.clone())
            .expect("la cabecera de autorizacion");
        assert_eq!(autorizacion, "Bearer secreto");
        assert!(cabeceras
            .iter()
            .any(|(nombre, valor)| *nombre == "Accept" && valor.contains("raw")));
    }

    #[test]
    fn una_plataforma_desconocida_se_rechaza() {
        let mut repo = repo();
        repo.platform = "bitbucket".to_string();
        let error = repo
            .url()
            .expect_err("la plataforma deberia estar rechazada");
        assert!(error.contains("bitbucket"), "{error}");
    }

    // -----------------------------------------------------------------------
    // La lectura de verdad: el servidor de mentira.
    // -----------------------------------------------------------------------

    /// Un servidor HTTP de mentira: devuelve un cuerpo y anota la peticion.
    fn servidor(cuerpo: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let escucha =
            std::net::TcpListener::bind("127.0.0.1:0").expect("no se pudo abrir el puerto");
        let puerto = escucha
            .local_addr()
            .expect("no se pudo leer el puerto")
            .port();
        let manejador = std::thread::spawn(move || {
            let (mut flujo, _) = escucha.accept().expect("no se pudo aceptar");
            let mut peticion = Vec::new();
            let mut buffer = [0u8; 1024];
            loop {
                let leidos = flujo.read(&mut buffer).expect("no se pudo leer");
                if leidos == 0 {
                    break;
                }
                peticion.extend_from_slice(&buffer[..leidos]);
                if peticion.windows(4).any(|ventana| ventana == b"\r\n\r\n") {
                    break;
                }
            }
            let respuesta = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
                cuerpo.len()
            );
            let _ = flujo.write_all(respuesta.as_bytes());
            String::from_utf8_lossy(&peticion).to_string()
        });
        (format!("http://127.0.0.1:{puerto}"), manejador)
    }

    #[test]
    fn el_cuaderno_se_baja_crudo() {
        let texto =
            "{\"project\":\"alpha\",\"kind\":\"decision\",\"title\":\"T\",\"content\":\"C\"}\n";
        let (base, manejador) = servidor(texto);
        let mut repo = repo();
        repo.base = base;
        let cuerpo = crate::bloquear(bajar(&repo)).expect("baja");
        assert_eq!(cuerpo, texto);
        let peticion = manejador.join().expect("el servidor");
        assert!(
            peticion.contains("/repos/acme/prim/contents/memoria.jsonl"),
            "{peticion}"
        );
        assert!(peticion.contains("Bearer secreto"), "{peticion}");
    }

    #[test]
    fn un_cuaderno_en_base64_se_decodifica() {
        let (base, manejador) = servidor("{\"content\":\"eyJwcm9qZWN0IjoiYWxwaGEiLCJraW5kIjoiZGVjaXNpb24iLCJ0aXRsZSI6IlQiLCJjb250ZW50IjoiQyIsInRhZ3MiOiIiLCJhdXRob3IiOiJjYWciLCJhdCI6IjIwMjYtMTItMTdUMDA6MDA6MDBaIn0=\",\"encoding\":\"base64\"}");
        let mut repo = repo();
        repo.base = base;
        let cuerpo = crate::bloquear(bajar(&repo)).expect("baja");
        let leido = leer(&cuerpo);
        assert_eq!(leido.memorias.len(), 1);
        assert_eq!(leido.memorias[0].project, "alpha");
        manejador.join().expect("el servidor");
    }
}
