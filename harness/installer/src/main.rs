//! prim-skills-install — installs the agent-agnostic skills into the agent.
//! harness-install — installs and configures a coding agent.
//!
//! Two layers, one component:
//!   - AGENT RUNTIME (agent.rs): Pi + gentle-ai + Pi settings.
//!   - AGENT CONFIG: skills (own + external) into ~/.agents/skills, plus curation
//!     (instructions into AGENTS.md, Engram local, skill-registry refresh).
//!
//! ~/.agents/skills is a scan root for Pi, so skills land where Pi reads them.
//! Target agent: Pi (for now); harness is meant to configure different agents.
//!
//! Subcommands:
//!   (none)        install the agent runtime + skills + curation
//!   --skills-only install only the skills (no runtime), for lighter setups
//!   --memory-only install only Engram (memory), with Pi as runtime
//!   update        update external skills to latest (`skills update`)
//!   uninstall     remove managed skills
//!
//! Dependencies: uv (agent runtime; ensured here if missing), Node/npx (external
//! skills), git (sparse clone), curl/bash (official agent installers).

use manifest::Manifest;
use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

mod agent;
mod manifest;

const BLUE: &str = "\x1b[1;34m";
const GREEN: &str = "\x1b[1;32m";
const RED: &str = "\x1b[1;31m";
const RESET: &str = "\x1b[0m";

/// The monorepo, cloned (sparse) to learn the names of the own skills.
const SKILLS_REPO: &str = "https://github.com/bit-crew/prim.git";
/// Subpath inside the monorepo holding this component's skills.
const SKILLS_SUBPATH: &str = "harness/skills";
/// Where the release publishes the tools (the binaries the agents need).
const RELEASE_BASE: &str = "https://github.com/bit-crew/prim/releases/download/latest";

/// External skills installed from source via the `skills` CLI.
/// (repo, skill-name-or-"*")
const EXTERNAL_SKILLS: &[(&str, &str)] = &[
    ("tt-a1i/archify", "archify"),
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
        Subcommand::MemoryOnly => run_memory_only(),
        Subcommand::Install => run_install(agents.as_deref()),
    };
    if let Err(e) = result {
        err(&format!("fallo: {e}"));
        std::process::exit(1);
    }
}

/// El subcomando que pide la linea de argumentos.
#[derive(Debug, PartialEq, Eq)]
enum Subcommand {
    Install,
    Update,
    Uninstall,
    SkillsOnly,
    MemoryOnly,
}

/// Que subcomando es: el primero de los argumentos que no son `--agents`.
///
/// Sin subcomando, la instalacion completa (runtime + skills + curaduria).
fn classify(rest: &[String]) -> Subcommand {
    match rest.first().map(String::as_str) {
        Some("update") => Subcommand::Update,
        Some("uninstall") => Subcommand::Uninstall,
        Some("--skills-only") | Some("skills-only") => Subcommand::SkillsOnly,
        Some("--memory-only") | Some("memory-only") => Subcommand::MemoryOnly,
        _ => Subcommand::Install,
    }
}

/// Separa `--agents <lista>` (o `--agents=<lista>`) del resto de los argumentos.
///
/// Sin el flag, se instalan los agentes que declara el manifest.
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

/// La lista de agentes del flag: separada por coma, sin vacios.
fn parse_agents(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// Install only the skills (own + external) into ~/.agents/skills. No runtime.
fn run_skills_only() -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("sin HOME"))?;
    let dest = agents_skills_dir(&home);
    std::fs::create_dir_all(&dest)?;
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
                    let _ = install_skills(&dest, &manifest, &content, &agents);
                }
                Err(message) => err(&format!("{message} (continuo).")),
            }
            let _ = std::fs::remove_dir_all(&content);
        }
        None => err("no se pudo clonar prim (continuo)."),
    }
    ok("Skills instaladas/actualizadas en ~/.agents/skills (solo skills).");
    Ok(())
}

/// Install only Engram (the memory), with Pi as the runtime.
///
/// Memory without harness: no gentle-ai, no gentle-pi, no skills, no theme.
fn run_memory_only() -> io::Result<()> {
    agent::install_memory_only();
    ok("Engram instalado y configurado (solo memoria).");
    Ok(())
}

