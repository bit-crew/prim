//! Agent runtime install + curation.
//!
//! Installs Pi, the Engram core (official release, checksum verified), the
//! Engram pin for Pi, the user systemd unit, the guard extension, and the repo
//! content: instructions, role contracts, theme and skills.
//!
//! Non-fatal throughout: it logs and continues so a partial install does not
//! abort. The only fatal case is a release tool that cannot be downloaded or
//! verified.

use crate::manifest::Manifest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The agent this installer curates today.
pub(crate) const PI_AGENT: &str = "pi";

/// The agents this installer can configure.
const SUPPORTED_AGENTS: &[&str] = &[PI_AGENT];

const BLUE: &str = "\x1b[1;34m";
const RESET: &str = "\x1b[0m";

fn note(msg: &str) {
    println!("{BLUE}[agent]{RESET} {msg}");
}

/// The monorepo, cloned (sparse) for the instructions / steering.
///
/// `PRIM_CONTENT_REPO` points it elsewhere (a local repo, a fork).
const CONTENT_REPO: &str = "https://github.com/bit-crew/prim.git";

/// El repositorio con las instrucciones fijas del agente.
///
/// Lo define la organizacion: `agent.steering` en su configuracion. Sin
/// steering, el de prim: el comportamiento de siempre.
///
/// `PRIM_CONTENT_REPO` manda sobre los dos: es el override de desarrollo.
fn content_repo() -> String {
    content_repo_con(
        std::env::var("PRIM_CONTENT_REPO")
            .ok()
            .filter(|r| !r.is_empty()),
        organizacion().agent.steering.clone(),
    )
}

/// El repositorio de donde se leen las instrucciones.
///
/// El override de desarrollo gana, despues el steering de la organizacion, y
/// si no el de prim: el comportamiento de siempre.
fn content_repo_con(override_repo: Option<String>, steering: String) -> String {
    override_repo
        .or_else(|| {
            let steering = steering.trim();
            (!steering.is_empty()).then(|| steering.to_string())
        })
        .unwrap_or_else(|| CONTENT_REPO.to_string())
}

/// La configuracion de la organizacion: el archivo que dice `PRIM_ORG_CONFIG`
/// o, si no, `~/.config/prim/org.json`.
///
/// Es el mismo archivo que lee el Core. El Core es quien lo valida; el
/// installer necesita dos cosas de el: el repositorio de steering y las
/// skills propias de la empresa.
///
/// Si el archivo no esta o no se puede leer, la organizacion no declara
/// nada: el installer sigue con el comportamiento de siempre.
pub(crate) fn organizacion() -> Organizacion {
    organizacion_de(ruta_de_la_organizacion().as_deref())
}

/// La organizacion, del archivo que se le pase.
///
/// Si el archivo no esta o no se puede leer, la organizacion no declara
/// nada: el installer sigue con el comportamiento de siempre.
fn organizacion_de(path: Option<&Path>) -> Organizacion {
    let Some(path) = path else {
        return Organizacion::default();
    };
    let Ok(texto) = std::fs::read_to_string(path) else {
        return Organizacion::default();
    };
    serde_json::from_str(&texto).unwrap_or_default()
}

/// Donde esta el archivo de la organizacion.
fn ruta_de_la_organizacion() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PRIM_ORG_CONFIG") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    let home = dirs::home_dir()?;
    Some(home.join(".config").join("prim").join("org.json"))
}

/// Lo que la organizacion le declara al installer.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Organizacion {
    /// Lo que el agente recibe de la organizacion.
    pub agent: Agente,
    /// Las skills propias de la empresa.
    pub skills: Skills,
}

/// Lo que la organizacion le da al agente.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Agente {
    /// El repositorio con las instrucciones fijas del agente.
    pub steering: String,
}

/// Las skills propias de la empresa.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Skills {
    /// De donde se leen: la carpeta con una carpeta por skill.
    pub dir: String,
    /// Los nombres de las skills de la empresa.
    pub names: Vec<String>,
}

/// The harness subpath inside the monorepo.
const CONTENT_SUBPATH: &str = "harness";
/// The role contracts, relative to the harness root.
/// The theme, relative to the harness root.
const THEME_SUBPATH: &str = "theme";

/// Installs the agent runtime: Pi and the memory.
///
/// The memory is the Engram core: its own binary from its official release,
/// verified against `checksums.txt` before it is extracted. The install leaves
/// the daemon alive and writes the guard that revives it if someone stops it.
pub fn install_runtime() {
    install_pi();

    let core = install_engram_core();
    install_engram_for_pi();

    let Some(home) = dirs::home_dir() else {
        note("sin HOME; se omiten el daemon y el guard de Engram.");
        return;
    };
    install_engram_service(&home, core.as_deref());
    install_engram_guard(&home);
}

/// The sha256 of the official Pi installer script.
///
/// Pinned: the script runs as the user, so the harness only executes the one
/// it reviewed. Pi publishes no checksum for it, so the pin lives here.
///
/// When Pi ships a new installer, the hash stops matching and the install
/// skips Pi with a note that says both hashes: reviewing the new script and
/// bumping this constant is a deliberate act, not a silent upgrade.
const PI_INSTALL_SHA256: &str = "002b54681059b7e0b0d6581d96bfe6502128ba84835d7fc3bfa2a8b63088a137";

