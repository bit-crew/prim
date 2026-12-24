//! La configuracion de la organizacion: los roles, los equipos, los proyectos,
//! el PO, las skills propias y el tema visual.
//!
//! El Core la lee y la valida. Es la capa de la empresa: lo que cada empresa
//! cambia sin tocar el canon.
//!
//! El archivo es **JSON**: la variable `PRIM_ORG_CONFIG` dice donde esta; si no
//! esta, el lugar de siempre es `~/.config/prim/org.json`.
//!
//! La regla que manda: la empresa puede **endurecer** el canon (mas
//! aprobaciones, mas restricciones, su estilo), nunca aflojarlo. El validador
//! rechaza lo que contradice una garantia del canon y dice cual: las
//! garantias son las del modelo de tickets (`domain::tickets`).
//!
//! Las preferencias personales no pasan por aca: las reglas viven en el Core y
//! se validan aca. Un tema, una skill o una preferencia personal nunca
//! pueden debilitar una garantia.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::domain::tickets::{RIESGOS, TIPOS};

/// La variable que dice donde esta el archivo de la organizacion.
pub const VARIABLE: &str = "PRIM_ORG_CONFIG";

/// El lugar de siempre, relativo al home: `.config/prim/org.json`.
pub const RUTA_RELATIVA: &str = ".config/prim/org.json";

// --- Las garantias del canon ------------------------------------------------
//
// Cada garantia es el nombre de una regla que la empresa no puede aflojar.
// El nombre va en el rechazo: el que configuro tiene que saber que regla
// rompio, no solo que el archivo esta malo.

/// La aprobacion la hace una persona (o el OAS, en lo que la politica le
/// deja). Ningun agente la aprueba.
pub const GARANTIA_APROBACION: &str = "aprobacion: la hace una persona";
/// El codigo y la infra los aprueba siempre una persona: nunca solo.
pub const GARANTIA_AUTOAPROBACION: &str =
    "aprobacion: el codigo y la infra los aprueba una persona";
/// El canon pide al menos una aprobacion.
pub const GARANTIA_APROBACIONES: &str = "aprobacion: al menos una aprobacion";
/// El tema del canon: sin sombras, sin degradados, sin radios.
pub const GARANTIA_TEMA_FORMAS: &str = "tema: sin sombras, sin degradados, sin radios";
/// La paleta tiene los cinco roles del canon.
pub const GARANTIA_TEMA_PALETA: &str = "tema: la paleta tiene los cinco roles";
/// Lo que la configuracion declara existe: un rol, un equipo, un proyecto.
pub const GARANTIA_DECLARACION: &str = "configuracion: lo que se declara existe";
/// La plataforma del repositorio es una de las que el Core sabe leer.
pub const GARANTIA_GOP_PLATAFORMA: &str =
    "configuracion: la plataforma del repositorio es una de las soportadas";

/// Los roles de una paleta: los que usa el material visual.
pub const ROLES_DE_PALETA: [&str; 5] = ["background", "surface", "text", "muted", "accent"];

/// Un rechazo: que garantia se rompio y por que.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rechazo {
    /// La garantia del canon que la configuracion contradice.
    pub garantia: &'static str,
    /// El detalle: que fue lo que se declaro.
    pub detalle: String,
}

impl Rechazo {
    /// Un rechazo de una garantia.
    pub fn nuevo(garantia: &'static str, detalle: impl Into<String>) -> Rechazo {
        Rechazo {
            garantia,
            detalle: detalle.into(),
        }
    }

    /// La linea que el usuario lee: la garantia y el detalle.
    pub fn mensaje(&self) -> String {
        format!("[{}] {}", self.garantia, self.detalle)
    }
}

// --- La configuracion -------------------------------------------------------

