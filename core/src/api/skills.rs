//! El contenido canonico que el Core sirve: las skills.
//!
//! Las skills viven en `core/content/skills/`. El binario las lleva embebidas
//! —el build script genera el manifiesto— y `--content <ruta>` las lee de un
//! directorio. El digest y el tamano salen siempre de los bytes que se
//! sirven: el manifiesto y el contenido no pueden discrepar.
//!
//! Una skill es una carpeta con su `SKILL.md` —el frontmatter con el nombre
//! y la descripcion— y sus archivos de apoyo. La URI de cada archivo es
//! `skill://<nombre>/<ruta>`.
//!
//! El canon se sirve por las dos puertas: la extension de skills
//! (`skill://<nombre>/SKILL.md`) y los recursos normales
//! (`prim://canon/<nombre>`), para el cliente que no habla la extension.

use std::path::Path;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// El prefijo de la URI del canon: `prim://canon/<nombre>`.
pub const PREFIJO_CANON: &str = "prim://canon/";

/// El modulo que genero el build script: los archivos embebidos.
mod embebido {
    include!(concat!(env!("OUT_DIR"), "/contenido.rs"));
}

/// Un archivo de una skill.
#[derive(Debug, Clone)]
pub struct Archivo {
    /// La ruta dentro de la skill: `SKILL.md`, `assets/plantilla.md`.
    pub ruta: String,
    /// La URI con la que se sirve: `skill://ticket/SKILL.md`.
    pub uri: String,
    /// Los bytes que se sirven.
    pub bytes: Vec<u8>,
}

impl Archivo {
    /// El digest de los bytes: `sha256:<hex>`.
    pub fn digest(&self) -> String {
        digest(&self.bytes)
    }

    /// El tamano, en bytes.
    pub fn size(&self) -> usize {
        self.bytes.len()
    }

    /// El texto del archivo.
    pub fn texto(&self) -> String {
        String::from_utf8_lossy(&self.bytes).to_string()
    }

    /// El tipo de medio: el del nombre del archivo.
    pub fn mime(&self) -> &'static str {
        if self.ruta.ends_with(".md") {
            "text/markdown"
        } else {
            "application/octet-stream"
        }
    }
}

/// Una skill: su nombre y sus archivos.
#[derive(Debug, Clone)]
pub struct Skill {
    /// El nombre: el de la carpeta, y el del frontmatter.
    pub nombre: String,
    /// Los archivos de la skill.
    pub archivos: Vec<Archivo>,
}

impl Skill {
    /// El `SKILL.md` de la skill: el que define la skill.
    pub fn principal(&self) -> Option<&Archivo> {
        self.archivos
            .iter()
            .find(|archivo| archivo.ruta == "SKILL.md")
    }

    /// El frontmatter del `SKILL.md`: sus datos, tal cual.
    pub fn frontmatter(&self) -> Value {
        match self.principal() {
            Some(archivo) => frontmatter(&archivo.texto()),
            None => Value::Null,
        }
    }

    /// El manifiesto: los archivos con su digest y su tamano.
    pub fn manifiesto(&self) -> Value {
        Value::Array(
            self.archivos
                .iter()
                .map(|archivo| {
                    json!({
                        "uri": archivo.uri,
                        "digest": archivo.digest(),
                        "size": archivo.size(),
                    })
                })
                .collect(),
        )
    }

    /// Un archivo de la skill, por su ruta.
    pub fn archivo(&self, ruta: &str) -> Option<&Archivo> {
        self.archivos.iter().find(|archivo| archivo.ruta == ruta)
    }

    /// La URI del canon de la skill: `prim://canon/<nombre>`.
    ///
    /// Es la misma forma que la extension de skills, pero como recurso
    /// normal: el cliente que no habla la extension la lee igual.
    pub fn uri_canon(&self) -> String {
        format!("{PREFIJO_CANON}{}", self.nombre)
    }
}

/// El catalogo de skills que sirve el Core.
#[derive(Debug, Clone, Default)]
pub struct Catalogo {
    /// Las skills, por nombre.
    skills: Vec<Skill>,
}