/// Full install: install the runtime, the tools and the content of every agent.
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

    ensure_d2();

    // Curation installs the skills in-process (no curl|sh recursion).
    //
    // Las tools van antes que las skills: si una tool requerida no se puede
    // bajar o verificar, la instalacion aborta en ese punto (no se siguen
    // instalando skills) y el motivo sube para que el proceso salga con
    // codigo distinto de 0.
    let failure: RefCell<Option<String>> = RefCell::new(None);
    agent::curate(&wanted, |manifest, source, installed| {
        if let Err(reason) = install_tools(manifest, installed) {
            err(&reason);
            failure.replace(Some(reason));
            return;
        }
        let _ = install_skills(&dest, manifest, source, installed);
    });
    if failure.into_inner().is_some() {
        return Err(io::Error::other(
            "instalacion abortada: una tool requerida no se pudo bajar o verificar",
        ));
    }

    ok("Agente instalado y configurado (runtime + skills + curaduria).");
    Ok(())
}

/// Instala las herramientas de cada agente.
///
/// Las comunes van a todos; las del rol, solo a ese agente. El modelo de
/// embeddings se baja solo si alguna tool instalada lo necesita: el agente de
/// codigo no lo usa, y son 100 MB que no tiene por que estar en su maquina.
fn install_tools(manifest: &Manifest, wanted: &[String]) -> Result<(), String> {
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

/// El resultado de bajar y verificar el asset de una tool.
///
/// La parte pura del veredicto: sin red, sin disco.
#[derive(Debug, PartialEq, Eq)]
enum Download {
    /// La plataforma no publica assets (la tool no existe para ella).
    NoPlatformSuffix,
    /// El checksum no se pudo bajar.
    ChecksumMissing,
    /// El binario no se pudo bajar.
    BinaryMissing,
    /// El binario se bajo, pero su sha256 no coincide.
    HashMismatch,
    /// El sha256 no se pudo calcular.
    VerifyFailed(String),
    /// Bajado y verificado.
    Verified,
}

/// El veredicto de una tool: instalada, tolerada o fallida.
#[derive(Debug, PartialEq, Eq)]
enum ToolVerdict {
    /// El binario esta verificado: se puede instalar.
    Installed,
    /// La tool no existe para esta plataforma: aviso, no falla.
    Unsupported,
    /// La tool pedida no se pudo bajar o verificar: falla la instalacion.
    /// El mensaje dice que falto, por que y que el release tiene que venir
    /// completo: un release no lleva medio set.
    Failed(String),
}

/// Como se clasifica el resultado de la descarga de una tool.
///
/// Un release publica el set completo por target: si un asset declarado y
/// pedido falta o no verifica, el release esta incompleto y la instalacion
/// falla. Solo la arquitectura sin soporte se tolera (la tool no existe para
/// esa plataforma).
fn classify_download(download: &Download, id: &str, name: &str) -> ToolVerdict {
    let reason = match download {
        Download::Verified => return ToolVerdict::Installed,
        Download::NoPlatformSuffix => return ToolVerdict::Unsupported,
        Download::ChecksumMissing => format!("el release no trae el checksum de {name}"),
        Download::BinaryMissing => format!("el release no trae {name}"),
        Download::HashMismatch => format!("el sha256 de {name} no coincide"),
        Download::VerifyFailed(detail) => format!("no se pudo verificar {name}: {detail}"),
    };
    ToolVerdict::Failed(format!(
        "{reason} (tool {id}); el release tiene que publicar el set completo para esta plataforma"
    ))
}

/// Baja una herramienta del release y la verifica con su sha256.
///
/// El binario va a `~/.local/bin`, que ya esta en el PATH de la sesion. Un
/// checksum que no coincide no se instala: el archivo se borra.
///
/// Si el asset declarado y pedido no se puede bajar o verificar, la tool se
/// considera fallida y la instalacion entera falla: un release publica el set
/// completo por target, asi que un asset que falta es un release roto.
fn install_tool(id: &str, asset: &str) -> Result<(), String> {
    let Some(suffix) = asset_suffix() else {
        return verdict_result(id, classify_download(&Download::NoPlatformSuffix, id, ""));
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
        return verdict_result(id, classify_download(&Download::ChecksumMissing, id, &name));
    };

    let tmp = std::env::temp_dir().join(format!("harness-tool-{id}-{}", std::process::id()));
    if !run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tmp.to_str().unwrap_or(""), &url],
    ) {
        let _ = std::fs::remove_file(&tmp);
        return verdict_result(id, classify_download(&Download::BinaryMissing, id, &name));
    }
    let download = match sha256_of(&tmp) {
        Ok(actual) if actual == expected => Download::Verified,
        Ok(_) => Download::HashMismatch,
        Err(message) => Download::VerifyFailed(message),
    };
    let verdict = classify_download(&download, id, &name);
    if !matches!(verdict, ToolVerdict::Installed) {
        let _ = std::fs::remove_file(&tmp);
        return verdict_result(id, verdict);
    }
    if std::fs::copy(&tmp, &dest).is_ok() {
        set_executable(&dest);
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

/// Traduce el veredicto de una tool al resultado de la instalacion.
///
/// Lo no soportado es un aviso (la tool no existe para esa plataforma); lo
/// fallido corta la instalacion.
fn verdict_result(id: &str, verdict: ToolVerdict) -> Result<(), String> {
    match verdict {
        ToolVerdict::Installed => Ok(()),
        ToolVerdict::Unsupported => {
            err(&format!("arquitectura sin soporte para {id} (continuo)."));
            Ok(())
        }
        ToolVerdict::Failed(message) => Err(message),
    }
}

/// El sufijo del asset en el release de prim.
fn asset_suffix() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some("x86_64-linux"),
        "aarch64" => Some("aarch64-linux"),
        _ => None,
    }
}

