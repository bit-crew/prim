//! harness-install — installs and configures a coding agent.
//!
//! Two layers, one component:
//!   - AGENT RUNTIME (agent.rs): Pi, the Engram core, the systemd unit, the
//!     guard extension.
//!   - AGENT CONFIG: the skills (own + external) into ~/.agents/skills, plus
//!     the curation (instructions into AGENTS.md, role contracts, theme).
//!
//! ~/.agents/skills is a scan root for Pi, so skills land where Pi reads them.
//!
//! Subcommands:
//!   (none)         install the agent runtime + tools + skills + curation
//!   --skills-only  install only the skills (no runtime), for lighter setups
//!   update         update external skills to latest (`skills update`)
//!   uninstall      remove managed skills

use manifest::Manifest;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

mod agent;
mod manifest;
mod receipt;

const BLUE: &str = "\x1b[1;34m";
const GREEN: &str = "\x1b[1;32m";
const RED: &str = "\x1b[1;31m";
const RESET: &str = "\x1b[0m";

/// Where the release publishes the tools (the binaries the agents need).
const RELEASE_BASE: &str = "https://github.com/bit-crew/prim/releases/download/latest";

/// External skills installed from source via the `skills` CLI.
/// (repo, skill-name-or-"*")
/// Las skills externas que el harness instala en la maquina.
///
/// `grill-me` es la entrada que dispara la persona. El procedimiento que esa
/// entrada llama (`grilling`) es canon de prim: lo publica el Core y lo
/// instala el propio Core, asi que la copia del marketplace ya no se instala.
///
/// Quien las usa lo deciden las instrucciones: la entrevista es del OAS, y el
/// agente de codigo no entrevista (pregunta una vez o escala por el ticket).
const EXTERNAL_SKILLS: &[(&str, &str)] = &[
    ("mattpocock/skills", "grill-me"),
    ("DietrichGebert/ponytail", "ponytail"),
];

/// Todas las skills externas, incluidas las que ya no se instalan.
///
/// El desinstalador usa esta lista: una copia vieja de `grilling` (la del
/// marketplace, de antes de que el canon lo sirviera el Core) tiene que
/// poder limpiarse igual.
const EXTERNAL_SKILLS_TODAS: &[(&str, &str)] = &[
    ("mattpocock/skills", "grill-me"),
    ("mattpocock/skills", "grilling"),
    ("DietrichGebert/ponytail", "ponytail"),
];

fn log(msg: &str) {
    println!("{BLUE}[harness]{RESET} {msg}");
}
fn ok(msg: &str) {
    println!("{GREEN}[harness]{RESET} {msg}");
}
fn err(msg: &str) {
    eprintln!("{RED}[harness]{RESET} {msg}");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (agents, rest) = split_agents_arg(&args);
    let result = match classify(&rest) {
        Subcommand::Update => run_update(),
        Subcommand::Uninstall => run_uninstall(),
        Subcommand::SkillsOnly => run_skills_only(),
        Subcommand::Install => run_install(agents.as_deref()),
    };
    if let Err(e) = result {
        err(&format!("fallo: {e}"));
        std::process::exit(1);
    }
}

/// The subcommand the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Subcommand {
    Install,
    Update,
    Uninstall,
    SkillsOnly,
}

/// Which subcommand it is: the first argument that is not `--agents`.
///
/// Without a subcommand, the full install (runtime + tools + skills +
/// curation).
fn classify(rest: &[String]) -> Subcommand {
    match rest.first().map(String::as_str) {
        Some("update") => Subcommand::Update,
        Some("uninstall") => Subcommand::Uninstall,
        Some("--skills-only") | Some("skills-only") => Subcommand::SkillsOnly,
        _ => Subcommand::Install,
    }
}

/// Separates `--agents <list>` (or `--agents=<list>`) from the other arguments.
///
/// Without the flag, it installs the agents the manifest declares.
fn split_agents_arg(args: &[String]) -> (Option<String>, Vec<String>) {
    let mut agents = None;
    let mut rest = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            agents = Some(arg.clone());
            skip_next = false;
        } else if arg == "--agents" {
            skip_next = true;
        } else if let Some(value) = arg.strip_prefix("--agents=") {
            agents = Some(value.to_string());
        } else {
            rest.push(arg.clone());
        }
    }
    (agents, rest)
}

/// The list of agents of the flag: split by comma, without empties.
fn parse_agents(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// Installs only the skills (own + external) into ~/.agents/skills. No runtime.
fn run_skills_only() -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("sin HOME"))?;
    let dest = agents_skills_dir(&home);
    std::fs::create_dir_all(&dest)?;
    receipt::begin(&home);
    ensure_node();
    match agent::clone_content() {
        Some(content) => {
            match Manifest::load(&content.join("manifest.toml")) {
                Ok(manifest) => {
                    let agents: Vec<String> = manifest
                        .agents
                        .iter()
                        .map(|agent| agent.id.clone())
                        .collect();
                    // El canon lo escribe el binario del Core: sin el, las
                    // skills del canon no llegan al runtime.
                    if let Err(reason) = install_tool("prim-mcp", "prim-mcp") {
                        err(&format!("{reason} (continuo)."));
                    }
                    let _ = install_skills(&dest, &manifest, &content, &agents);
                }
                Err(message) => err(&format!("{message} (continuo).")),
            }
            let _ = std::fs::remove_dir_all(&content);
        }
        None => err("no se pudo clonar prim (continuo)."),
    }
    receipt::save(&home)?;
    ok("Skills instaladas/actualizadas en ~/.agents/skills (solo skills).");
    Ok(())
}

/// Full install: the runtime, the tools and the content of every agent.
///
/// The agents come from `--agents`; without it, from the manifest. Each one
/// gets the tools of its role: the common ones and its own. The RAG is the
/// assistant's (S33), so the coding agent does not get `docs`.
fn run_install(agents: Option<&str>) -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("sin HOME"))?;
    let dest = agents_skills_dir(&home);
    std::fs::create_dir_all(&dest)?;
    let wanted = match agents {
        Some(list) => parse_agents(list),
        None => Vec::new(),
    };
    receipt::begin(&home);
    ensure_d2();

    // The curation installs the skills in-process (no curl|sh recursion).
    //
    // The tools go before the skills: if a required tool cannot be downloaded
    // or verified, the install stops right there (no skills are installed) and
    // the reason goes up so the process exits with a code other than 0.
    if let Err(reason) = agent::curate(&wanted, &dest) {
        err(&reason);
        return Err(io::Error::other(
            "instalacion abortada: una tool requerida no se pudo bajar o verificar",
        ));
    }
    receipt::save(&home)?;
    ok("Agente instalado y configurado (runtime + skills + curaduria).");
    Ok(())
}