/// Pi installs before Engram: the official installer drops `pi` into
/// ~/.local/bin.
///
/// The script is downloaded to a file and checked against the pin before it
/// runs: a script that does not match is not executed.
fn install_pi() {
    if which_path("pi").is_some() {
        return;
    }
    note("Instalando Pi (install.sh oficial)...");
    let Some(script) = curl_text("https://pi.dev/install.sh") else {
        note("no se pudo descargar install.sh de Pi (continuo)");
        return;
    };
    let Some(home) = dirs::home_dir() else {
        note("sin HOME; se omite la instalacion de Pi.");
        return;
    };
    let tmp = std::env::temp_dir().join(format!("harness-pi-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let path = tmp.join("install.sh");
    if std::fs::write(&path, script.as_bytes()).is_err() {
        note("no se pudo escribir install.sh de Pi (continuo)");
        let _ = std::fs::remove_dir_all(&tmp);
        return;
    }
    match crate::sha256_of(&path) {
        Ok(actual) if actual == PI_INSTALL_SHA256 => {}
        Ok(actual) => {
            note(&format!(
                "el install.sh de Pi no coincide con el pin ({actual} != {PI_INSTALL_SHA256}); no se ejecuta (continuo)."
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }
        Err(message) => {
            note(&format!(
                "no se pudo verificar el install.sh de Pi: {message} (continuo)"
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }
    }
    let status = Command::new("sh").arg(&path).status();
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = home;
    match status {
        Ok(status) if status.success() => note("Pi instalado."),
        _ => note("fallo instalacion de Pi (continuo)"),
    }
}

// --- memory -----------------------------------------------------------------

/// The Engram core version this installer installs.
///
/// Pinned: the daemon, the systemd unit and the extension have to talk to the
/// same version. To bump it: change the number, check the assets of the tag
/// against the releases API
/// (`https://api.github.com/repos/Gentleman-Programming/engram/releases/tags/v<version>`)
/// and update the asset name in `engram_asset_url`.
const ENGRAM_VERSION: &str = "3.7.2";

/// The base of the official Engram releases.
const ENGRAM_RELEASE_BASE: &str =
    "https://github.com/Gentleman-Programming/engram/releases/download";

/// The daemon port (the core default).
const ENGRAM_PORT: u16 = 7437;

/// The npm package that pins Engram into Pi (the setup fallback).
const ENGRAM_PI_PACKAGE: &str = "npm:gentle-engram@0.8.0";

/// The extension that keeps the daemon alive.
const ENGRAM_GUARD_EXTENSION: &str = r#"// installed by harness-install (memory-only mode)
// Keeps the Engram daemon alive: if nothing answers on 127.0.0.1:7437, it
// starts it again (systemd user unit, or the detached daemon).
// The hook never breaks the turn: every failure is swallowed.
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent"
import { spawn, spawnSync } from "node:child_process"
import net from "node:net"

const HOST = "127.0.0.1"
const PORT = 7437
const TIMEOUT_MS = 700

// Is something answering on the memory port?
function alive(): Promise<boolean> {
  return new Promise((resolve) => {
    let socket: net.Socket | undefined
    const finish = (up: boolean): void => {
      try { socket?.destroy() } catch {}
      resolve(up)
    }
    try {
      socket = net.createConnection({ host: HOST, port: PORT })
      socket.setTimeout(TIMEOUT_MS)
      socket.on("connect", () => finish(true))
      socket.on("timeout", () => finish(false))
      socket.on("error", () => finish(false))
    } catch {
      finish(false)
    }
  })
}

// Start the daemon: systemd user unit first, detached daemon as fallback.
function start(): void {
  try {
    const unit = spawnSync("systemctl", ["--user", "start", "engram.service"], { stdio: "ignore" })
    if (unit.status === 0) return
  } catch {}
  try {
    const child = spawn("engram", ["run", "-d"], { stdio: "ignore", detached: true })
    child.unref()
  } catch {}
}

async function ensure(): Promise<void> {
  try {
    if (await alive()) return
    start()
  } catch {}
}

export default function engramEnsure(pi: ExtensionAPI): void {
  pi.on("session_start", () => { void ensure() })
  pi.on("before_agent_start", () => { void ensure() })
}
"#;

/// Installs the Engram core if it is missing.
///
/// The binary comes from the OFFICIAL release, verified against `checksums.txt`
/// BEFORE it is extracted: a checksum that does not match, or that cannot be
/// verified, installs nothing. Only the `engram` binary is extracted.
fn install_engram_core() -> Option<PathBuf> {
    if let Some(path) = which_path("engram") {
        note(&format!("Engram ya esta instalado ({}).", path.display()));
        return Some(path);
    }
    let Some(arch) = engram_arch() else {
        note("arquitectura sin release de Engram (continuo).");
        return None;
    };
    let asset = engram_asset_name(ENGRAM_VERSION, arch);
    let url = engram_asset_url(ENGRAM_VERSION, arch);
    let Some(checksums) = curl_text(&engram_checksums_url(ENGRAM_VERSION)) else {
        note("no se pudieron descargar los checksums de Engram (no se instala).");
        return None;
    };
    let Some(expected) = expected_sha256(&checksums, &asset) else {
        note(&format!(
            "{asset} no esta en los checksums (no se instala)."
        ));
        return None;
    };

    let tmp = std::env::temp_dir().join(format!("harness-engram-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    if std::fs::create_dir_all(&tmp).is_err() {
        note("no se pudo crear el directorio temporal (no se instala).");
        return None;
    }
    let dest = match install_engram_binary(&tmp, &asset, &url, &expected) {
        Ok(dest) => dest,
        Err(message) => {
            note(&message);
            let _ = std::fs::remove_dir_all(&tmp);
            return None;
        }
    };
    let _ = std::fs::remove_dir_all(&tmp);
    note(&format!(
        "Engram {ENGRAM_VERSION} instalado en {}",
        dest.display()
    ));

    // The binary has to run: if it does not, it warns and goes on.
    if crate::run_ok("engram", &["--version"]) {
        note("Engram responde (--version).");
    } else {
        note("el binario de Engram no responde a --version (continuo).");
    }
    Some(dest)
}

/// Downloads, verifies and extracts the Engram binary.
///
/// Returns the installed path, or the message the user reads.
fn install_engram_binary(
    tmp: &Path,
    asset: &str,
    url: &str,
    expected: &str,
) -> Result<PathBuf, String> {
    let tarball = tmp.join(asset);
    if !crate::run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tarball.to_str().unwrap_or(""), url],
    ) {
        return Err("no se pudo descargar el release de Engram (continuo).".to_string());
    }
    match crate::sha256_of(&tarball) {
        Ok(actual) if actual == expected => {}
        Ok(_) => {
            return Err("el sha256 de Engram no coincide: no se instala (continuo).".to_string())
        }
        Err(message) => {
            return Err(format!(
                "no se pudo verificar el sha256 de Engram: {message} (continuo)."
            ))
        }
    }
    let Some(entry) = tar_binary_entry(&tarball, "engram") else {
        return Err("el tarball de Engram no trae el binario (no se instala).".to_string());
    };
    if !crate::run_ok(
        "tar",
        &[
            "-xzf",
            tarball.to_str().unwrap_or(""),
            "-C",
            tmp.to_str().unwrap_or(""),
            &entry,
        ],
    ) {
        return Err("no se pudo extraer el binario de Engram (continuo).".to_string());
    }
    let Some(home) = dirs::home_dir() else {
        return Err("sin HOME; no se instala el binario de Engram.".to_string());
    };
    let bin_dir = home.join(".local/bin");
    let _ = std::fs::create_dir_all(&bin_dir);
    let dest = bin_dir.join("engram");
    if std::fs::copy(tmp.join(&entry), &dest).is_err() {
        return Err("no se pudo instalar el binario de Engram (continuo).".to_string());
    }
    crate::set_executable(&dest);
    crate::receipt::record_file(&dest);
    Ok(dest)
}

/// The release asset name for an architecture.
fn engram_asset_name(version: &str, arch: &str) -> String {
    format!("engram_{version}_linux_{arch}.tar.gz")
}

/// The URL of the release asset.
fn engram_asset_url(version: &str, arch: &str) -> String {
    format!(
        "{ENGRAM_RELEASE_BASE}/v{version}/{}",
        engram_asset_name(version, arch)
    )
}

/// The URL of the checksums of the same release.
fn engram_checksums_url(version: &str) -> String {
    format!("{ENGRAM_RELEASE_BASE}/v{version}/checksums.txt")
}

/// The architecture of the release: `x86_64` -> `amd64`, `aarch64` -> `arm64`.
fn engram_arch() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some("amd64"),
        "aarch64" => Some("arm64"),
        _ => None,
    }
}

/// The sha256 that `checksums.txt` gives to an asset.
///
/// The helper is the one of the crate root: the sums files of every release
/// have the same shape.
fn expected_sha256(checksums: &str, asset: &str) -> Option<String> {
    crate::expected_sha256(checksums, asset)
}

/// The tarball entry that is the binary.
///
/// The release tarball has more files (scripts, docs): hence the listing and
/// the filter by name.
fn tar_binary_entry(tarball: &Path, name: &str) -> Option<String> {
    let output = Command::new("tar")
        .args(["-tzf", tarball.to_str()?])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    tar_entry_in_listing(&String::from_utf8_lossy(&output.stdout), name)
}

/// The listing entry that is the binary.
///
/// It accepts the bare name (`engram`) and the one with a folder
/// (`bin/engram`).
fn tar_entry_in_listing(listing: &str, name: &str) -> Option<String> {
    listing
        .lines()
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .find(|entry| *entry == name || entry.ends_with(&format!("/{name}")))
        .map(str::to_string)
}

/// Configures Pi to use the memory.
///
/// The official core command (`engram setup pi`) is the one that preserves an
/// npm entry with the same name in the Pi settings: the settings are never
/// edited by hand. If the command fails, the direct way is
/// `pi install npm:gentle-engram@<version>`.
///
/// Engram is not registered as an MCP: the official setup does not do it and
/// it is not needed.
fn install_engram_for_pi() {
    note("Configurando Engram para Pi (engram setup pi)...");
    if crate::run_ok("engram", &["setup", "pi"]) {
        note("Engram configurado para Pi.");
        return;
    }
    note("engram setup pi fallo; se intenta el camino directo (continuo).");
    if crate::run_ok("pi", &["install", ENGRAM_PI_PACKAGE]) {
        note("Integracion de Engram instalada en Pi.");
        return;
    }
    note("no se pudo configurar Engram en Pi (continuo).");
}

/// The user systemd unit that keeps the daemon alive.
fn render_engram_unit(bin: &Path) -> String {
    format!(
        "[Unit]\n\
         Description=Engram memory server (persistent)\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart={} serve {ENGRAM_PORT}\n\
         Restart=always\n\
         RestartSec=3\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        bin.display()
    )
}

/// Leaves the daemon alive: the user systemd unit, or the detached daemon.
///
/// `engram serve [port]` runs in the foreground: systemd supervises it.
/// Without a user systemd (no bus), the plan B is `engram run -d`.
fn install_engram_service(home: &Path, core: Option<&Path>) {
    let Some(bin) = core
        .map(Path::to_path_buf)
        .or_else(|| which_path("engram"))
        .or_else(|| {
            let path = home.join(".local/bin/engram");
            path.is_file().then_some(path)
        })
    else {
        note("no se encontro el binario de Engram: no hay daemon (continuo).");
        return;
    };
    let unit_dir = home.join(".config/systemd/user");
    if std::fs::create_dir_all(&unit_dir).is_err() {
        note("no se pudo crear ~/.config/systemd/user (continuo).");
        return;
    }
    let unit = unit_dir.join("engram.service");
    if std::fs::write(&unit, render_engram_unit(&bin)).is_err() {
        note("no se pudo escribir la unidad de Engram (continuo).");
        return;
    }
    crate::receipt::record_file(&unit);
    note(&format!("Unidad de Engram escrita en {}", unit.display()));

    if crate::run_ok("systemctl", &["--user", "daemon-reload"])
        && crate::run_ok(
            "systemctl",
            &["--user", "enable", "--now", "engram.service"],
        )
    {
        note("Engram systemd habilitado y corriendo.");
        return;
    }
    note("systemd de usuario no disponible: se usa el daemon detached (continuo).");
    if crate::run_ok("engram", &["run", "-d"]) {
        note("Engram corriendo como daemon detached.");
    } else {
        note("no se pudo arrancar el daemon de Engram (continuo).");
    }
}

/// Writes the extension that revives the daemon if someone stopped it.
///
/// Pi autodetects `~/.pi/agent/extensions/*.ts`.
fn install_engram_guard(home: &Path) {
    let dir = pi_agent_dir(home).join("extensions");
    if std::fs::create_dir_all(&dir).is_err() {
        note("no se pudo crear el directorio de extensions (continuo).");
        return;
    }
    let file = dir.join("engram-ensure.ts");
    if std::fs::write(&file, ENGRAM_GUARD_EXTENSION).is_err() {
        note("no se pudo escribir el guard de Engram (continuo).");
        return;
    }
    crate::receipt::record_file(&file);
    note(&format!("Guard de Engram instalado en {}", file.display()));
}

// --- curation ---------------------------------------------------------------

/// Pi's agent config dir, where AGENTS.md lives.
fn pi_agent_dir(home: &Path) -> PathBuf {
    home.join(".pi").join("agent")
}

/// Curates the agent after installing it: the instructions into AGENTS.md, the
/// tools, the skills, Engram local and the skill index.
///
/// `agents` says who to install. Empty means every agent the manifest
/// declares. `dest` is where the skills land.
///
/// The tools go before the skills: if a required tool cannot be downloaded or
/// verified, the install stops right there and the reason goes up.
pub fn curate(agents: &[String], dest: &Path) -> Result<(), String> {
    let Some(home) = dirs::home_dir() else {
        note("sin HOME; se omite la curaduria.");
        return Ok(());
    };
    let Some(content) = clone_content() else {
        note("no se pudo clonar prim para las instrucciones (continuo).");
        ensure_engram_local();
        refresh_index();
        return Ok(());
    };
    let manifest = match Manifest::load(&content.join("manifest.toml")) {
        Ok(manifest) => {
            if manifest.schema != "v2" {
                note(&format!(
                    "el manifest declara el formato {}; se espera v2 (continuo).",
                    manifest.schema
                ));
            }
            manifest
        }
        Err(message) => {
            note(&format!("{message} (continuo)"));
            ensure_engram_local();
            refresh_index();
            return Ok(());
        }
    };

    install_instructions(&manifest, &content, &pi_agent_dir(&home));
    install_theme(&content);

    // The classes are the routing: the parent picks one and delegate.sh
    // reads the model, the thinking level and the tools from it. A class
    // without them is a manifest that cannot delegate.
    for (class, missing) in manifest.incomplete_classes() {
        note(&format!(
            "la clase {} no declara {} (continuo).",
            class.id,
            missing.join(", ")
        ));
    }

    // Who gets installed: the asked ones, or the ones the manifest declares.
    let wanted = resolve_agents(&manifest, agents);
    let mut installed: Vec<String> = Vec::new();
    for id in &wanted {
        if !SUPPORTED_AGENTS.contains(&id.as_str()) {
            note(&format!("el adapter de {id} todavia no existe (continuo)."));
            continue;
        }
        install_runtime();
        installed.push(id.clone());
    }

    let tools = crate::install_tools(&manifest, &installed);
    if tools.is_ok() {
        let _ = crate::install_skills(dest, &manifest, &content, &installed);
    }
    let _ = std::fs::remove_dir_all(&content);
    ensure_engram_local();
    refresh_index();
    note("Curaduria del agente completa.");
    tools
}

/// The agents to install: the asked ones, or the ones the manifest declares.
///
/// Without a list it installs all of them: the manifest is the canonical
/// source.
fn resolve_agents(manifest: &Manifest, wanted: &[String]) -> Vec<String> {
    if wanted.is_empty() {
        manifest
            .agents
            .iter()
            .map(|agent| agent.id.clone())
            .collect()
    } else {
        wanted.to_vec()
    }
}

/// El body of the managed block: the agent instructions.
///
/// The instructions are resolved by scope: the `common` ones plus the ones of
/// the agent's role, in the order the manifest declares them. The runtime does
/// not repeat the list.
///
/// The Memory Protocol is not injected here anymore: it is canon of prim, a
/// skill of the Core (`memory`), and the Core serves it like the rest of the
/// canon.
fn instruction_body(manifest: &Manifest, content: &Path, manifiesto: &Path) -> String {
    let Some(mut agente) = manifest.agent(PI_AGENT).cloned() else {
        return String::new();
    };
    let scopes = scopes_de_instrucciones(manifiesto);
    agente.instructions = ids_por_scope(manifest, &scopes, &agente.role);
    let mut body = String::new();
    for (id, file) in manifest.instruction_files(&agente) {
        let path = content.join(&file);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            note(&format!("instruccion {id} no encontrada (continuo)"));
            continue;
        };
        let text = strip_frontmatter(&raw);
        body.push_str(&text);
        body.push_str("\n\n");
    }
    body
}

/// El scope de cada instruccion, tal como lo declara el manifiesto.
///
/// El `Manifest` no lleva el scope de cada instruccion (el lo usa para las
/// skills), asi que aca se lee el manifiesto otra vez, solo para esto.
fn scopes_de_instrucciones(manifiesto: &Path) -> BTreeMap<String, String> {
    let Ok(texto) = std::fs::read_to_string(manifiesto) else {
        return BTreeMap::new();
    };
    let Ok(valor) = toml::from_str::<ManifiestoDeScopes>(&texto) else {
        return BTreeMap::new();
    };
    valor
        .instructions
        .into_iter()
        .map(|instruccion| (instruccion.id, instruccion.scope))
        .collect()
}

/// El manifiesto, solo con lo que hace falta para resolver por scope.
#[derive(serde::Deserialize)]
struct ManifiestoDeScopes {
    /// Las instrucciones, con su scope.
    #[serde(default)]
    instructions: Vec<InstruccionConScope>,
}

/// Una instruccion, con su scope.
#[derive(serde::Deserialize)]
struct InstruccionConScope {
    /// El identificador.
    id: String,
    /// A quien aplica: `common`, `cag` u `oas`.
    #[serde(default = "comun")]
    scope: String,
}

/// El valor por defecto del scope.
fn comun() -> String {
    "common".to_string()
}

/// Las instrucciones de un agente: las comunes y las de su rol, en el orden
/// en que estan declaradas.
fn ids_por_scope(manifest: &Manifest, scopes: &BTreeMap<String, String>, rol: &str) -> Vec<String> {
    manifest
        .instructions
        .iter()
        .filter(|instruccion| {
            let scope = scopes
                .get(&instruccion.id)
                .map(String::as_str)
                .unwrap_or("common");
            scope == "common" || scope == rol
        })
        .map(|instruccion| instruccion.id.clone())
        .collect()
}

/// Writes the agent instructions into its AGENTS.md.
///
/// The managed content lives in a marked region that is replaced on every
/// install, so the file does not grow. Content outside the region is never
/// touched.
fn install_instructions(manifest: &Manifest, content: &Path, agent_dir: &Path) {
    if manifest.agent(PI_AGENT).is_none() {
        note("el manifest no declara el agente pi (continuo).");
        return;
    }
    let body = instruction_body(manifest, content, &content.join("manifest.toml"));
    let path = agent_dir.join("AGENTS.md");
    let _ = std::fs::create_dir_all(agent_dir);
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let updated = upsert_region(&existing, &body);
    if updated == existing {
        note("AGENTS.md: el bloque administrado ya esta al dia.");
        return;
    }
    if std::fs::write(&path, &updated).is_ok() {
        // Only the managed region is the harness': the file belongs to the
        // user, so the uninstall takes the region out instead of the file.
        crate::receipt::record_region(&path);
        note(&format!(
            "instrucciones propias actualizadas en {}",
            path.display()
        ));
    } else {
        note("fallo escribiendo AGENTS.md (continuo)");
    }
}

/// The start marker of the managed block.
const REGION_BEGIN: &str = "<!-- prim:harness:begin -->";

/// The end marker of the managed block.
const REGION_END: &str = "<!-- prim:harness:end -->";

/// The markers of the previous installer versions.
const LEGACY_MARKERS: &[&str] = &[
    "<!-- Managed by devlab-install. Source: prim-skills -->",
    "<!-- Managed by harness-install. Source: prim/harness -->",
];

/// Puts the managed block in the text.
///
/// If the file only has old blocks, they are replaced entirely (those are the
/// copies the previous version left). If it has content of its own, the old
/// blocks are left and the new one is appended.
fn upsert_region(existing: &str, body: &str) -> String {
    let region = format!("{REGION_BEGIN}\n{body}\n{REGION_END}\n");
    if let Some((begin, end)) = region_span(existing) {
        return format!("{}{region}{}", &existing[..begin], &existing[end..]);
    }
    if existing.trim().is_empty() || is_only_legacy(existing) {
        return region;
    }
    format!("{}\n\n{region}", existing.trim_end())
}

/// The limits of the managed block, if it is there.
fn region_span(text: &str) -> Option<(usize, usize)> {
    let begin = text.find(REGION_BEGIN)?;
    let mut end = text[begin..].find(REGION_END)? + begin + REGION_END.len();
    if text[end..].starts_with('\n') {
        end += 1;
    }
    Some((begin, end))
}

/// If the file only has blocks from the old installer.
///
/// The old blocks own everything from their marker on, so the file is replaced
/// entirely: that is what the previous version did.
fn is_only_legacy(text: &str) -> bool {
    LEGACY_MARKERS.iter().any(|marker| text.contains(marker))
}

/// Takes the managed block out of a file, leaving the rest.
///
/// The file belongs to the user: the uninstall removes the block the harness
/// put in it, not the file. A file that only had the block is removed.
///
/// It is the symmetric operation of `upsert_region`.
pub(crate) fn remove_region(path: &Path) {
    let Ok(existing) = std::fs::read_to_string(path) else {
        return;
    };
    let without = match region_span(&existing) {
        Some((begin, end)) => format!("{}{}", &existing[..begin], &existing[end..]),
        None => existing.clone(),
    };
    let cleaned = without.trim();
    if cleaned.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    if cleaned != without.trim_end() {
        // Only whitespace is left: the file was the harness block.
        let _ = std::fs::remove_file(path);
        return;
    }
    let _ = std::fs::write(path, without);
}

/// Leaves the fonts where the tools look for them.
///
/// The theme itself is canon: it lives in the Core (`core/content/theme.yaml`)
/// and the `visual` tool carries it embedded. What the harness leaves here
/// are the font files. A project overrides it with its own
/// `.harness/theme.yaml`.
fn install_theme(content: &Path) {
    let source = content.join(THEME_SUBPATH);
    let Ok(entries) = std::fs::read_dir(&source) else {
        note("no se encontro el theme del harness (continuo).");
        return;
    };
    let Some(home) = dirs::home_dir() else {
        return;
    };
    let target = home.join(".local/share/prim/harness");
    let _ = std::fs::create_dir_all(&target);
    for entry in entries.filter_map(|e| e.ok()) {
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            let _ = crate::copy_dir(&from, &to);
        } else {
            let _ = std::fs::copy(&from, &to);
        }
    }
    crate::receipt::record_tree(&target);
    note("theme del harness en ~/.local/share/prim/harness");
}

/// Sparse-clones the harness (manifest, instructions, skills, theme) into a
/// temp dir.
pub(crate) fn clone_content() -> Option<PathBuf> {
    let base = std::env::temp_dir().join(format!("prim-content-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    note("Clonando prim (instrucciones, sparse)...");
    let cloned = Command::new("git")
        .args([
            "clone",
            "--depth",
            "1",
            "--filter=blob:none",
            "--sparse",
            &content_repo(),
        ])
        .arg(&base)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !cloned {
        return None;
    }
    let sparse = Command::new("git")
        .args(["sparse-checkout", "set", CONTENT_SUBPATH])
        .current_dir(&base)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if sparse {
        Some(base.join(CONTENT_SUBPATH))
    } else {
        None
    }
}

/// Keeps Engram LOCAL only (intent assertion; local is the default).
fn ensure_engram_local() {
    note("Engram en modo local (sin Engram Cloud).");
}

/// Regenerates the skill index so it reflects the curated set.
fn refresh_index() {
    if Command::new("gentle-ai")
        .args(["--version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        note("Regenerando indice de skills (gentle-ai skill-registry refresh)...");
        let _ = Command::new("gentle-ai")
            .args(["skill-registry", "refresh", "--force"])
            .status();
    }
}

// --- helpers ----------------------------------------------------------------

fn strip_frontmatter(s: &str) -> String {
    let t = s.trim_start();
    if let Some(rest) = t.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            return rest[end + 4..].trim_start().to_string();
        }
    }
    s.to_string()
}

/// The path of the binary, if it is on the PATH.
fn which_path(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    std::env::split_paths(&path).find_map(|dir| {
        exts.iter().find_map(|ext| {
            let mut p = dir.join(bin);
            if !ext.is_empty() {
                p.set_extension(&ext[1..]);
            }
            p.is_file().then_some(p)
        })
    })
}

/// Fetches a URL's body as text. IPv4 forced to avoid hanging on broken IPv6.
fn curl_text(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-4", "-fsSL", url])
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use std::path::Path;

    /// A manifest with two agents, to test the split.
    const SAMPLE: &str = r#"
schema = "v2"

[[agents]]
id = "pi"
role = "cag"

[[agents]]
id = "zeroclaw"
role = "oas"
"#;

    #[test]
    fn sin_lista_se_instalan_los_agentes_del_manifest() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let got = resolve_agents(&manifest, &[]);
        assert_eq!(got, vec!["pi".to_string(), "zeroclaw".to_string()]);
    }

    #[test]
    fn con_lista_se_instala_solo_lo_pedido() {
        let manifest = Manifest::parse(SAMPLE).expect("manifest");
        let got = resolve_agents(&manifest, &["pi".to_string()]);
        assert_eq!(got, vec!["pi".to_string()]);
    }

    #[test]
    fn strips_leading_frontmatter() {
        let input = "---\nname: tech\ninclusion: always\n---\n\n# Technology Stack\n\nPolars.";
        let got = strip_frontmatter(input);
        assert!(got.starts_with("# Technology Stack"));
        assert!(!got.contains("inclusion"));
    }

    #[test]
    fn an_empty_file_gets_only_the_region() {
        let got = upsert_region("", "cuerpo");
        assert!(got.starts_with(REGION_BEGIN));
        assert!(got.contains("cuerpo"));
        assert!(got.ends_with(&format!("{REGION_END}\n")));
    }

    #[test]
    fn the_region_is_replaced_and_not_duplicated() {
        let once = upsert_region("", "cuerpo");
        let twice = upsert_region(&once, "cuerpo");
        assert_eq!(once, twice);
        assert_eq!(twice.matches(REGION_BEGIN).count(), 1);
    }

    #[test]
    fn a_stale_region_is_replaced() {
        let old = format!("{REGION_BEGIN}\nviejo\n{REGION_END}\n");
        let got = upsert_region(&old, "nuevo");
        assert!(got.contains("nuevo"));
        assert!(!got.contains("viejo"));
        assert_eq!(got.matches(REGION_BEGIN).count(), 1);
    }

    /// The uninstall takes the managed block out of the file and leaves the
    /// rest: the file belongs to the user.
    #[test]
    fn the_uninstall_takes_the_region_out_and_keeps_the_rest() {
        let base = scratch("region");
        let file = base.join("AGENTS.md");
        std::fs::write(&file, "lo del usuario\n").expect("write");
        let with_region = upsert_region(
            &std::fs::read_to_string(&file).expect("read"),
            "cuerpo del harness",
        );
        std::fs::write(&file, &with_region).expect("write");

        remove_region(&file);

        let left = std::fs::read_to_string(&file).expect("read");
        assert!(left.contains("lo del usuario"), "{left}");
        assert!(!left.contains("cuerpo del harness"), "{left}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A file that only had the managed block is removed: it was the
    /// harness' file.
    #[test]
    fn a_file_with_only_the_region_is_removed() {
        let base = scratch("region-only");
        let file = base.join("AGENTS.md");
        let with_region = upsert_region("", "cuerpo del harness");
        std::fs::write(&file, &with_region).expect("write");

        remove_region(&file);

        assert!(!file.exists(), "the file is gone");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_legacy_copies_are_replaced_entirely() {
        let legacy = "<!-- Managed by devlab-install. Source: prim-skills -->\n\nviejo\n";
        let file = format!("{legacy}{legacy}");
        let got = upsert_region(&file, "nuevo");
        assert!(!got.contains("viejo"));
        assert!(got.contains("nuevo"));
    }

    #[test]
    fn the_content_of_the_user_is_kept() {
        let file = "# Notas mias\n\nque no se tocan\n";
        let got = upsert_region(file, "cuerpo");
        assert!(got.contains("que no se tocan"));
        assert!(got.contains("cuerpo"));
    }

    #[test]
    fn leaves_body_without_frontmatter_untouched() {
        let input = "# Just a heading\n\nno frontmatter here";
        assert_eq!(strip_frontmatter(input), input);
    }

    /// The asset URL has the exact name the release publishes, for every
    /// supported architecture.
    #[test]
    fn the_release_url_is_built_for_every_arch() {
        for (arch, suffix) in [("amd64", "linux_amd64"), ("arm64", "linux_arm64")] {
            let url = engram_asset_url(ENGRAM_VERSION, arch);
            assert_eq!(
                url,
                format!(
                    "https://github.com/Gentleman-Programming/engram/releases/download/v{ENGRAM_VERSION}/engram_{ENGRAM_VERSION}_{suffix}.tar.gz"
                ),
                "{arch}"
            );
            assert!(
                url.ends_with(&engram_asset_name(ENGRAM_VERSION, arch)),
                "{arch}"
            );
        }
    }

    /// The checksums come from the same tag as the asset.
    #[test]
    fn the_checksums_url_is_the_same_tag() {
        assert_eq!(
            engram_checksums_url(ENGRAM_VERSION),
            format!(
                "https://github.com/Gentleman-Programming/engram/releases/download/v{ENGRAM_VERSION}/checksums.txt"
            )
        );
    }

    /// The sha256 is looked up by asset name, not by position.
    #[test]
    fn the_expected_sha256_is_found_by_name() {
        let checksums =
            "aaa  engram_3.7.2_darwin_amd64.tar.gz\nbbb  engram_3.7.2_linux_amd64.tar.gz\n";
        assert_eq!(
            expected_sha256(checksums, "engram_3.7.2_linux_amd64.tar.gz"),
            Some("bbb".to_string())
        );
        assert_eq!(
            expected_sha256(checksums, "engram_3.7.2_linux_arm64.tar.gz"),
            None
        );
    }

    /// The systemd unit points to the absolute binary and always restarts.
    #[test]
    fn the_systemd_unit_is_complete() {
        let unit = render_engram_unit(Path::new("/home/user/.local/bin/engram"));
        assert!(unit.contains("ExecStart=/home/user/.local/bin/engram serve 7437"));
        assert!(unit.contains("Restart=always"));
        assert!(unit.contains("WantedBy=default.target"));
        assert!(unit.contains("Type=simple"));
    }

    /// The guard extension knows the memory endpoint and the service.
    #[test]
    fn the_guard_extension_knows_the_endpoint_and_the_service() {
        assert!(ENGRAM_GUARD_EXTENSION.contains("127.0.0.1"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("7437"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("systemctl"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("--user"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("start"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("engram.service"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("session_start"));
        assert!(ENGRAM_GUARD_EXTENSION.contains("before_agent_start"));
    }

    /// The installer does not touch the builtin codemode of Pi: without
    /// gentle-pi there is no collision, so the builtin has to stay active.
    #[test]
    fn the_installer_leaves_the_builtin_codemode_alone() {
        let source = include_str!("agent.rs");
        let needle = format!("disable_builtin_{}", "codemode");
        assert!(!source.contains(&needle), "el instalador no lo desactiva");
        let marker = format!("-builtin:{}", "codemode");
        assert!(!source.contains(&marker), "el builtin queda activo");
    }

    /// The instruction body does not inject the Memory Protocol anymore: the
    /// protocol is canon of prim, a skill of the Core, and not a text that
    /// the installer writes into the instructions.
    #[test]
    fn the_instruction_body_does_not_inject_the_memory_protocol() {
        let base = scratch("instruction-body");
        std::fs::create_dir_all(base.join("common/instructions")).expect("dir");
        std::fs::write(
            base.join("common/instructions/router.md"),
            "---\nname: router\n---\n\nSteps.\nMore.\n",
        )
        .expect("router.md");
        std::fs::write(
            base.join("manifest.toml"),
            "schema = \"v2\"\n\n[[agents]]\nid = \"pi\"\nrole = \"cag\"\ninstructions = [\"router\"]\n\n[[instructions]]\nid = \"router\"\nfile = \"common/instructions/router.md\"\nscope = \"common\"\nalways = true\n",
        )
        .expect("manifest");

        let manifest = Manifest::load(&base.join("manifest.toml")).expect("manifest");
        let body = instruction_body(&manifest, &base, &base.join("manifest.toml"));

        assert!(
            body.contains("Steps."),
            "el texto de la instruccion va: {body}"
        );
        assert!(
            !body.contains("Before exploring"),
            "el instalador ya no inyecta el Memory Protocol: {body}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The binary of the tarball is looked up by name, among the other files.
    #[test]
    fn the_binary_entry_is_found_by_name() {
        let listing = "tools/cloud-sync-projects.sh\nengram\n";
        assert_eq!(
            tar_entry_in_listing(listing, "engram"),
            Some("engram".to_string())
        );
        assert_eq!(
            tar_entry_in_listing("bin/engram\nLICENSE\n", "engram"),
            Some("bin/engram".to_string())
        );
        assert_eq!(tar_entry_in_listing("tools/other.sh\n", "engram"), None);
    }

    /// The instructions of an agent are resolved by scope: the `common` ones
    /// plus the ones of its role, in the order the manifest declares them.
    ///
    /// The agent does not repeat the list: the manifest declares the scope and
    /// the installer resolves it.
    #[test]
    fn las_instrucciones_se_resuelven_por_scope() {
        let base = scratch("scope");
        std::fs::create_dir_all(base.join("common/instructions")).expect("dir");
        std::fs::create_dir_all(base.join("agents/cag/instructions")).expect("dir");
        std::fs::create_dir_all(base.join("agents/oas/instructions")).expect("dir");
        std::fs::write(
            base.join("common/instructions/principles.md"),
            "---\nname: principles\n---\n\nPrincipios.\n",
        )
        .expect("principles");
        std::fs::write(
            base.join("common/instructions/commits.md"),
            "---\nname: commits\n---\n\nCommits.\n",
        )
        .expect("commits");
        std::fs::write(
            base.join("agents/cag/instructions/entry.md"),
            "---\nname: entry\n---\n\nEntry.\n",
        )
        .expect("entry");
        std::fs::write(
            base.join("agents/oas/instructions/oas.md"),
            "---\nname: oas\n---\n\nOAS.\n",
        )
        .expect("oas");
        std::fs::write(
            base.join("manifest.toml"),
            "schema = \"v2\"\n\
            \n[[instructions]]\n\
            id = \"principles\"\nfile = \"common/instructions/principles.md\"\nscope = \"common\"\nalways = true\n\
            \n[[instructions]]\n\
            id = \"commits\"\nfile = \"common/instructions/commits.md\"\nscope = \"common\"\nalways = true\n\
            \n[[instructions]]\n\
            id = \"entry\"\nfile = \"agents/cag/instructions/entry.md\"\nscope = \"cag\"\nalways = true\n\
            \n[[instructions]]\n\
            id = \"oas\"\nfile = \"agents/oas/instructions/oas.md\"\nscope = \"oas\"\nalways = true\n\
            \n[[agents]]\nid = \"pi\"\nrole = \"cag\"\n",
        )
        .expect("manifest");

        let manifest = Manifest::load(&base.join("manifest.toml")).expect("manifest");
        let body = instruction_body(&manifest, &base, &base.join("manifest.toml"));

        assert!(body.contains("Principios."), "las comunes van: {body}");
        assert!(body.contains("Commits."), "las comunes van: {body}");
        assert!(body.contains("Entry."), "la del rol va: {body}");
        assert!(
            !body.contains("OAS."),
            "la instruccion del otro rol no va: {body}"
        );
        // el orden es el declarado: las comunes y despues la del rol
        let principios = body.find("Principios.").expect("principios");
        let commits = body.find("Commits.").expect("commits");
        let entry = body.find("Entry.").expect("entry");
        assert!(principios < commits && commits < entry, "el orden: {body}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The organization declares the repository of the agent's fixed
    /// instructions (`agent.steering`): the installer takes it from there.
    #[test]
    fn el_steering_lo_declara_la_organizacion() {
        let base = scratch("steering");
        let archivo = base.join("org.json");
        std::fs::write(
            &archivo,
            r##"{
  "org": "acme",
  "agent": { "steering": "acme/agent.git" },
  "skills": { "dir": "/opt/acme/skills", "names": ["acme-estilo"] }
}"##,
        )
        .expect("archivo");

        let organizacion = organizacion_de(Some(&archivo));
        assert_eq!(organizacion.agent.steering, "acme/agent.git");
        assert_eq!(organizacion.skills.names, vec!["acme-estilo".to_string()]);

        assert_eq!(
            content_repo_con(None, organizacion.agent.steering.clone()),
            "acme/agent.git",
            "el steering manda sobre el default"
        );
        assert_eq!(
            content_repo_con(Some("otro-repo".to_string()), organizacion.agent.steering),
            "otro-repo",
            "el override de desarrollo manda sobre todo"
        );
        assert_eq!(
            content_repo_con(None, String::new()),
            CONTENT_REPO,
            "sin steering, el de prim: el comportamiento de siempre"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Sin archivo de organizacion, la organizacion no declara nada.
    #[test]
    fn sin_archivo_no_hay_organizacion() {
        let organizacion = organizacion_de(None);
        assert!(organizacion.agent.steering.is_empty());
        assert!(organizacion.skills.names.is_empty());
    }

    /// El manifiesto real: cada agente recibe las comunes y las de su rol, y
    /// nada mas.
    #[test]
    fn el_manifiesto_resuelve_por_rol() {
        let manifiesto = Path::new("../manifest.toml");
        let manifest = Manifest::load(manifiesto).expect("manifest");
        let scopes = scopes_de_instrucciones(manifiesto);

        let ids = ids_por_scope(&manifest, &scopes, "cag");
        assert_eq!(
            ids,
            vec![
                "principles".to_string(),
                "router".to_string(),
                "style".to_string(),
                "communication".to_string(),
                "commits".to_string(),
                "entry".to_string(),
            ],
            "el agente de codigo recibe las comunes y la del rol"
        );

        let ids = ids_por_scope(&manifest, &scopes, "oas");
        assert_eq!(
            ids,
            vec![
                "principles".to_string(),
                "router".to_string(),
                "style".to_string(),
                "communication".to_string(),
                "commits".to_string(),
            ],
            "el asistente no tiene bloque permanente: su estandar operativo es canon del Core"
        );
    }

    /// A temp directory of its own for the test.
    fn scratch(name: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!("prim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("scratch dir");
        base
    }

    /// The classes replace the role contracts: the manifest declares the
    /// model, the thinking level and the tools of each one.
    #[test]
    fn the_manifest_declares_the_classes_with_their_tools() {
        let text = "schema = \"v2\"\n\
            [[classes]]\n\
            id = \"code\"\n\
            model = \"some/model\"\n\
            thinking_level = \"medium\"\n\
            tools = \"read,glob,grep\"\n";
        let manifest = Manifest::parse(text).expect("manifest");

        let class = manifest.classes.first().expect("the class");
        assert_eq!(class.id, "code");
        assert_eq!(class.model, "some/model");
        assert_eq!(class.thinking_level, "medium");
        assert_eq!(class.tools, "read,glob,grep");
        assert!(manifest.incomplete_classes().is_empty());
    }

    /// A class without a model, without a thinking level or without tools
    /// cannot run: the manifest is incomplete and the parent has to know
    /// before it delegates.
    #[test]
    fn a_class_without_the_three_values_is_incomplete() {
        let text = "schema = \"v2\"\n\
            [[classes]]\n\
            id = \"code\"\n\
            model = \"some/model\"\n\
            thinking_level = \"medium\"\n\
            [[classes]]\n\
            id = \"high\"\n\
            model = \"other/model\"\n\
            tools = \"read\"\n";
        let manifest = Manifest::parse(text).expect("manifest");

        let incomplete = manifest.incomplete_classes();
        // `code` has no tools and `high` has no thinking level.
        let code = incomplete
            .iter()
            .find(|(class, _)| class.id == "code")
            .expect("code is incomplete");
        assert_eq!(code.1, vec!["tools"]);
        let high = incomplete
            .iter()
            .find(|(class, _)| class.id == "high")
            .expect("high is incomplete");
        assert_eq!(high.1, vec!["thinking_level"]);
    }
}