/// Install own + external skills into `dest`. Shared by full install and
/// --skills-only and the curation callback.
///
/// The own skills are the ones of every agent that was installed; the external
/// ones (from their sources) belong to the coding agent.
fn install_skills(
    dest: &Path,
    manifest: &Manifest,
    source: &Path,
    installed: &[String],
) -> io::Result<()> {
    install_own_skills(dest, manifest, source, installed)?;
    if installed.iter().any(|id| id == agent::PI_AGENT) {
        ensure_node();
        install_external_skills();
    }
    Ok(())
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

/// Ensure D2 is available: the engine behind the diagrams skill.
///
/// The official release is a static binary, so there is nothing to install
/// besides the file itself.
fn ensure_d2() {
    if which("d2") {
        return;
    }
    let Some(arch) = d2_arch() else {
        err("arquitectura sin soporte para D2 (continuo).");
        return;
    };
    let url = format!(
        "https://github.com/terrastruct/d2/releases/download/v{D2_VERSION}/d2-v{D2_VERSION}-linux-{arch}.tar.gz"
    );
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
        log("D2 instalado en ~/.local/bin/d2");
    } else {
        err("no se pudo instalar D2 (continuo).");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Download the embedding model and its tokenizer, so the embedder can run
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

/// Download one model file and check its sha256.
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

/// The architecture name that D2 uses in its releases.
fn d2_arch() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some("amd64"),
        "aarch64" => Some("arm64"),
        _ => None,
    }
}

/// Mark a file as executable.
pub(crate) fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
}