/// Installs the tools of every agent.
///
/// The common ones go to everyone; the role ones only to that agent. The
/// embedding model downloads only if an installed tool needs it: `embed` is a
/// common tool (the Core, that runs on the machine of the VPS, calls it), so
/// the model comes with it. It is 100 MB.
pub(crate) fn install_tools(manifest: &Manifest, wanted: &[String]) -> Result<(), String> {
    let mut needs_model = false;
    for id in wanted {
        let Some(agent) = manifest.agent(id) else {
            err(&format!(
                "el manifest no declara el agente {id} (continuo)."
            ));
            continue;
        };
        for (tool_id, asset) in manifest.tool_names(agent) {
            install_tool(&tool_id, &asset)?;
            if tool_id == "embed" {
                needs_model = true;
            }
        }
    }
    if needs_model {
        ensure_embed_model();
    }
    Ok(())
}

/// Why a tool could not be installed.
enum Failure {
    /// The checksum was not published.
    ChecksumMissing,
    /// The binary was not published.
    BinaryMissing,
    /// The sha256 does not match.
    HashMismatch,
    /// The sha256 could not be computed.
    VerifyFailed(String),
}

/// The message of a tool that the release does not publish completely.
///
/// The release has to publish the full set per target: a declared and asked
/// asset that is missing or does not verify is a broken release.
fn tool_failure(id: &str, name: &str, failure: Failure) -> String {
    let reason = match failure {
        Failure::ChecksumMissing => format!("el release no trae el checksum de {name}"),
        Failure::BinaryMissing => format!("el release no trae {name}"),
        Failure::HashMismatch => format!("el sha256 de {name} no coincide"),
        Failure::VerifyFailed(detail) => format!("no se pudo verificar {name}: {detail}"),
    };
    format!(
        "{reason} (tool {id}); el release tiene que publicar el set completo para esta plataforma"
    )
}

/// Verifies the downloaded asset against the checksum of the release.
///
/// `Ok` = the asset is verified. `Err` = the message the user reads.
fn verify_asset(
    id: &str,
    name: &str,
    expected: &str,
    actual: Result<String, String>,
) -> Result<(), String> {
    match actual {
        Ok(actual) if actual == expected => Ok(()),
        Ok(_) => Err(tool_failure(id, name, Failure::HashMismatch)),
        Err(message) => Err(tool_failure(id, name, Failure::VerifyFailed(message))),
    }
}

/// Downloads a tool from the release and verifies its sha256.
///
/// The binary goes to `~/.local/bin`, already on the session PATH. A checksum
/// that does not match installs nothing: the file is removed.
///
/// If the declared asset cannot be downloaded or verified, the tool fails and
/// the whole install fails: a release publishes the full set per target, so a
/// missing asset is a broken release.
///
/// `suffix` is None on a platform without release: the tool does not exist
/// there, so it is tolerated.
fn install_asset(id: &str, asset: &str, suffix: Option<&str>) -> Result<(), String> {
    let Some(suffix) = suffix else {
        err(&format!("arquitectura sin soporte para {id} (continuo)."));
        return Ok(());
    };
    let Some(home) = dirs::home_dir() else {
        return Err(format!("no se pudo instalar {id}: sin HOME"));
    };
    let dir = home.join(".local/bin");
    let _ = std::fs::create_dir_all(&dir);
    let dest = dir.join(id);
    let name = format!("{asset}-{suffix}");
    let url = format!("{RELEASE_BASE}/{name}");

    let Some(expected) = curl_text(&format!("{url}.sha256"))
        .as_deref()
        .and_then(|text| text.split_whitespace().next())
        .map(str::to_string)
    else {
        return Err(tool_failure(id, &name, Failure::ChecksumMissing));
    };

    let tmp = std::env::temp_dir().join(format!("harness-tool-{id}-{}", std::process::id()));
    if !run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tmp.to_str().unwrap_or(""), &url],
    ) {
        let _ = std::fs::remove_file(&tmp);
        return Err(tool_failure(id, &name, Failure::BinaryMissing));
    }
    if let Err(message) = verify_asset(id, &name, &expected, sha256_of(&tmp)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(message);
    }
    if std::fs::copy(&tmp, &dest).is_ok() {
        set_executable(&dest);
        receipt::record_file(&dest);
        log(&format!("{id} instalado en {}", dest.display()));
    } else {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "no se pudo instalar {id} en {}: la copia fallo",
            dest.display()
        ));
    }
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

/// The suffix of the asset in the release of prim.
///
/// The release publishes the tools for x86_64-linux only. The aarch64 entry
/// comes back with its own assets when the tools can build there: until then
/// that platform has none, and a platform without assets is None, so the tool
/// is tolerated instead of demanded.
fn asset_suffix() -> Option<&'static str> {
    asset_suffix_for(std::env::consts::ARCH)
}

/// The suffix of the release for an architecture.
fn asset_suffix_for(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("x86_64-linux"),
        _ => None,
    }
}

/// Installs the tool of the release for this platform.
pub(crate) fn install_tool(id: &str, asset: &str) -> Result<(), String> {
    install_asset(id, asset, asset_suffix())
}