/// La configuracion de la organizacion, tal como la declara el archivo.
///
/// Lo que no esta declarado, no esta: los campos que faltan toman el valor
/// por defecto y el archivo no se rechaza por eso.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    /// El nombre de la empresa.
    pub org: String,
    /// Lo que el agente necesita de la organizacion.
    pub agent: Agente,
    /// Los roles de la empresa.
    pub roles: Vec<Rol>,
    /// Los equipos, con su lider.
    pub teams: Vec<Equipo>,
    /// Los proyectos, con su PO y sus miembros.
    pub projects: Vec<Proyecto>,
    /// Lo que endurece la politica de aprobacion.
    pub approval: Aprobacion,
    /// Lo que el OAS puede aprobar solo.
    pub auto_approve: Vec<AprobacionAutomatica>,
    /// Las skills propias de la empresa.
    pub skills: Skills,
    /// El tema visual de la empresa.
    pub theme: Option<Tema>,
    /// El repositorio de la organizacion: donde vive el cuaderno de la memoria.
    pub gop: Gop,
}

/// El repositorio de la organizacion: la plataforma y el cuaderno.
///
/// Lo declara la empresa: donde vive el cuaderno de la memoria compartida y
/// con que token se lee.
///
/// El token es un secreto: no se imprime, no viaja en la URL y no se escribe
/// en ningun receipt. El archivo que lo declara tiene que ser solo del dueno
/// (permisos 0600): el validador lo rechaza si no lo es.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Gop {
    /// La plataforma: `github`, `gitlab` o `codeberg`.
    pub platform: String,
    /// El repositorio: `dueno/nombre`.
    pub repo: String,
    /// El camino del cuaderno dentro del repositorio.
    pub path: String,
    /// La rama donde vive el cuaderno.
    pub branch: String,
    /// El token de lectura del repositorio.
    pub token: String,
    /// La base de la API, si se declara: una plataforma propia.
    pub url: String,
}

impl std::fmt::Debug for Gop {
    /// El token no se imprime: un `Debug` no es un lugar para un secreto.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gop")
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
            .field("url", &self.url)
            .finish()
    }
}

/// Lo que la organizacion le da al agente.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Agente {
    /// El repositorio con las instrucciones fijas del agente
    /// (`agent.steering`). Vacio: el agente usa las suyas.
    pub steering: String,
}

/// Un rol de la empresa.
#[derive(Debug, Clone, Deserialize)]
pub struct Rol {
    /// El identificador del rol (`po`, `tech_lead`).
    pub id: String,
    /// `persona` o `agente`. Solo las personas pueden aprobar.
    #[serde(default)]
    pub kind: String,
    /// El nombre del rol, para mostrarlo.
    #[serde(default)]
    pub title: String,
}

impl Rol {
    /// Si el rol es de una persona.
    pub fn es_persona(&self) -> bool {
        self.kind == "persona"
    }
}

/// Un equipo de la empresa.
#[derive(Debug, Clone, Deserialize)]
pub struct Equipo {
    /// El identificador del equipo.
    pub id: String,
    /// El rol del lider del equipo.
    #[serde(default)]
    pub lead: String,
    /// Los roles del equipo.
    #[serde(default)]
    pub members: Vec<String>,
}

/// Un proyecto de la empresa.
#[derive(Debug, Clone, Deserialize)]
pub struct Proyecto {
    /// El identificador del proyecto.
    pub id: String,
    /// El rol del PO del proyecto.
    #[serde(default)]
    pub po: String,
    /// Los roles del proyecto.
    #[serde(default)]
    pub members: Vec<String>,
}

/// Lo que la empresa endurece de la politica de aprobacion.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Aprobacion {
    /// Que rol aprueba cada tipo de ticket.
    pub by_kind: BTreeMap<String, Vec<String>>,
    /// Cuantas aprobaciones hacen falta, por tipo.
    pub required: BTreeMap<String, usize>,
}

/// Lo que el OAS puede aprobar solo.
#[derive(Debug, Clone, Deserialize)]
pub struct AprobacionAutomatica {
    /// El tipo de ticket.
    pub kind: String,
    /// El riesgo.
    pub risk: String,
}

/// Las skills propias de la empresa.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Skills {
    /// De donde se leen: la carpeta con una carpeta por skill.
    pub dir: String,
    /// Los nombres de las skills de la empresa.
    pub names: Vec<String>,
}