/// Fetch a URL body as text (IPv4 forced).
fn curl_text(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-4", "-fsSL", url])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Ensure Node/npx is available (external skills install via `npx skills add`).
/// Installs the official Node tarball into ~/.local/node if missing, so harness
/// can install external skills standalone (without rig). Matches rig's layout.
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
    let tmp = std::env::temp_dir().join(format!("harness-node-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let tar = tmp.join("node.tar.xz");
    let url = format!("https://nodejs.org/dist/{ver}/node-{ver}-linux-{arch}.tar.xz");
    let node_dir = home.join(".local").join("node");
    if run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tar.to_str().unwrap_or(""), &url],
    ) {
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
    } else {
        err("no se pudo descargar Node.js (continuo sin externas)");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Resolve the latest Node version string (vX.Y.Z) from the dist index.
fn node_latest_version() -> Option<String> {
    let body = curl_text("https://nodejs.org/dist/index.json")?;
    let idx = body.find("\"version\"")?;
    let seg = &body[idx..];
    let q1 = seg.find('"')?;
    let after = &seg[q1 + 1..];
    let colon = after.find(':')?;
    let seg2 = &after[colon..];
    let a = seg2.find('"')? + 1;
    let b = seg2[a..].find('"')? + a;
    Some(seg2[a..b].to_string())
}

/// Update external skills to their latest version (`skills update`).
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

/// Uninstall every skill this installer manages from ~/.agents/skills.
/// Own skills: remove the dirs that match this repo's `skills/*` (cloned to
/// learn their names). External skills: `skills remove` by name. Non-fatal.
fn run_uninstall() -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("sin HOME"))?;
    let dest = agents_skills_dir(&home);

    // Own skills: discover names from a sparse clone, remove matching dirs.
    let tmp = std::env::temp_dir().join(format!("prim-skills-rm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    if sparse_clone(SKILLS_REPO, SKILLS_SUBPATH, &tmp) {
        if let Ok(entries) = std::fs::read_dir(tmp.join(SKILLS_SUBPATH)) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.path().is_dir() {
                    let target = dest.join(entry.file_name());
                    if target.exists() && std::fs::remove_dir_all(&target).is_ok() {
                        log(&format!(
                            "skill propia eliminada: {}",
                            entry.file_name().to_string_lossy()
                        ));
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    } else {
        err("no se pudo clonar prim-skills; se omite la limpieza de skills propias.");
    }

    // External skills: remove by name via the skills CLI.
    if has_npx() {
        for (_, skill) in EXTERNAL_SKILLS {
            log(&format!("Quitando skill externa {skill}..."));
            let _ = run_npx(&["-y", "skills", "remove", skill, "--yes"]);
        }
    } else {
        err("npx no disponible; no se pueden quitar las skills externas.");
    }

    ok("Skills desinstaladas de ~/.agents/skills.");
    Ok(())
}

/// ~/.agents/skills — the unified destination (a Pi scan root).
fn agents_skills_dir(home: &Path) -> PathBuf {
    home.join(".agents").join("skills")
}

/// Copy the agent's own skills (the common ones and the ones of its role) from
/// the cloned harness into the destination.
fn install_own_skills(
    dest: &Path,
    manifest: &Manifest,
    source: &Path,
    installed: &[String],
) -> io::Result<()> {
    let mut n = 0;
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
            let to = dest.join(name);
            let _ = std::fs::remove_dir_all(&to); // refresh, don't merge stale
            if copy_dir(&from, &to).is_ok() {
                n += 1;
            }
        }
    }
    log(&format!(
        "{n} skills propias instaladas en {}",
        dest.display()
    ));
    Ok(())
}

/// Install external skills from source with the `skills` CLI (updatable).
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

/// Run npx with ~/.local/node/bin prepended to PATH so both npx and the `node`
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

/// Sparse-clone only `subpath` of the monorepo into `tmp`. Avoids downloading
/// the whole repo to read one subdirectory. Returns true on success; on success
/// the subdir is at `tmp/<subpath>`.
fn sparse_clone(repo: &str, subpath: &str, tmp: &Path) -> bool {
    let tmp_s = match tmp.to_str() {
        Some(s) => s,
        None => return false,
    };
    run_ok(
        "git",
        &[
            "clone",
            "--depth",
            "1",
            "--filter=blob:none",
            "--sparse",
            repo,
            tmp_s,
        ],
    ) && run_ok_in(tmp, "git", &["sparse-checkout", "set", subpath])
}

/// Run a command with a given working directory.
fn run_ok_in(cwd: &Path, program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .current_dir(cwd)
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

/// Recursively copy a directory tree.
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
    use super::{
        asset_suffix, classify, classify_download, parse_agents, split_agents_arg, Download,
        Subcommand, ToolVerdict,
    };

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// --agents se separa del resto, en las dos formas, y el resto sigue
    /// intacto: el subcomando (update, uninstall, --skills-only) se conserva.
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
                vec!["--agents", "pi,zeroclaw"],
                vec![],
                Some("pi,zeroclaw"),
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

    /// La lista de agentes se parte por coma, sin espacios ni vacios.
    #[test]
    fn parse_agents_matrix() {
        let cases: Vec<(&str, Vec<&str>)> = vec![
            ("one", vec!["pi"]),
            ("two", vec!["pi", "zeroclaw"]),
            ("spaces", vec!["pi", "zeroclaw"]),
            ("empty", vec![]),
            ("trailing comma", vec!["pi"]),
        ];
        for (name, expected) in cases {
            let list = match name {
                "one" => "pi",
                "two" => "pi,zeroclaw",
                "spaces" => " pi , zeroclaw ",
                "empty" => "",
                _ => "pi,",
            };
            let got = parse_agents(list);
            let expected: Vec<String> = expected.iter().map(|x| x.to_string()).collect();
            assert_eq!(got, expected, "{name}");
        }
    }

    /// El subcomando se reconhece por su verbo: el modo memoria no cae en la
    /// instalacion por defecto.
    #[test]
    fn the_subcommand_is_classified() {
        let cases: Vec<(&str, Subcommand)> = vec![
            ("--memory-only", Subcommand::MemoryOnly),
            ("memory-only", Subcommand::MemoryOnly),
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

    /// El sufijo del asset tiene que ser el de la plataforma: el release no
    /// publica el otro.
    #[test]
    fn the_asset_suffix_matches_the_platform() {
        let got = asset_suffix();
        assert_eq!(
            got.is_some(),
            cfg!(any(target_arch = "x86_64", target_arch = "aarch64"))
        );
        if let Some(suffix) = got {
            assert!(suffix.ends_with("-linux"), "{suffix}");
        }
    }

    /// Un asset declarado y pedido que no se puede bajar o verificar es fatal:
    /// el release tiene que publicar el set completo para esta plataforma.
    ///
    /// La unica excepcion es la arquitectura sin soporte: la tool no existe
    /// para esa plataforma, no es un release incompleto.
    #[test]
    fn a_missing_or_unverified_asset_is_fatal() {
        // (download, el motivo que tiene que estar en el mensaje)
        let cases: Vec<(Download, &str)> = vec![
            (Download::ChecksumMissing, "el release no trae el checksum"),
            (Download::BinaryMissing, "el release no trae"),
            (Download::HashMismatch, "el sha256"),
            (
                Download::VerifyFailed("sha256sum fallo".to_string()),
                "no se pudo verificar",
            ),
        ];
        for (download, needle) in cases {
            let verdict = classify_download(&download, "visual", "visual-x86_64-linux");
            let ToolVerdict::Failed(message) = verdict else {
                panic!("{download:?} deberia fallar");
            };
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

    /// La arquitectura sin sufijo se tolera: la tool no existe para esa
    /// plataforma, no es un release incompleto.
    #[test]
    fn an_unsupported_platform_is_tolerated() {
        let verdict = classify_download(&Download::NoPlatformSuffix, "visual", "");
        assert_eq!(verdict, ToolVerdict::Unsupported);
    }

    /// Un asset verificado se instala: no es un fallo.
    #[test]
    fn a_verified_asset_is_installed() {
        let verdict = classify_download(&Download::Verified, "visual", "visual-x86_64-linux");
        assert_eq!(verdict, ToolVerdict::Installed);
    }
}

#[cfg(test)]
mod e2e {
    //! El camino real de la descarga: red y release.
    //!
    //! Necesitan HOME temporal (el instalador muta el host) y el release
    //! publicado. Se corren a mano (`cargo test -p harness-install -- --ignored`),
    //! no en CI: atar la suite al release la volveria fragil.

    use super::{install_tool, install_tools, Manifest};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// Un HOME temporal, limpio.
    fn temp_home(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("harness_e2e_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directorio");
        dir
    }

    /// La descarga: baja el asset, verifica el sha256 y deja el binario
    /// ejecutable en ~/.local/bin.
    ///
    /// Usa el asset del instalador, que es el que el release publica hoy.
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

    /// El reparto: el agente de codigo recibe el material visual y no el RAG
    /// (el RAG se consulta por el OAS, S33).
    ///
    /// Necesita que el release publique las tools: hoy todavia no las publica
    /// (se publican al mergear la rama). Si no estan, `install_tools` falla
    /// (el release incompleto es fatal) y la verificacion no aplica.
    #[test]
    #[ignore]
    fn el_agente_de_codigo_recibe_visual_y_no_el_rag() {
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
            !bin.join("docs").exists(),
            "docs no le toca al agente de codigo"
        );
        assert!(
            !bin.join("embed").exists(),
            "embed no le toca al agente de codigo"
        );
        let _ = std::fs::remove_dir_all(&home);
    }
}
