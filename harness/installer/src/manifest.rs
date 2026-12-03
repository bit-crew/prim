//! El manifest: la definicion canonica de los agentes, sus instrucciones y sus
//! skills.
//!
//! El manifest reparte el contenido por aplicabilidad: `common` (cualquier
//! agente), `cag` (el agente de codigo) y `oas` (el asistente). Cada agente
//! recibe las comunes y las de su rol.

use serde::Deserialize;
use std::collections::BTreeSet;

/// El manifest completo.
#[derive(Debug, Deserialize)]
pub struct Manifest {
    /// La version del formato.
    #[serde(default)]
    pub schema: String,
    /// Las instrucciones, por id.
    #[serde(default)]
    pub instructions: Vec<Instruction>,
    /// Las skills, por id.
    #[serde(default)]
    pub skills: Vec<Skill>,
    /// Los agentes (los adaptadores de tecnologia).
    #[serde(default)]
    pub agents: Vec<Agent>,
}

/// Una instruccion: un archivo que el agente lee.
#[derive(Debug, Clone, Deserialize)]
pub struct Instruction {
    /// El identificador.
    pub id: String,
    /// La ruta del archivo, relativa a la raiz del harness.
    pub file: String,
    /// Si se carga siempre. Las que no, se cargan por contexto.
    #[serde(default = "yes")]
    pub always: bool,
}

/// Una skill: una carpeta que se copia tal cual.
#[derive(Debug, Clone, Deserialize)]
pub struct Skill {
    /// El identificador.
    pub id: String,
    /// La ruta de la carpeta, relativa a la raiz del harness.
    pub dir: String,
    /// A quien aplica: `common`, `cag` u `oas`.
    #[serde(default)]
    pub scope: String,
}

/// Un agente: una tecnologia con su contenido.
#[derive(Debug, Clone, Deserialize)]
pub struct Agent {
    /// El identificador (`pi`, `zeroclaw`).
    pub id: String,
    /// Su rol: `cag` u `oas`.
    #[serde(default)]
    pub role: String,
    /// Las instrucciones que recibe, en orden.
    #[serde(default)]
    pub instructions: Vec<String>,
}

/// El valor por defecto de `always`.
fn yes() -> bool {
    true
}

impl Manifest {
    /// Lee el manifest de un archivo.
    pub fn load(path: &std::path::Path) -> Result<Manifest, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
        Manifest::parse(&text)
    }

    /// Interpreta el manifest.
    pub fn parse(text: &str) -> Result<Manifest, String> {
        toml::from_str(text).map_err(|e| format!("manifest invalido: {e}"))
    }

    /// El agente de ese identificador.
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }

    /// Los archivos de instruccion de un agente, en el orden que declara.
    ///
    /// Solo las que se cargan siempre: las de contexto las trae la skill.
    pub fn instruction_files(&self, agent: &Agent) -> Vec<(String, String)> {
        agent
            .instructions
            .iter()
            .filter_map(|id| {
                let instruction = self.instructions.iter().find(|i| &i.id == id)?;
                instruction
                    .always
                    .then(|| (instruction.id.clone(), instruction.file.clone()))
            })
            .collect()
    }

    /// Las skills de un agente: su nombre (como se instala) y su carpeta.
    pub fn skill_names(&self, agent: &Agent) -> Vec<(String, String)> {
        let scopes: BTreeSet<&str> = ["common", agent.role.as_str()]
            .into_iter()
            .filter(|scope| !scope.is_empty())
            .collect();
        self.skills
            .iter()
            .filter(|skill| scopes.contains(skill.scope.as_str()))
            .map(|skill| (skill.id.clone(), skill.dir.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
schema = "v2"

[[instructions]]
id = "principles"
file = "common/instructions/principles.md"
scope = "common"
always = true

[[instructions]]
id = "tech"
file = "agents/cag/instructions/tech.md"
scope = "cag"
always = true

[[instructions]]
id = "oas"
file = "agents/oas/instructions/oas.md"
scope = "oas"
always = true

[[agents]]
id = "pi"
role = "cag"
instructions = ["principles", "tech"]

[[agents]]
id = "zeroclaw"
role = "oas"
instructions = ["principles", "oas"]

[[skills]]
id = "diagrams"
dir = "skills/diagrams"
scope = "common"

[[skills]]
id = "logging"
dir = "skills/logging"
scope = "cag"

[[skills]]
id = "ingest"
dir = "skills/ingest"
scope = "oas"
"#;

    #[test]
    fn reads_the_manifest() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        assert_eq!(manifest.schema, "v2");
        assert_eq!(manifest.instructions.len(), 3);
        assert_eq!(manifest.agents.len(), 2);
    }

    #[test]
    fn the_coding_agent_gets_the_common_and_its_own() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let agent = manifest.agent("pi").expect("pi");
        let files = manifest.instruction_files(agent);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].1, "common/instructions/principles.md");
        assert_eq!(files[1].1, "agents/cag/instructions/tech.md");
        let skills = manifest.skill_names(agent);
        assert_eq!(skills[0].0, "diagrams");
        assert_eq!(skills[1].0, "logging");
    }

    #[test]
    fn the_assistant_gets_the_common_and_its_own() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let agent = manifest.agent("zeroclaw").expect("zeroclaw");
        let files = manifest.instruction_files(agent);
        assert_eq!(files[1].1, "agents/oas/instructions/oas.md");
        let skills = manifest.skill_names(agent);
        assert_eq!(skills[0].0, "diagrams");
        assert_eq!(skills[1].0, "ingest");
    }

    #[test]
    fn an_unknown_agent_is_none() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        assert!(manifest.agent("kiro").is_none());
    }
}