/// El tema visual de la empresa: la paleta y las fuentes.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Tema {
    /// Las fuentes.
    pub font: Fuente,
    /// Las paletas, por nombre (`light`, `dark`).
    pub palettes: BTreeMap<String, Paleta>,
    /// Las formas.
    pub shape: Formas,
}

/// Las fuentes del tema.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Fuente {
    /// La familia de la marca.
    pub family: String,
    /// La pila de monospace del sistema.
    pub fallback: String,
    /// El archivo de la fuente, relativo al theme.
    pub regular: Option<String>,
}

/// Una paleta: un color por rol.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Paleta {
    /// El fondo del lienzo.
    pub background: String,
    /// El relleno de las formas.
    pub surface: String,
    /// El texto principal.
    pub text: String,
    /// El texto secundario.
    pub muted: String,
    /// El color de acento.
    pub accent: String,
}

/// Las formas: lo que el canon no permite.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Formas {
    /// El radio de las esquinas.
    pub radius: u32,
    /// Si se permiten sombras.
    pub shadow: bool,
    /// Si se permiten degradados.
    pub gradient: bool,
}

// --- Leer y validar ---------------------------------------------------------

/// Donde esta el archivo de la organizacion.
///
/// La variable manda; si no esta, el lugar de siempre: `~/.config/prim/org.json`.
pub fn ruta() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(VARIABLE) {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    Some(crate::domain::store::dirs_home()?.join(RUTA_RELATIVA))
}

/// Lee el archivo de la organizacion.
///
/// Sin archivo: la configuracion vacia (una empresa recien creada no tiene
/// nada que declarar). Con archivo ilegible o invalido: el error, que dice
/// que pasa.
pub fn cargar() -> Result<Configuracion, String> {
    let Some(path) = ruta() else {
        return Ok(Configuracion::default());
    };
    if !path.is_file() {
        return Ok(Configuracion::default());
    }
    leer(&path)
}

/// Lee un archivo de configuracion concreto.
pub fn leer(path: &std::path::Path) -> Result<Configuracion, String> {
    let texto = std::fs::read_to_string(path)
        .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    let config: Configuracion = serde_json::from_str(&texto)
        .map_err(|e| format!("{} no es una configuracion valida: {e}", path.display()))?;
    config.verificar_permisos(path)?;
    Ok(config)
}

/// La configuracion effective: la que se lee y la que se valida.
///
/// Devuelve la configuracion y los rechazos. Un rechazo no es un error de
/// ejecucion: la configuracion se muestra igual, con el motivo del rechazo.
pub fn efectiva() -> (Configuracion, Vec<Rechazo>) {
    match cargar() {
        Ok(config) => {
            let rechazos = config.validar();
            (config, rechazos)
        }
        Err(mensaje) => (
            Configuracion::default(),
            vec![Rechazo::nuevo(
                "configuracion: el archivo se puede leer",
                mensaje,
            )],
        ),
    }
}

impl Configuracion {
    /// Valida la configuracion contra las garantias del canon.
    ///
    /// Devuelve lo que contradice una garantia. Si no devuelve nada, la
    /// configuracion es valida: la empresa endurecio el canon, no lo aflojo.
    pub fn validar(&self) -> Vec<Rechazo> {
        let mut rechazos = Vec::new();
        self.validar_roles(&mut rechazos);
        self.validar_equipos(&mut rechazos);
        self.validar_proyectos(&mut rechazos);
        self.validar_aprobaciones(&mut rechazos);
        self.validar_auto_aprobacion(&mut rechazos);
        self.validar_tema(&mut rechazos);
        self.validar_gop(&mut rechazos);
        rechazos
    }

    /// El repositorio: la plataforma tiene que ser una de las que el Core
    /// sabe leer.
    fn validar_gop(&self, rechazos: &mut Vec<Rechazo>) {
        let platform = self.gop.platform.trim();
        if platform.is_empty() {
            return;
        }
        if !crate::domain::memoria::PLATAFORMAS.contains(&platform) {
            rechazos.push(Rechazo::nuevo(
                GARANTIA_GOP_PLATAFORMA,
                format!(
                    "la plataforma \"{platform}\" del repositorio no es una de las soportadas ({})",
                    crate::domain::memoria::PLATAFORMAS.join(", ")
                ),
            ));
        }
    }