impl Catalogo {
    /// El catalogo embebido en el binario.
    pub fn embebido() -> Catalogo {
        let archivos: Vec<(String, Vec<u8>)> = embebido::ARCHIVOS
            .iter()
            .map(|(ruta, bytes)| ((*ruta).to_string(), bytes.to_vec()))
            .collect();
        Catalogo {
            skills: agrupar(archivos),
        }
    }

    /// El catalogo de un directorio: el que dice `--content`.
    ///
    /// El directorio tiene la misma forma que el embebido: una carpeta por
    /// skill, con su `SKILL.md` y sus archivos de apoyo.
    pub fn de_directorio(ruta: &Path) -> Result<Catalogo, String> {
        let mut archivos: Vec<(String, Vec<u8>)> = Vec::new();
        recorrer(ruta, ruta, &mut archivos)?;
        Ok(Catalogo {
            skills: agrupar(archivos),
        })
    }

    /// Las skills del catalogo.
    pub fn skills(&self) -> &[Skill] {
        &self.skills
    }

    /// La skill de una URI: `skill://ticket/SKILL.md`.
    pub fn por_uri(&self, uri: &str) -> Option<&Skill> {
        self.skills
            .iter()
            .find(|skill| skill.archivos.iter().any(|archivo| archivo.uri == uri))
    }

    /// El archivo de una URI.
    pub fn archivo(&self, uri: &str) -> Option<&Archivo> {
        self.skills
            .iter()
            .flat_map(|skill| skill.archivos.iter())
            .find(|archivo| archivo.uri == uri)
    }

    /// El archivo del canon de una URI `prim://canon/<nombre>`.
    ///
    /// El canon de una skill es su `SKILL.md`: el texto que la define.
    pub fn canon(&self, uri: &str) -> Option<&Archivo> {
        let nombre = uri.strip_prefix(PREFIJO_CANON)?;
        self.skills
            .iter()
            .find(|skill| skill.nombre == nombre)
            .and_then(|skill| skill.principal())
    }

    /// Los recursos del canon: uno por skill, con su descripcion.
    ///
    /// Los anuncia `resources/list`, para que un cliente que no habla la
    /// extension de skills los vea igual.
    pub fn recursos_canon(&self) -> Vec<Value> {
        self.skills
            .iter()
            .filter_map(|skill| {
                let principal = skill.principal()?;
                let descripcion = skill
                    .frontmatter()
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                Some(json!({
                    "uri": skill.uri_canon(),
                    "name": skill.nombre,
                    "description": descripcion,
                    "mimeType": principal.mime(),
                }))
            })
            .collect()
    }
}

/// Agrupa los archivos por skill: la carpeta es el nombre de la skill.
///
/// La ruta del archivo es la de dentro de la skill —`SKILL.md`,
/// `assets/plantilla.md`— y la URI lleva el nombre de la skill.
fn agrupar(archivos: Vec<(String, Vec<u8>)>) -> Vec<Skill> {
    let mut skills: Vec<Skill> = Vec::new();
    for (relativa, bytes) in archivos {
        let (nombre, ruta) = match relativa.split_once('/') {
            Some((nombre, ruta)) => (nombre.to_string(), ruta.to_string()),
            None => (relativa.clone(), relativa.clone()),
        };
        let uri = format!("skill://{nombre}/{ruta}");
        let archivo = Archivo { ruta, uri, bytes };
        match skills.iter_mut().find(|skill| skill.nombre == nombre) {
            Some(skill) => skill.archivos.push(archivo),
            None => skills.push(Skill {
                nombre,
                archivos: vec![archivo],
            }),
        }
    }
    for skill in &mut skills {
        skill.archivos.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    }
    skills.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    skills
}