/// Installs the own + external skills into `dest`.
///
/// The levels are resolved in order: the canon (the Core), the harness, the
/// company, the project, the developer and the external ones. One name, one
/// level: the highest one wins.
///
/// The installer only writes the levels that are his (the canon, the harness
/// and the company). The project, the developer and the marketplace keep
/// theirs where they are: a name that chokes with a higher level is
/// reported, and a skill that is already there and is not his is never
/// overwritten.
pub(crate) fn install_skills(
    dest: &Path,
    manifest: &Manifest,
    source: &Path,
    installed: &[String],
) -> io::Result<()> {
    let mut nombres = Nombres::nuevos(dirs::home_dir().as_deref(), dest);

    // El canon lo escribe el binario del Core, en un directorio temporal: de
    // ahi se copia al destino, con la regla de no pisar lo que no es del
    // installer.
    let (staging, canon) = canon_del_core();
    let harness = candidatas_del_harness(manifest, source, installed);
    let empresa = candidatas_de_la_empresa();
    let proyecto = candidatas_del_proyecto();

    let resueltas = resolver_skills(&[
        (Nivel::Canon, nombres_de(&canon)),
        (Nivel::Harness, nombres_de(&harness)),
        (Nivel::Empresa, nombres_de(&empresa)),
        (Nivel::Proyecto, nombres_de(&proyecto)),
        (
            Nivel::Desarrollador,
            nombres_del_desarrollador(dest, &nombres),
        ),
        (
            Nivel::Externa,
            EXTERNAL_SKILLS
                .iter()
                .map(|(_, skill)| (*skill).to_string())
                .collect(),
        ),
    ]);

    // Se instalan las del installer, en orden de nivel: el canon, el harness
    // y la empresa.
    let mut instaladas = Vec::new();
    for nivel in [Nivel::Canon, Nivel::Harness, Nivel::Empresa] {
        for (nombre, resuelto) in &resueltas {
            if *resuelto != nivel {
                continue;
            }
            let Some(origen) = origen_de(nombre, nivel, &canon, &harness, &empresa) else {
                continue;
            };
            if instalar_skill(dest, &mut nombres, nombre, origen) {
                instaladas.push(nombre.clone());
            }
        }
    }
    log(&format!(
        "{} skills instaladas en {}",
        instaladas.len(),
        dest.display()
    ));

    // El proyecto y el desarrollador no son del installer: sus skills se
    // quedan donde estan. Si un nombre choca con un nivel mas alto, se
    // avisa: el canon manda.
    let canon_nombres = nombres_de(&canon);
    let harness_nombres = nombres_de(&harness);
    let empresa_nombres = nombres_de(&empresa);
    let nuestros: Vec<&String> = canon_nombres
        .iter()
        .chain(harness_nombres.iter())
        .chain(empresa_nombres.iter())
        .collect();
    for (nombre, _) in &proyecto {
        if nuestros.contains(&nombre) {
            log(&format!(
                "la skill {nombre} del proyecto choca con una de un nivel mas alto: el canon manda, renombra la del proyecto."
            ));
        }
    }

    if let Some(dir) = staging {
        let _ = std::fs::remove_dir_all(&dir);
    }
    if installed.iter().any(|id| id == agent::PI_AGENT) {
        ensure_node();
        install_external_skills();
    }
    Ok(())
}

/// Una skill candidata: el nombre y la carpeta de donde viene.
type Candidata = (String, PathBuf);

/// Los nombres de un nivel.
fn nombres_de(candidatas: &[Candidata]) -> Vec<String> {
    candidatas
        .iter()
        .map(|(nombre, _)| nombre.clone())
        .collect()
}

/// La carpeta de origen de una skill, segun el nivel que la gano.
fn origen_de<'a>(
    nombre: &str,
    nivel: Nivel,
    canon: &'a [Candidata],
    harness: &'a [Candidata],
    empresa: &'a [Candidata],
) -> Option<&'a Path> {
    let candidatas = match nivel {
        Nivel::Canon => canon,
        Nivel::Harness => harness,
        Nivel::Empresa => empresa,
        _ => return None,
    };
    candidatas
        .iter()
        .find(|(candidato, _)| candidato == nombre)
        .map(|(_, origen)| origen.as_path())
}

/// Los niveles de las skills, en orden de prioridad: gana el de arriba.
///
/// El canon (el Core) es el piso: sus reglas las valida el Core, no las
/// skills. Por eso las preferencias del desarrollador van abajo: no pueden
/// debilitar una garantia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Nivel {
    /// El canon de prim: lo publica el Core.
    Canon,
    /// Las skills de la casa: las del harness.
    Harness,
    /// Las de la empresa: las declara su configuracion.
    Empresa,
    /// Las del proyecto: `.agents/skills/` del proyecto.
    Proyecto,
    /// Las del desarrollador: las que hay en `~/.agents/skills/`.
    Desarrollador,
    /// Las del marketplace.
    Externa,
}

/// Resuelve las skills por nivel: un nombre, un nivel.
///
/// El nivel mas alto manda: el canon le gana a la empresa, y la empresa al
/// proyecto. Las del desarrollador y las externas van ultimas.
pub(crate) fn resolver_skills(niveles: &[(Nivel, Vec<String>)]) -> Vec<(String, Nivel)> {
    let mut ordenados: Vec<(Nivel, Vec<String>)> = niveles.to_vec();
    ordenados.sort_by_key(|(nivel, _)| *nivel);
    let mut resueltas: Vec<(String, Nivel)> = Vec::new();
    for (nivel, nombres) in ordenados {
        for nombre in nombres {
            if resueltas.iter().any(|(existente, _)| existente == &nombre) {
                continue;
            }
            resueltas.push((nombre.clone(), nivel));
        }
    }
    resueltas
}

/// Los nombres de skills que son del installer.
///
/// Son del installer los que estan en su receipt (los de una corrida
/// anterior) y los que puso en esta. Lo demas es del desarrollador o del
/// proyecto: eso no se pisa, se avisa.
struct Nombres {
    /// Los nombres del installer.
    nuestros: BTreeSet<String>,
}

impl Nombres {
    /// Los nombres que el installer es el dueno, segun su receipt.
    fn nuevos(home: Option<&Path>, dest: &Path) -> Nombres {
        let mut nuestros = BTreeSet::new();
        let (Some(_home), Some(receipt)) = (home, home.and_then(receipt::load)) else {
            return Nombres { nuestros };
        };
        for entrada in receipt
            .entries
            .iter()
            .filter(|e| e.kind == receipt::Kind::Dir)
        {
            let path = PathBuf::from(&entrada.path);
            if path.parent() != Some(dest) {
                continue;
            }
            if let Some(nombre) = path.file_name() {
                nuestros.insert(nombre.to_string_lossy().into_owned());
            }
        }
        Nombres { nuestros }
    }

    /// Si ese nombre es del installer.
    fn es_nuestro(&self, nombre: &str) -> bool {
        self.nuestros.contains(nombre)
    }

    /// El nombre pasa a ser del installer.
    fn marcar(&mut self, nombre: &str) {
        self.nuestros.insert(nombre.to_string());
    }
}