    /// El archivo con el token de lectura tiene que ser solo del dueno.
    ///
    /// Un secreto que puede leer cualquiera no es un secreto. Sin token, el
    /// archivo puede tener los permisos que quiera.
    #[cfg(unix)]
    fn verificar_permisos(&self, path: &std::path::Path) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        if self.gop.token.trim().is_empty() {
            return Ok(());
        }
        let permisos = std::fs::metadata(path)
            .map_err(|e| format!("no se pudo leer los permisos de {}: {e}", path.display()))?
            .permissions()
            .mode()
            & 0o777;
        if permisos & 0o077 != 0 || permisos & 0o400 == 0 {
            return Err(format!(
                "{} tiene el token de lectura y esta en {permisos:o}: tiene que ser 600, solo del dueno",
                path.display()
            ));
        }
        Ok(())
    }

    /// Los permisos del archivo: en los sistemas que no los tienen, no hay
    /// nada que verificar.
    #[cfg(not(unix))]
    fn verificar_permisos(&self, _path: &std::path::Path) -> Result<(), String> {
        Ok(())
    }

    /// Los roles: cada uno es de una persona o de un agente.
    fn validar_roles(&self, rechazos: &mut Vec<Rechazo>) {
        for rol in &self.roles {
            if rol.kind != "persona" && rol.kind != "agente" {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACION,
                    format!(
                        "el rol \"{}\" tiene un tipo desconocido (\"{}\"): tiene que ser persona o agente",
                        rol.id, rol.kind
                    ),
                ));
            }
        }
    }

    /// Los equipos: su lider es un rol declarado.
    fn validar_equipos(&self, rechazos: &mut Vec<Rechazo>) {
        for equipo in &self.teams {
            if !equipo.lead.is_empty() && self.busca_rol(&equipo.lead).is_none() {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_DECLARACION,
                    format!(
                        "el lider del equipo \"{}\" (\"{}\") no esta entre los roles de la empresa",
                        equipo.id, equipo.lead
                    ),
                ));
            }
        }
    }

    /// Los proyectos: su PO es un rol de persona.
    fn validar_proyectos(&self, rechazos: &mut Vec<Rechazo>) {
        for proyecto in &self.projects {
            if proyecto.po.is_empty() {
                continue;
            }
            match self.busca_rol(&proyecto.po) {
                None => rechazos.push(Rechazo::nuevo(
                    GARANTIA_DECLARACION,
                    format!(
                        "el PO del proyecto \"{}\" (\"{}\") no esta entre los roles de la empresa",
                        proyecto.id, proyecto.po
                    ),
                )),
                Some(rol) if !rol.es_persona() => rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACION,
                    format!(
                        "el PO del proyecto \"{}\" es el rol \"{}\", que no es una persona",
                        proyecto.id, rol.id
                    ),
                )),
                Some(_) => {}
            }
        }
    }

    /// La politica de aprobacion: endurecer si, aflojar nunca.
    ///
    /// Lo que la empresa puede decir es quien aprueba cada tipo de ticket y
    /// cuantas aprobaciones hacen falta. Lo que no puede decir es que un
    /// agente apruebe, ni que un tipo no pida ninguna aprobacion.
    fn validar_aprobaciones(&self, rechazos: &mut Vec<Rechazo>) {
        for (tipo, roles) in &self.approval.by_kind {
            if !TIPOS.contains(&tipo.as_str()) {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACION,
                    format!("el tipo \"{tipo}\" no es un tipo del canon"),
                ));
                continue;
            }
            if roles.is_empty() {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACIONES,
                    format!("el tipo \"{tipo}\" no tiene quien lo apruebe"),
                ));
            }
            for rol in roles {
                match self.busca_rol(rol) {
                    None => rechazos.push(Rechazo::nuevo(
                        GARANTIA_DECLARACION,
                        format!(
                            "el rol \"{rol}\" aprueba el tipo \"{tipo}\" y no esta entre los roles de la empresa"
                        ),
                    )),
                    Some(declarado) if !declarado.es_persona() => rechazos.push(Rechazo::nuevo(
                        GARANTIA_APROBACION,
                        format!(
                            "el rol \"{rol}\" aprueba el tipo \"{tipo}\" y no es una persona: la aprueba una persona"
                        ),
                    )),
                    Some(_) => {}
                }
            }
        }
        for (tipo, cantidad) in &self.approval.required {
            if !TIPOS.contains(&tipo.as_str()) {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACION,
                    format!("el tipo \"{tipo}\" no es un tipo del canon"),
                ));
                continue;
            }
            if *cantidad == 0 {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACIONES,
                    format!("el tipo \"{tipo}\" pide 0 aprobaciones: el canon pide al menos una"),
                ));
                continue;
            }
            let aprobadores = self.approval.by_kind.get(tipo).map(Vec::len).unwrap_or(0);
            if *cantidad > aprobadores {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_APROBACIONES,
                    format!(
                        "el tipo \"{tipo}\" pide {cantidad} aprobaciones y hay {aprobadores} aprobadores"
                    ),
                ));
            }
        }
    }

    /// Lo que el OAS aprueba solo: el codigo y la infra, nunca.
    fn validar_auto_aprobacion(&self, rechazos: &mut Vec<Rechazo>) {
        for entrada in &self.auto_approve {
            if !TIPOS.contains(&entrada.kind.as_str()) {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_AUTOAPROBACION,
                    format!("el tipo \"{}\" no es un tipo del canon", entrada.kind),
                ));
                continue;
            }
            if !RIESGOS.contains(&entrada.risk.as_str()) {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_AUTOAPROBACION,
                    format!("el riesgo \"{}\" no es un riesgo del canon", entrada.risk),
                ));
            }
            if entrada.kind == "codigo" || entrada.kind == "infra" {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_AUTOAPROBACION,
                    format!(
                        "el OAS no puede aprobar solo un ticket de \"{}\": lo aprueba una persona",
                        entrada.kind
                    ),
                ));
            }
        }
    }

    /// El tema de la empresa: la paleta completa y las formas del canon.
    fn validar_tema(&self, rechazos: &mut Vec<Rechazo>) {
        let Some(tema) = &self.theme else {
            return;
        };
        for (nombre, paleta) in &tema.palettes {
            let mut malos: Vec<&str> = Vec::new();
            for rol in ROLES_DE_PALETA {
                let color = match rol {
                    "background" => &paleta.background,
                    "surface" => &paleta.surface,
                    "text" => &paleta.text,
                    "muted" => &paleta.muted,
                    _ => &paleta.accent,
                };
                if !es_color(color) {
                    malos.push(rol);
                }
            }
            if !malos.is_empty() {
                rechazos.push(Rechazo::nuevo(
                    GARANTIA_TEMA_PALETA,
                    format!(
                        "la paleta \"{nombre}\" no tiene los cinco roles del canon ({} sin color valido)",
                        malos.join(", ")
                    ),
                ));
            }
        }
        if tema.shape.radius != 0 || tema.shape.shadow || tema.shape.gradient {
            rechazos.push(Rechazo::nuevo(
                GARANTIA_TEMA_FORMAS,
                "el tema de la empresa no puede pedir sombras, degradados ni radios",
            ));
        }
    }

    /// El rol con ese identificador, si esta declarado.
    pub fn busca_rol(&self, id: &str) -> Option<&Rol> {
        self.roles.iter().find(|rol| rol.id == id)
    }

    /// El repositorio de steering que declara la organizacion.
    pub fn steering(&self) -> Option<&str> {
        let steering = self.agent.steering.trim();
        (!steering.is_empty()).then_some(steering)
    }
}