/// Los archivos de una carpeta, con su ruta relativa.
fn recorrer(
    base: &Path,
    carpeta: &Path,
    salida: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), String> {
    let entradas = std::fs::read_dir(carpeta)
        .map_err(|e| format!("no se pudo leer {}: {e}", carpeta.display()))?;
    for entrada in entradas {
        let entrada = entrada.map_err(|e| format!("no se pudo leer el contenido: {e}"))?;
        let camino = entrada.path();
        if camino.is_dir() {
            recorrer(base, &camino, salida)?;
            continue;
        }
        let relativa = camino
            .strip_prefix(base)
            .map_err(|e| format!("no se pudo leer el contenido: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(&camino)
            .map_err(|e| format!("no se pudo leer {}: {e}", camino.display()))?;
        salida.push((relativa, bytes));
    }
    Ok(())
}

/// El digest de unos bytes: `sha256:<hex>`.
pub fn digest(bytes: &[u8]) -> String {
    format!(
        "sha256:{}",
        crate::domain::store::hex(&Sha256::digest(bytes))
    )
}

/// El frontmatter de un `SKILL.md`: sus datos, tal cual.
///
/// Es el bloque YAML de arriba. Las claves con su valor; lo que no es un
/// valor simple se queda como esta: el frontmatter se sirve tal cual, no se
/// reescribe.
pub fn frontmatter(texto: &str) -> Value {
    let mut objeto = serde_json::Map::new();
    let mut dentro = false;
    for linea in texto.lines() {
        let limpio = linea.trim_end();
        if limpio.trim() == "---" {
            if dentro {
                break;
            }
            dentro = true;
            continue;
        }
        if !dentro {
            continue;
        }
        let Some((clave, valor)) = limpio.split_once(':') else {
            continue;
        };
        let clave = clave.trim();
        if clave.is_empty() {
            continue;
        }
        let valor = valor
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        objeto.insert(clave.to_string(), Value::from(valor));
    }
    Value::Object(objeto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_catalogo_embebido_tiene_las_seis_skills() {
        let catalogo = Catalogo::embebido();
        let nombres: Vec<&str> = catalogo
            .skills()
            .iter()
            .map(|skill| skill.nombre.as_str())
            .collect();
        assert_eq!(
            nombres,
            vec!["grilling", "ingest", "memory", "oas", "research", "ticket"]
        );
    }

    /// El canon se sirve tambien como recurso normal: la misma skill, con
    /// otra URI, para el cliente que no habla la extension de skills.
    #[test]
    fn el_canon_tiene_su_propia_uri() {
        let catalogo = Catalogo::embebido();
        for skill in catalogo.skills() {
            let uri = skill.uri_canon();
            assert_eq!(uri, format!("prim://canon/{}", skill.nombre));
            let servido = catalogo.canon(&uri).expect("el canon se sirve");
            let principal = skill.principal().expect("hay SKILL.md");
            assert_eq!(servido.ruta, "SKILL.md");
            assert_eq!(servido.texto(), principal.texto());
        }
    }

    /// Los recursos del canon se anuncian todos: uno por skill.
    #[test]
    fn los_recursos_del_canon_estan_anunciados() {
        let catalogo = Catalogo::embebido();
        let recursos = catalogo.recursos_canon();
        assert_eq!(recursos.len(), catalogo.skills().len());
        for recurso in &recursos {
            let uri = recurso
                .get("uri")
                .and_then(Value::as_str)
                .expect("la uri del recurso");
            assert!(uri.starts_with("prim://canon/"), "{uri}");
            assert!(!recurso
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .is_empty());
        }
    }

    #[test]
    fn el_digest_del_manifiesto_es_el_del_archivo_servido() {
        let catalogo = Catalogo::embebido();
        let skill = catalogo.skills().first().expect("hay skills");
        let principal = skill.principal().expect("hay SKILL.md");
        let uri = principal.uri.clone();
        let servido = catalogo.archivo(&uri).expect("el archivo está");
        assert_eq!(servido.digest(), digest(&servido.bytes));
        assert!(servido.digest().starts_with("sha256:"));
        assert_eq!(servido.size(), servido.bytes.len());
    }

    #[test]
    fn el_frontmatter_trae_el_nombre_y_la_descripcion() {
        let catalogo = Catalogo::embebido();
        for skill in catalogo.skills() {
            let frontmatter = skill.frontmatter();
            assert_eq!(
                frontmatter.get("name").and_then(Value::as_str),
                Some(skill.nombre.as_str()),
                "el nombre del frontmatter no es el de la carpeta"
            );
            assert!(
                frontmatter
                    .get("description")
                    .and_then(Value::as_str)
                    .is_some_and(|descripcion| !descripcion.is_empty()),
                "la skill {} no tiene descripcion",
                skill.nombre
            );
        }
    }
}
