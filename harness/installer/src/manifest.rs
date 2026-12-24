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
    /// Las herramientas, por id.
    #[serde(default)]
    pub tools: Vec<Tool>,
    /// Los agentes (los adaptadores de tecnologia).
    #[serde(default)]
    pub agents: Vec<Agent>,
    /// Las clases de dificultad: como el padre enruta una tarea.
    #[serde(default)]
    pub classes: Vec<Class>,
}

/// A class of difficulty: the model, the thinking level and the tools that a
/// task of that difficulty takes.
///
/// The class replaced the role contracts: the manifest declares in one place
/// everything the child needs to run.
#[derive(Debug, Clone, Deserialize)]
pub struct Class {
    /// El identificador (`low`, `code`, `high`).
    pub id: String,
    /// El modelo que toma la clase.
    #[serde(default)]
    pub model: String,
    /// El nivel de pensamiento del modelo.
    #[serde(default)]
    pub thinking_level: String,
    /// Los verbos canonicos que el hijo puede usar.
    #[serde(default)]
    pub tools: String,
}

impl Class {
    /// The fields the class lacks to run.
    ///
    /// `delegate.sh` reads the three: a class without one of them cannot
    /// launch the child.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.model.is_empty() {
            missing.push("model");
        }
        if self.thinking_level.is_empty() {
            missing.push("thinking_level");
        }
        if self.tools.is_empty() {
            missing.push("tools");
        }
        missing
    }
}

/// Una instruccion: un archivo que el agente lee.
#[derive(Debug, Clone, Deserialize)]
pub struct Instruction {
    /// El identificador.
    pub id: String,
    /// La ruta del archivo, relativa a la raiz del harness.
    pub file: String,
    /// A quien aplica: `common`, `cag` u `oas`.
    #[serde(default = "comun")]
    pub scope: String,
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

/// Una herramienta: el binario que un agente necesita.
#[derive(Debug, Clone, Deserialize)]
pub struct Tool {
    /// El identificador: el nombre del binario.
    pub id: String,
    /// A quien aplica: `common`, `cag` u `oas`.
    #[serde(default)]
    pub scope: String,
    /// El nombre del asset en el release.
    #[serde(default)]
    pub asset: String,
}

impl Tool {
    /// El asset del release: el del manifest, o el id si no lo declara.
    pub fn asset(&self) -> &str {
        if self.asset.is_empty() {
            &self.id
        } else {
            &self.asset
        }
    }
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

/// El valor por defecto del scope.
fn comun() -> String {
    "common".to_string()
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

    /// The classes that cannot run, with what they lack.
    ///
    /// An incomplete class is a manifest that cannot delegate: the failure
    /// has to show at install time, not when the parent delegates.
    pub fn incomplete_classes(&self) -> Vec<(&Class, Vec<&'static str>)> {
        self.classes
            .iter()
            .filter_map(|class| {
                let missing = class.missing();
                (!missing.is_empty()).then_some((class, missing))
            })
            .collect()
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

    /// Las instrucciones de un rol: las comunes y las suyas, en el orden en
    /// que estan declaradas.
    ///
    /// El scope lo declara el manifest: no hace falta releerlo.
    pub fn instruction_ids(&self, rol: &str) -> Vec<String> {
        self.instructions
            .iter()
            .filter(|instruccion| instruccion.scope == "common" || instruccion.scope == rol)
            .map(|instruccion| instruccion.id.clone())
            .collect()
    }

    /// Las skills de un agente: su nombre (como se instala) y su carpeta.
    pub fn skill_names(&self, agent: &Agent) -> Vec<(String, String)> {
        let scopes = self.scopes_of(agent);
        self.skills
            .iter()
            .filter(|skill| scopes.contains(skill.scope.as_str()))
            .map(|skill| (skill.id.clone(), skill.dir.clone()))
            .collect()
    }

    /// Las herramientas de un agente: su nombre (el binario) y su asset.
    ///
    /// Las comunes van a todos; las del rol, solo a ese agente. El RAG se
    /// consulta por el OAS (S33): por eso `docs` no llega al agente de codigo.
    pub fn tool_names(&self, agent: &Agent) -> Vec<(String, String)> {
        let scopes = self.scopes_of(agent);
        self.tools
            .iter()
            .filter(|tool| scopes.contains(tool.scope.as_str()))
            .map(|tool| (tool.id.clone(), tool.asset().to_string()))
            .collect()
    }

    /// Los scopes que le tocan a un agente: el comun y el de su rol.
    fn scopes_of<'a>(&self, agent: &'a Agent) -> BTreeSet<&'a str> {
        ["common", agent.role.as_str()]
            .into_iter()
            .filter(|scope| !scope.is_empty())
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
id = "estandar"
file = "agents/cag/instructions/estandar.md"
scope = "cag"
always = false

[[instructions]]
id = "oas"
file = "agents/oas/instructions/oas.md"
scope = "oas"
always = true

[[agents]]
id = "pi"
role = "cag"
instructions = ["principles", "tech", "estandar"]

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

[[tools]]
id = "visual"
scope = "common"
asset = "visual"

[[tools]]
id = "docs"
scope = "oas"
asset = "docs"
"#;

    #[test]
    fn reads_the_manifest() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        assert_eq!(manifest.schema, "v2");
        assert_eq!(manifest.instructions.len(), 4);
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

    /// An instruction that is not `always` does not go into the block that
    /// every prompt carries: it is loaded when the task asks for it. That is
    /// how the coding standard stays out of the context of a task that is not
    /// about code.
    #[test]
    fn an_instruction_that_is_not_always_stays_out_of_the_block() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let agent = manifest.agent("pi").expect("pi");
        let files = manifest.instruction_files(agent);
        assert!(
            !files
                .iter()
                .any(|(_, file)| file == "agents/cag/instructions/estandar.md"),
            "the contextual instruction is in the always-on block: {files:?}"
        );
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

    /// Las instrucciones de un rol son las comunes mas las suyas, en el
    /// orden en que estan declaradas. El scope lo declara el manifest.
    #[test]
    fn las_instrucciones_se_resuelven_por_scope() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        assert_eq!(
            manifest.instruction_ids("cag"),
            vec![
                "principles".to_string(),
                "tech".to_string(),
                "estandar".to_string()
            ]
        );
        assert_eq!(
            manifest.instruction_ids("oas"),
            vec!["principles".to_string(), "oas".to_string()]
        );
    }