/// Instala una skill en el destino.
///
/// Si el destino ya existe y no es del installer, no se pisa: se avisa y se
/// sigue. Si es del installer, se refresca.
fn instalar_skill(dest: &Path, nombres: &mut Nombres, nombre: &str, origen: &Path) -> bool {
    let target = dest.join(nombre);
    if target.exists() && !nombres.es_nuestro(nombre) {
        err(&format!(
            "la skill {nombre} ya existe en {} y no es del installer; no se pisa.",
            dest.display()
        ));
        return false;
    }
    let _ = std::fs::remove_dir_all(&target);
    match copy_dir(origen, &target) {
        Ok(()) => {
            receipt::record_tree(&target);
            nombres.marcar(nombre);
            true
        }
        Err(e) => {
            err(&format!("no se pudo instalar la skill {nombre}: {e}"));
            false
        }
    }
}

/// Writes the canon of prim: the skills the Core publishes.
///
/// The canon is not copied from the harness: the `prim-mcp` binary writes it,
/// because the Core is its source. The bytes are the ones the Core serves by
/// MCP, so the digest of the installed copy is the digest of the canon.
///
/// The Core writes into a temporary directory: from there each skill is
/// copied to the destination, with the rule of not overwriting what is not
/// the installer's (the developer's own skills live in the same place).
///
/// Returns the temporary directory (to delete it) and the candidates.
fn canon_del_core() -> (Option<PathBuf>, Vec<Candidata>) {
    let Some(bin) = prim_mcp_bin() else {
        err("no se encontro prim-mcp; el canon no se instalo (continuo).");
        return (None, Vec::new());
    };
    let tmp = std::env::temp_dir().join(format!("prim-canon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let Ok(output) = Command::new(&bin)
        .arg("--install-skills")
        .arg(&tmp)
        .output()
    else {
        err("no se pudo ejecutar prim-mcp; el canon no se instalo (continuo).");
        let _ = std::fs::remove_dir_all(&tmp);
        return (None, Vec::new());
    };
    if !output.status.success() {
        err("prim-mcp no pudo escribir el canon (continuo).");
        let _ = std::fs::remove_dir_all(&tmp);
        return (None, Vec::new());
    }
    let mut candidatas = Vec::new();
    if let Ok(entradas) = std::fs::read_dir(&tmp) {
        for entrada in entradas.filter_map(|e| e.ok()) {
            let nombre = entrada.file_name().to_string_lossy().into_owned();
            if !nombre
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                continue;
            }
            if !entrada.path().is_dir() {
                continue;
            }
            candidatas.push((nombre, entrada.path()));
        }
    }
    (Some(tmp), candidatas)
}

/// The binary of the Core: the one that writes the canon.
///
/// It lives in `~/.local/bin` (the installer installs it as a tool) or
/// somewhere on the PATH.
fn prim_mcp_bin() -> Option<PathBuf> {
    if let Some(home) = dirs::home_dir() {
        let path = home.join(".local/bin/prim-mcp");
        if path.is_file() {
            return Some(path);
        }
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join("prim-mcp"))
        .find(|p| p.is_file())
}

/// The embedding model: multilingual, small, Apache-2.0 (MIT for the model).
///
/// Pinned: the vectors in the corpus belong to this model, and changing it
/// means re-embedding everything (`docs reembed`).
const EMBED_MODEL_REPO: &str = "intfloat/multilingual-e5-small";
const EMBED_MODEL_FILE: &str = "model.onnx";
const EMBED_MODEL_SHA256: &str = "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665";
const EMBED_TOKENIZER_FILE: &str = "tokenizer.json";
const EMBED_TOKENIZER_SHA256: &str =
    "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39";

/// D2 version that the harness installs. Pinned: the diagram output has to be
/// reproducible.
const D2_VERSION: &str = "0.9.0";

/// Ensures D2 is available: the engine behind the diagrams skill.
///
/// The official release is a static binary, so there is nothing to install
/// besides the file itself. The tarball is verified against the SHA256SUMS
/// the release publishes: a checksum that does not match installs nothing.
fn ensure_d2() {
    if which("d2") {
        return;
    }
    let Some(arch) = d2_arch() else {
        err("arquitectura sin soporte para D2 (continuo).");
        return;
    };
    let asset = format!("d2-v{D2_VERSION}-linux-{arch}.tar.gz");
    let url = format!("https://github.com/terrastruct/d2/releases/download/v{D2_VERSION}/{asset}");
    let sums_url =
        format!("https://github.com/terrastruct/d2/releases/download/v{D2_VERSION}/SHA256SUMS");
    let tmp = std::env::temp_dir().join(format!("harness-d2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::create_dir_all(&tmp);
    let tar = tmp.join("d2.tar.gz");
    if !run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tar.to_str().unwrap_or(""), &url],
    ) {
        err("no se pudo descargar D2 (continuo).");
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    }
    // The release publishes the sums of its assets: the tarball is checked
    // against them before it is opened.
    let Some(sums) = curl_text(&sums_url) else {
        err("no se pudo descargar SHA256SUMS de D2 (continuo sin verificar).");
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    };
    let Some(expected) = expected_sha256(&sums, &asset) else {
        err(&format!(
            "D2 no publica la suma de {asset} (continuo sin verificar)."
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    };
    match sha256_of(&tar) {
        Ok(actual) if actual == expected => {}
        Ok(actual) => {
            err(&format!(
                "el sha256 de {asset} no coincide ({actual} != {expected}); no se instala (continuo)."
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }
        Err(message) => {
            err(&format!(
                "no se pudo verificar {asset}: {message} (continuo)."
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }
    }
    let _ = run_ok(
        "tar",
        &[
            "-xzf",
            tar.to_str().unwrap_or(""),
            "-C",
            tmp.to_str().unwrap_or(""),
        ],
    );
    let binary = tmp.join(format!("d2-v{D2_VERSION}")).join("bin").join("d2");
    let Some(home) = dirs::home_dir() else {
        return;
    };
    let dest_dir = home.join(".local/bin");
    let _ = std::fs::create_dir_all(&dest_dir);
    let dest = dest_dir.join("d2");
    if std::fs::copy(&binary, &dest).is_ok() {
        set_executable(&dest);
        receipt::record_file(&dest);
        log("D2 instalado en ~/.local/bin/d2");
    } else {
        err("no se pudo instalar D2 (continuo).");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Downloads the embedding model and its tokenizer, so the embedder can run
/// locally: no API, no service, and the vectors stay ours when the chat
/// provider changes.
fn ensure_embed_model() {
    let Some(home) = dirs::home_dir() else {
        return;
    };
    let dir = home.join(".local/share/prim/harness/models");
    if std::fs::create_dir_all(&dir).is_err() {
        err("no se pudo crear el directorio del modelo (continuo).");
        return;
    }
    let base = format!("https://huggingface.co/{EMBED_MODEL_REPO}/resolve/main/onnx");
    download_model(
        &dir,
        EMBED_MODEL_FILE,
        &format!("{base}/{EMBED_MODEL_FILE}"),
        EMBED_MODEL_SHA256,
    );
    download_model(
        &dir,
        EMBED_TOKENIZER_FILE,
        &format!("{base}/{EMBED_TOKENIZER_FILE}"),
        EMBED_TOKENIZER_SHA256,
    );
}

/// Downloads one model file and checks its sha256.
fn download_model(dir: &Path, name: &str, url: &str, sha256: &str) {
    let dest = dir.join(name);
    if dest.is_file() {
        return;
    }
    let tmp = dir.join(format!("{name}.part"));
    if !run_ok(
        "curl",
        &[
            "-4",
            "-fL",
            "--retry",
            "2",
            "-o",
            tmp.to_str().unwrap_or(""),
            url,
        ],
    ) {
        err(&format!("no se pudo descargar {name} (continuo)."));
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    match sha256_of(&tmp) {
        Ok(actual) if actual == sha256 => {
            if std::fs::rename(&tmp, &dest).is_ok() {
                receipt::record_file(&dest);
                log(&format!("modelo instalado: {}", dest.display()));
            }
        }
        Ok(_) => {
            err(&format!("el sha256 de {name} no coincide (continuo)."));
            let _ = std::fs::remove_file(&tmp);
        }
        Err(message) => {
            err(&format!(
                "no se pudo verificar {name}: {message} (continuo)."
            ));
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// The sha256 of a file, in hex.
pub(crate) fn sha256_of(path: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("sha256sum fallo".to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string())
}

/// The sha256 that a sums file gives to an asset.
///
/// The sums files of the upstream releases have one line per asset:
/// `<sha256>  <filename>`. The name is the lookup key, so the line of the
/// asset is found even when the file lists many of them.
pub(crate) fn expected_sha256(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let sum = parts.next()?;
        let name = parts.next()?;
        (name.trim_start_matches('*') == asset).then(|| sum.to_string())
    })
}

/// The architecture name that D2 uses in its releases.
fn d2_arch() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some("amd64"),
        "aarch64" => Some("arm64"),
        _ => None,
    }
}

/// Marks a file as executable.
pub(crate) fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
}

/// Fetches a URL body as text (IPv4 forced).
fn curl_text(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-4", "-fsSL", url])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Ensures Node/npx is available (external skills install via `npx skills add`).
///
/// Installs the official Node tarball into ~/.local/node if missing, so the
/// harness can install external skills standalone (without rig). The tarball
/// is verified against the SHASUMS256.txt the release publishes: a checksum
/// that does not match installs nothing.
fn ensure_node() {
    if has_npx() {
        return;
    }
    let Some(home) = dirs::home_dir() else { return };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => {
            err(&format!(
                "arch {other} no soportada para Node (continuo sin externas)"
            ));
            return;
        }
    };
    let Some(ver) = node_latest_version() else {
        err("no se pudo resolver version de Node (continuo sin externas)");
        return;
    };
    log(&format!(
        "Instalando Node.js {ver} (requerido por skills externas)..."
    ));
    let asset = format!("node-{ver}-linux-{arch}.tar.xz");
    let node_dir = home.join(".local").join("node");
    let tmp = std::env::temp_dir().join(format!("harness-node-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let tar = tmp.join("node.tar.xz");
    let url = format!("https://nodejs.org/dist/{ver}/{asset}");
    // Node publishes the sums of every asset of the release: the tarball is
    // checked against them before it is opened.
    let sums_url = format!("https://nodejs.org/dist/{ver}/SHASUMS256.txt");
    let Some(sums) = curl_text(&sums_url) else {
        err("no se pudo descargar SHASUMS256.txt de Node (continuo sin externas)");
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    };
    let Some(expected) = expected_sha256(&sums, &asset) else {
        err(&format!(
            "Node no publica la suma de {asset} (continuo sin externas)"
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    };
    if !run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tar.to_str().unwrap_or(""), &url],
    ) {
        err("no se pudo descargar Node.js (continuo sin externas)");
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    }
    match sha256_of(&tar) {
        Ok(actual) if actual == expected => {}
        Ok(actual) => {
            err(&format!(
                "el sha256 de {asset} no coincide ({actual} != {expected}); no se instala (continuo sin externas)."
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }
        Err(message) => {
            err(&format!(
                "no se pudo verificar {asset}: {message} (continuo sin externas)"
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }
    }
    let _ = std::fs::create_dir_all(&node_dir);
    let _ = run_ok(
        "tar",
        &[
            "-xf",
            tar.to_str().unwrap_or(""),
            "-C",
            node_dir.to_str().unwrap_or(""),
            "--strip-components=1",
        ],
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Resolves the latest Node version (vX.Y.Z) from the dist index.
fn node_latest_version() -> Option<String> {
    let body = curl_text("https://nodejs.org/dist/index.json")?;
    let after = body.split_once("\"version\"")?.1;
    let value = after.split_once(':')?.1;
    let rest = value.split_once('"')?.1;
    Some(rest.split_once('"')?.0.to_string())
}

/// Updates external skills to their latest version (`skills update`).
fn run_update() -> io::Result<()> {
    if !has_npx() {
        err("npx no disponible; no se pueden actualizar skills externas.");
        return Ok(());
    }
    log("Actualizando skills externas (skills update)...");
    let _ = run_npx(&["-y", "skills", "update", "--global", "--yes"]);
    ok("Actualizacion de skills externas completa.");
    Ok(())
}

/// Uninstalls everything this installer wrote.
///
/// The receipt says what was written and the hash of each file: the uninstall
/// removes exactly that, and leaves alone what changed since the install.
///
/// The external skills go through the skills CLI: they are installed from
/// their own source, so their own command removes them. The list is the full
/// one: a skill that the installer no longer installs can still have a copy
/// left over from an earlier install.
fn run_uninstall() -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("sin HOME"))?;

    // External skills: remove by name via the skills CLI.
    if has_npx() {
        for (_, skill) in EXTERNAL_SKILLS_TODAS {
            log(&format!("Quitando skill externa {skill}..."));
            let _ = run_npx(&["-y", "skills", "remove", skill, "--yes"]);
        }
    } else {
        err("npx no disponible; no se pueden quitar las skills externas.");
    }

    let skipped = receipt::remove_all(&home);
    for skip in &skipped {
        err(&skip.message());
    }
    if skipped.is_empty() {
        ok("Desinstalado: el harness quito lo que habia instalado.");
    } else {
        ok("Desinstalado: quedo algo que no era del harness (arriba).");
    }
    Ok(())
}

/// ~/.agents/skills — the unified destination (a Pi scan root).
fn agents_skills_dir(home: &Path) -> PathBuf {
    home.join(".agents").join("skills")
}

/// Las skills del harness: las de los agentes instalados.
///
/// El harness es la casa: sus skills van despues del canon y antes de la
/// empresa.
fn candidatas_del_harness(
    manifest: &Manifest,
    source: &Path,
    installed: &[String],
) -> Vec<Candidata> {
    let mut candidatas = Vec::new();
    for id in installed {
        let Some(agent) = manifest.agent(id) else {
            err(&format!(
                "el manifest no declara el agente {id} (continuo)."
            ));
            continue;
        };
        for (name, dir) in manifest.skill_names(agent) {
            let from = source.join(&dir);
            if !from.is_dir() {
                continue;
            }
            candidatas.push((name, from));
        }
    }
    candidatas
}

/// Las skills de la empresa: las que declara su configuracion.
///
/// La empresa dice cuales son suyas y donde estan (`skills.dir` y
/// `skills.names`). El canon manda: si una skill de la empresa tiene el
/// nombre de una del canon, la del canon gana.
fn candidatas_de_la_empresa() -> Vec<Candidata> {
    let organizacion = agent::organizacion();
    let dir = PathBuf::from(&organizacion.skills.dir);
    let mut candidatas = Vec::new();
    for nombre in &organizacion.skills.names {
        let origen = dir.join(nombre);
        if !origen.is_dir() {
            err(&format!(
                "la skill {nombre} de la empresa no esta en {} (continuo).",
                dir.display()
            ));
            continue;
        }
        candidatas.push((nombre.clone(), origen));
    }
    candidatas
}

/// Las skills del proyecto: las de `.agents/skills/`, en el directorio donde
/// corre el installer.
///
/// No se copian: no son del installer. Se quedan en el proyecto, que es donde
/// las usa su agente.
fn candidatas_del_proyecto() -> Vec<Candidata> {
    let Ok(cwd) = std::env::current_dir() else {
        return Vec::new();
    };
    let dir = cwd.join(".agents").join("skills");
    let Ok(entradas) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    entradas
        .filter_map(|entrada| entrada.ok())
        .filter(|entrada| entrada.path().is_dir())
        .map(|entrada| {
            (
                entrada.file_name().to_string_lossy().into_owned(),
                entrada.path(),
            )
        })
        .collect()
}

/// Las skills del desarrollador: las que ya estan en el destino y no son del
/// installer.
///
/// El destino es el mismo donde instala el installer, asi que lo que hay ahi
/// y no esta en su receipt es del desarrollador (o de una corrida anterior que
/// no dejo el receipt): eso no se pisa.
fn nombres_del_desarrollador(dest: &Path, nombres: &Nombres) -> Vec<String> {
    let Ok(entradas) = std::fs::read_dir(dest) else {
        return Vec::new();
    };
    entradas
        .filter_map(|entrada| entrada.ok())
        .filter(|entrada| entrada.path().is_dir())
        .map(|entrada| entrada.file_name().to_string_lossy().into_owned())
        .filter(|nombre| !nombres.es_nuestro(nombre))
        .collect()
}

/// Installs external skills from source with the `skills` CLI (updatable).
fn install_external_skills() {
    if !has_npx() {
        err("npx no disponible; se omiten las skills externas (Node lo instala devlab).");
        return;
    }
    for (repo, skill) in EXTERNAL_SKILLS {
        log(&format!("Instalando skill externa {repo} ({skill})..."));
        let ok_install = run_npx(&[
            "-y", "skills", "add", repo, "--skill", skill, "--agent", "pi", "--global", "--copy",
            "--yes",
        ]);
        if !ok_install {
            err(&format!("fallo instalando {repo} ({skill}) (continuo)"));
        }
    }
}

// --- helpers ----------------------------------------------------------------

/// Where devlab installs Node. Not always on a non-interactive shell's PATH
/// (that only happens via .zshrc), so we look here directly and prepend it when
/// running npx — otherwise npx's shebang fails to find `node`.
fn node_bin_dir() -> Option<PathBuf> {
    let dir = dirs::home_dir()?.join(".local").join("node").join("bin");
    dir.is_dir().then_some(dir)
}

fn has_npx() -> bool {
    which("npx")
        || node_bin_dir()
            .map(|d| d.join("npx").is_file())
            .unwrap_or(false)
}

/// Runs npx with ~/.local/node/bin prepended to PATH so both npx and the `node`
/// its shebang invokes resolve even in a bare non-interactive environment.
fn run_npx(args: &[&str]) -> bool {
    let mut cmd = Command::new("npx");
    cmd.args(args);
    if let Some(node_dir) = node_bin_dir() {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs: Vec<PathBuf> = vec![node_dir];
        dirs.extend(std::env::split_paths(&path));
        if let Ok(joined) = std::env::join_paths(dirs) {
            cmd.env("PATH", joined);
        }
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

pub(crate) fn run_ok(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Is `bin` on PATH? (adds .exe/.cmd on Windows for local dev/testing).
fn which(bin: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    std::env::split_paths(&path).any(|dir| {
        exts.iter().any(|ext| {
            let mut p = dir.join(bin);
            if !ext.is_empty() {
                p.set_extension(&ext[1..]);
            }
            p.is_file()
        })
    })
}

/// Recursively copies a directory tree.
pub(crate) fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// A temp directory of its own for the test.
    fn scratch(name: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!("prim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("scratch dir");
        base
    }

    /// The highest level wins: the canon beats the company and the project.
    ///
    /// The canon is the floor: its rules are validated by the Core, not by the
    /// skills. That is why the developer's preferences go last: they cannot
    /// weaken a guarantee.
    #[test]
    fn el_nivel_mas_alto_gana() {
        let resueltas = resolver_skills(&[
            (
                Nivel::Empresa,
                vec!["ticket".to_string(), "estilo".to_string()],
            ),
            (Nivel::Proyecto, vec!["ticket".to_string()]),
            (Nivel::Canon, vec!["ticket".to_string()]),
            (Nivel::Desarrollador, vec!["ticket".to_string()]),
        ]);
        assert_eq!(resueltas.len(), 2, "{resueltas:?}");
        assert_eq!(resueltas[0], ("ticket".to_string(), Nivel::Canon));
        assert_eq!(resueltas[1], ("estilo".to_string(), Nivel::Empresa));
    }

    /// The installer does not overwrite what is not his.
    ///
    /// The developer's own skills live in the same place the installer writes
    /// to: a name that is there and is not in his receipt stays, and he says
    /// so.
    #[test]
    fn no_pisa_lo_que_no_es_suyo() {
        let base = scratch("ajena");
        let dest = base.join("skills");
        std::fs::create_dir_all(dest.join("mia")).expect("dir");
        std::fs::write(dest.join("mia/SKILL.md"), "del desarrollador").expect("write");
        let origen = base.join("origen");
        std::fs::create_dir_all(&origen).expect("dir");
        std::fs::write(origen.join("SKILL.md"), "del installer").expect("write");

        let mut nombres = Nombres::nuevos(Some(&base), &dest);
        let instalada = instalar_skill(&dest, &mut nombres, "mia", &origen);

        assert!(!instalada, "no se instala encima de lo ajeno");
        let contenido = std::fs::read_to_string(dest.join("mia/SKILL.md")).expect("read");
        assert_eq!(contenido, "del desarrollador", "lo ajeno queda como estaba");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// What the installer wrote, he refreshes it.
    #[test]
    fn lo_suyo_se_refresca() {
        let base = scratch("propia");
        let dest = base.join("skills");
        std::fs::create_dir_all(&dest).expect("dir");
        let origen = base.join("origen");
        std::fs::create_dir_all(&origen).expect("dir");
        std::fs::write(origen.join("SKILL.md"), "del installer").expect("write");

        let mut nombres = Nombres::nuevos(Some(&base), &dest);
        nombres.marcar("mia");
        let instalada = instalar_skill(&dest, &mut nombres, "mia", &origen);

        assert!(instalada, "lo suyo se reinstala");
        let contenido = std::fs::read_to_string(dest.join("mia/SKILL.md")).expect("read");
        assert_eq!(contenido, "del installer");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// --agents is separated from the rest, in both forms, and the rest stays
    /// intact: the subcommand (update, uninstall, --skills-only) is kept.
    #[test]
    fn split_agents_arg_matrix() {
        let cases: Vec<(&str, Vec<&str>, Vec<&str>, Option<&str>)> = vec![
            (
                "split form after key",
                vec!["--agents", "pi", "update"],
                vec!["update"],
                Some("pi"),
            ),
            (
                "split form before keys",
                vec!["--agents", "pi,otro"],
                vec![],
                Some("pi,otro"),
            ),
            ("equals form", vec!["--agents=pi"], vec![], Some("pi")),
            (
                "no agents at all",
                vec!["--skills-only"],
                vec!["--skills-only"],
                None,
            ),
            ("dangling flag keeps rest", vec!["--agents"], vec![], None),
        ];
        for (name, input, rest, agents) in cases {
            let (got_agents, got_rest) = split_agents_arg(&s(&input));
            assert_eq!(got_rest, s(&rest), "{name}");
            assert_eq!(got_agents.as_deref(), agents, "{name}");
        }
    }

    /// The list of agents is split by comma, without spaces nor empties.
    #[test]
    fn parse_agents_matrix() {
        let cases: Vec<(&str, Vec<&str>)> = vec![
            ("one", vec!["pi"]),
            ("two", vec!["pi", "otro"]),
            ("spaces", vec!["pi", "otro"]),
            ("empty", vec![]),
            ("trailing comma", vec!["pi"]),
        ];
        for (name, expected) in cases {
            let list = match name {
                "one" => "pi",
                "two" => "pi,otro",
                "spaces" => " pi , otro ",
                "empty" => "",
                _ => "pi,",
            };
            let got = parse_agents(list);
            let expected: Vec<String> = expected.iter().map(|x| x.to_string()).collect();
            assert_eq!(got, expected, "{name}");
        }
    }

    /// El canon de prim no tiene copias en el harness.
    ///
    /// Las skills del canon las publica el Core y las instala el propio Core
    /// (`prim-mcp --install-skills`). El harness guarda solo las suyas: si una
    /// copia vuelve a aparecer, hay dos fuentes para la misma regla.
    #[test]
    fn el_harness_no_guarda_copias_del_canon() {
        let canon = ["ticket", "research", "ingest", "grilling", "memory", "oas"];
        for skill in canon {
            let ruta = Path::new("../skills").join(skill);
            assert!(
                !ruta.exists(),
                "el canon {skill} tiene una copia en el harness: {}",
                ruta.display()
            );
        }
    }

    /// The subcommand is recognized by its verb.
    #[test]
    fn the_subcommand_is_classified() {
        let cases: Vec<(&str, Subcommand)> = vec![
            ("--skills-only", Subcommand::SkillsOnly),
            ("skills-only", Subcommand::SkillsOnly),
            ("update", Subcommand::Update),
            ("uninstall", Subcommand::Uninstall),
            ("", Subcommand::Install),
            ("--otra-cosa", Subcommand::Install),
        ];
        for (arg, expected) in cases {
            let got = classify(&s(&[arg]));
            assert_eq!(got, expected, "{arg}");
        }
    }

    /// The suffix of the asset has to be the one of the platform: the release
    /// does not publish the other.
    #[test]
    fn the_asset_suffix_matches_the_platform() {
        let got = asset_suffix();
        assert_eq!(got.is_some(), cfg!(target_arch = "x86_64"));
        if let Some(suffix) = got {
            assert!(suffix.ends_with("-linux"), "{suffix}");
        }
    }

    /// A platform without assets in the release is tolerated: the tool does
    /// not exist there, it is not an incomplete release. The release builds
    /// the tools for x86_64-linux only.
    #[test]
    fn a_platform_without_assets_has_no_suffix() {
        assert_eq!(asset_suffix_for("x86_64"), Some("x86_64-linux"));
        assert_eq!(asset_suffix_for("aarch64"), None);
        assert_eq!(asset_suffix_for("riscv64"), None);
    }

    /// A declared and asked asset that cannot be downloaded or verified is
    /// fatal: the release has to publish the full set for this platform.
    ///
    /// The only exception is the architecture without support: the tool does
    /// not exist for that platform, it is not an incomplete release.
    #[test]
    fn a_missing_or_unverified_asset_is_fatal() {
        // (failure, the reason that has to be in the message)
        let cases: Vec<(Failure, &str)> = vec![
            (Failure::ChecksumMissing, "el release no trae el checksum"),
            (Failure::BinaryMissing, "el release no trae"),
            (Failure::HashMismatch, "el sha256"),
            (
                Failure::VerifyFailed("sha256sum fallo".to_string()),
                "no se pudo verificar",
            ),
        ];
        for (failure, needle) in cases {
            let message = tool_failure("visual", "visual-x86_64-linux", failure);
            assert!(message.contains("visual"), "{message}");
            assert!(message.contains(needle), "{message}");
            assert!(
                message.contains("tool visual"),
                "el mensaje tiene que decir que tool fallo: {message}"
            );
            assert!(
                message.contains("set completo para esta plataforma"),
                "{message}"
            );
        }
    }

    /// The architecture without suffix is tolerated: the tool does not exist
    /// for that platform, it is not an incomplete release.
    #[test]
    fn an_unsupported_platform_is_tolerated() {
        assert!(install_asset("visual", "visual", None).is_ok());
    }

    /// A verified asset is installed: it is not a failure.
    #[test]
    fn a_verified_asset_is_installed() {
        let got = verify_asset(
            "visual",
            "visual-x86_64-linux",
            "abc",
            Ok("abc".to_string()),
        );
        assert!(got.is_ok(), "{got:?}");
    }

    /// The sums file of a release has one line per asset: the sum and the
    /// name. The name is the lookup key, so the line of the asset is found
    /// even when the file lists many of them.
    #[test]
    fn the_expected_sha256_is_found_by_name() {
        let sums = "aaa  d2-v0.9.0-linux-amd64.tar.gz\n\
                    bbb  d2-v0.9.0-linux-arm64.tar.gz\n";
        assert_eq!(
            expected_sha256(sums, "d2-v0.9.0-linux-amd64.tar.gz"),
            Some("aaa".to_string())
        );
        assert_eq!(
            expected_sha256(sums, "d2-v0.9.0-linux-arm64.tar.gz"),
            Some("bbb".to_string())
        );
        assert_eq!(expected_sha256(sums, "d2-v0.9.0-linux-s390x.tar.gz"), None);
    }

    /// The sums of Node use the same shape, with the name of the tarball.
    #[test]
    fn the_node_sums_are_found_by_name() {
        let sums = "aaa  node-v22.14.0-linux-x64.tar.xz\n\
                    bbb  node-v22.14.0-linux-arm64.tar.xz\n";
        assert_eq!(
            expected_sha256(sums, "node-v22.14.0-linux-x64.tar.xz"),
            Some("aaa".to_string())
        );
    }

    /// The sums of a binary release mark the file with an asterisk: the
    /// lookup ignores it.
    #[test]
    fn the_expected_sha256_ignores_the_binary_marker() {
        let sums = "aaa *d2-v0.9.0-linux-amd64.tar.gz\n";
        assert_eq!(
            expected_sha256(sums, "d2-v0.9.0-linux-amd64.tar.gz"),
            Some("aaa".to_string())
        );
    }
}

#[cfg(test)]
mod e2e {
    //! The real download path: network and release.
    //!
    //! They need a temporary HOME (the installer mutates the host) and the
    //! published release. They run by hand
    //! (`cargo test -p harness-install -- --ignored`), not in CI: tying the
    //! suite to the release would make it fragile.

    use super::{install_tool, install_tools, Manifest};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// A temporary HOME, clean.
    fn temp_home(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("harness_e2e_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directorio");
        dir
    }

    /// The download: it fetches the asset, verifies the sha256 and leaves the
    /// binary executable in ~/.local/bin.
    ///
    /// It uses the asset of the installer, the one the release publishes today.
    #[test]
    #[ignore]
    fn la_descarga_se_verifica_y_deja_el_binario_ejecutable() {
        let home = temp_home("descarga");
        std::env::set_var("HOME", &home);
        install_tool("harness-install", "harness-install").expect("tool instalada");

        let dest = home.join(".local/bin/harness-install");
        assert!(dest.is_file(), "no se instalo el binario");
        let mode = std::fs::metadata(&dest)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "no es ejecutable");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The split: the coding agent gets the visual material and the tools of
    /// the RAG.
    ///
    /// `visual`, `docs` and `embed` are common tools: the Core calls `embed`
    /// (it runs on the machine of the VPS) and the coding agent reads and
    /// documents the documents.
    ///
    /// It needs the release to publish the tools: today it does not publish
    /// them yet (they are published when the branch merges). If they are
    /// missing, `install_tools` fails (an incomplete release is fatal) and the
    /// verification does not apply.
    #[test]
    #[ignore]
    fn el_agente_de_codigo_recibe_visual_y_el_rag() {
        let home = temp_home("reparto");
        std::env::set_var("HOME", &home);
        let manifest = Manifest::load(Path::new("../manifest.toml")).expect("manifest");
        let result = install_tools(&manifest, &["pi".to_string()]);

        let bin = home.join(".local/bin");
        if result.is_err() || !bin.join("visual").is_file() {
            eprintln!("el release todavia no publica las tools: verificacion sin aplicar");
            let _ = std::fs::remove_dir_all(&home);
            return;
        }
        assert!(
            bin.join("docs").exists(),
            "docs no le toca al agente de codigo"
        );
        assert!(
            bin.join("embed").exists(),
            "embed no le toca al agente de codigo"
        );
        let _ = std::fs::remove_dir_all(&home);
    }
}