/// Si el texto es un color hexadecimal de seis digitos.
fn es_color(texto: &str) -> bool {
    let texto = texto.trim();
    texto.len() == 7 && texto.starts_with('#') && texto[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una configuracion de empresa, valida.
    fn valida() -> &'static str {
        r##"{
          "org": "acme",
          "agent": { "steering": "acme/agent.git" },
          "roles": [
            { "id": "po", "kind": "persona", "title": "Product Owner" },
            { "id": "tech_lead", "kind": "persona" },
            { "id": "cag", "kind": "agente" }
          ],
          "teams": [ { "id": "plataforma", "lead": "tech_lead", "members": ["tech_lead"] } ],
          "projects": [ { "id": "app", "po": "po", "members": ["po"] } ],
          "approval": {
            "by_kind": { "codigo": ["po", "tech_lead"], "infra": ["po", "tech_lead"] },
            "required": { "codigo": 2 }
          },
          "auto_approve": [ { "kind": "gestion", "risk": "bajo" } ],
          "skills": { "dir": "/opt/acme/skills", "names": ["acme-estilo"] },
          "theme": {
            "font": { "family": "Acme", "fallback": "mono" },
            "palettes": {
              "light": { "background": "#FFFFFF", "surface": "#EEEEEE", "text": "#111111", "muted": "#555555", "accent": "#0066AA" },
              "dark": { "background": "#111111", "surface": "#222222", "text": "#FFFFFF", "muted": "#999999", "accent": "#66AAEE" }
            },
            "shape": { "radius": 0, "shadow": false, "gradient": false }
          }
        }"##
    }

    fn config(texto: &str) -> Configuracion {
        serde_json::from_str(texto).expect("configuracion")
    }

    /// Una configuracion valida no rechaza nada.
    #[test]
    fn una_configuracion_valida_no_rechaza_nada() {
        let rechazos = config(valida()).validar();
        assert!(rechazos.is_empty(), "{rechazos:?}");
    }

    /// La empresa puede endurecer: mas aprobaciones de las que pide el canon.
    #[test]
    fn la_empresa_puede_endurecer_el_canon() {
        let texto = r##"{
          "roles": [ { "id": "po", "kind": "persona" }, { "id": "qa", "kind": "persona" } ],
          "approval": { "by_kind": { "codigo": ["po", "qa"] }, "required": { "codigo": 2 } }
        }"##;
        let rechazos = config(texto).validar();
        assert!(rechazos.is_empty(), "{rechazos:?}");
    }

    /// Un agente no aprueba: la garantia dice cual se rompio.
    #[test]
    fn un_agente_no_puede_aprobar() {
        let texto = r##"{
          "roles": [ { "id": "po", "kind": "persona" }, { "id": "cag", "kind": "agente" } ],
          "approval": { "by_kind": { "codigo": ["cag"] } }
        }"##;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_APROBACION);
        assert!(
            rechazos[0].detalle.contains("cag"),
            "el detalle dice que rol: {}",
            rechazos[0].detalle
        );
    }

    /// El codigo no se aprueba solo: es una garantia del canon.
    #[test]
    fn el_codigo_no_se_aprueba_solo() {
        let texto = r#"{ "auto_approve": [ { "kind": "codigo", "risk": "bajo" } ] }"#;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_AUTOAPROBACION);
    }

    /// Un tipo sin aprobaciones afloja el canon: se rechaza.
    #[test]
    fn un_tipo_sin_aprobaciones_se_rechaza() {
        let texto = r#"{ "approval": { "required": { "codigo": 0 } } }"#;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_APROBACIONES);
    }

    /// El tema del canon: sin sombras, sin degradados, sin radios.
    #[test]
    fn el_tema_no_puede_pedir_sombras() {
        let texto = r#"{ "theme": { "shape": { "radius": 4, "shadow": true } } }"#;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_TEMA_FORMAS);
    }

    /// La paleta tiene los cinco roles del canon.
    #[test]
    fn la_paleta_necesita_los_cinco_roles() {
        let texto =
            r#"{ "theme": { "palettes": { "light": { "background": "no-es-un-color" } } } }"#;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_TEMA_PALETA);
    }

    /// El PO del proyecto es una persona.
    #[test]
    fn el_po_del_proyecto_es_una_persona() {
        let texto = r##"{
          "roles": [ { "id": "cag", "kind": "agente" } ],
          "projects": [ { "id": "app", "po": "cag" } ]
        }"##;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_APROBACION);
    }

    /// El archivo se lee: los roles, los equipos, los proyectos y el tema.
    #[test]
    fn el_archivo_se_lee() {
        let config = config(valida());
        assert_eq!(config.org, "acme");
        assert_eq!(config.roles.len(), 3);
        assert_eq!(config.teams[0].lead, "tech_lead");
        assert_eq!(config.projects[0].po, "po");
        assert_eq!(config.skills.names, vec!["acme-estilo".to_string()]);
        assert_eq!(config.steering(), Some("acme/agent.git"));
        let tema = config.theme.expect("tema");
        assert_eq!(tema.palettes["light"].background, "#FFFFFF");
        assert_eq!(tema.font.family, "Acme");
    }

    /// Un archivo que no es JSON se rechaza con el motivo.
    #[test]
    fn un_archivo_invalido_se_rechaza() {
        let error = serde_json::from_str::<Configuracion>("esto no es json").unwrap_err();
        assert!(error.to_string().contains("expected"), "{error}");
    }

    /// El rechazo se lee con su garantia.
    #[test]
    fn el_rechazo_dice_la_garantia() {
        let rechazo = Rechazo::nuevo(GARANTIA_APROBACION, "el rol \"cag\" aprueba");
        assert!(rechazo.mensaje().contains(GARANTIA_APROBACION));
        assert!(rechazo.mensaje().contains("cag"));
    }

    /// La configuracion que declara el repositorio de la memoria.
    fn con_repo() -> &'static str {
        r##"{
          "gop": {
            "platform": "github",
            "repo": "acme/prim",
            "path": "memoria.jsonl",
            "branch": "main",
            "token": "secreto"
          }
        }"##
    }

    /// El repositorio de la memoria se acepta: es una declaracion mas.
    #[test]
    fn el_repositorio_de_la_memoria_se_acepta() {
        let config = config(con_repo());
        assert_eq!(config.gop.platform, "github");
        assert_eq!(config.gop.repo, "acme/prim");
        assert!(config.validar().is_empty(), "{:?}", config.validar());
    }

    /// Una plataforma que el Core no sabe leer se rechaza.
    #[test]
    fn una_plataforma_desconocida_se_rechaza() {
        let texto = r#"{ "gop": { "platform": "bitbucket" } }"#;
        let rechazos = config(texto).validar();
        assert_eq!(rechazos.len(), 1, "{rechazos:?}");
        assert_eq!(rechazos[0].garantia, GARANTIA_GOP_PLATAFORMA);
        assert!(rechazos[0].detalle.contains("bitbucket"), "{rechazos:?}");
    }

    /// El token no se imprime: un `Debug` no es un lugar para un secreto.
    #[test]
    fn el_token_no_se_imprime() {
        let config = config(con_repo());
        let impreso = format!("{:?}", config.gop);
        assert!(!impreso.contains("secreto"), "{impreso}");
        assert!(impreso.contains("presente"), "{impreso}");
    }

    /// El archivo con el token tiene que ser solo del dueno.
    #[cfg(unix)]
    #[test]
    fn el_archivo_con_el_token_tiene_que_ser_600() {
        use std::os::unix::fs::PermissionsExt;
        let carpeta =
            std::env::temp_dir().join(format!("prim-config-{}", crate::domain::store::unique()));
        std::fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta");
        let ruta = carpeta.join("org.json");
        std::fs::write(&ruta, con_repo()).expect("no se pudo escribir el archivo");
        // Con permisos abiertos: el archivo con un secreto no se lee.
        std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o644))
            .expect("no se pudieron cambiar los permisos");
        let error = leer(&ruta).expect_err("el archivo abierto deberia estar rechazado");
        assert!(error.contains("600"), "{error}");
        // Solo del dueno: se lee.
        std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o600))
            .expect("no se pudieron cambiar los permisos");
        let config = leer(&ruta).expect("lee");
        assert_eq!(config.gop.token, "secreto");
        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