    /// Una instruccion sin scope es de todos: es el piso.
    #[test]
    fn una_instruccion_sin_scope_es_comun() {
        let manifest = Manifest::parse(
            r#"
schema = "v2"

[[instructions]]
id = "principles"
file = "common/instructions/principles.md"
always = true
"#,
        )
        .expect("manifest");
        assert_eq!(
            manifest.instruction_ids("cag"),
            vec!["principles".to_string()]
        );
    }

    #[test]
    fn el_agente_de_codigo_no_recibe_las_herramientas_del_asistente() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let agent = manifest.agent("pi").expect("pi");
        let tools = manifest.tool_names(agent);
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].0, "visual");
        assert_eq!(tools[0].1, "visual");
    }

    #[test]
    fn el_asistente_recibe_las_comunes_y_las_suyas() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let agent = manifest.agent("zeroclaw").expect("zeroclaw");
        let tools = manifest.tool_names(agent);
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].0, "visual");
        assert_eq!(tools[1].0, "docs");
    }

    #[test]
    fn el_asset_cae_en_el_id_cuando_no_se_declara() {
        let manifest = Manifest::parse(
            r#"
schema = "v2"

[[agents]]
id = "pi"
role = "cag"

[[tools]]
id = "visual"
scope = "common"
"#,
        )
        .expect("manifest");
        let agent = manifest.agent("pi").expect("pi");
        let tools = manifest.tool_names(agent);
        assert_eq!(tools[0].1, "visual");
    }
}
