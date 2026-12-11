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

fn content_repo() -> String {
    std::env::var("PRIM_CONTENT_REPO").unwrap_or_else(|_| CONTENT_REPO.to_string())
}

/// The harness subpath inside the monorepo.
const CONTENT_SUBPATH: &str = "harness";
/// The role contracts, relative to the harness root.
const ROLES_SUBDIR: &str = "roles";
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

/// Pi installs before Engram: the official installer drops `pi` into
/// ~/.local/bin.
fn install_pi() {
    if which_path("pi").is_some() {
        return;
    }
    note("Instalando Pi (install.sh oficial)...");
    let Some(script) = curl_text("https://pi.dev/install.sh") else {
        note("no se pudo descargar install.sh de Pi (continuo)");
        return;
    };
    if pipe_to("sh", &script) {
        note("Pi instalado.");
    } else {
        note("fallo instalacion de Pi (continuo)");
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
fn expected_sha256(checksums: &str, asset: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let sum = parts.next()?;
        let name = parts.next()?;
        (name.trim_start_matches('*') == asset).then(|| sum.to_string())
    })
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
    install_role_contracts(&content, &pi_agent_dir(&home));
    install_theme(&content);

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

/// The body of the managed block: the agent instructions, with the Memory
/// Protocol placeholder already replaced by its text.
///
/// The Memory Protocol travels with the instructions on purpose: it is the
/// fallback for the subagents, which the gentle-engram README says do not get
/// the protocol injected in the prompt.
fn instruction_body(manifest: &Manifest, content: &Path) -> String {
    let Some(agent) = manifest.agent(PI_AGENT) else {
        return String::new();
    };
    let mut body = String::new();
    for (id, file) in manifest.instruction_files(agent) {
        let path = content.join(&file);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            note(&format!("instruccion {id} no encontrada (continuo)"));
            continue;
        };
        let text = strip_frontmatter(&raw);
        body.push_str(&text.replace("<!-- ODD_MEMORY -->\n", ODD_MEMORY_STEPS));
        body.push_str("\n\n");
    }
    body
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
    let body = instruction_body(manifest, content);
    let path = agent_dir.join("AGENTS.md");
    let _ = std::fs::create_dir_all(agent_dir);
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let updated = upsert_region(&existing, &body);
    if updated == existing {
        note("AGENTS.md: el bloque administrado ya esta al dia.");
        return;
    }
    if std::fs::write(&path, &updated).is_ok() {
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

/// Leaves the theme and the fonts where the tools look for them.
///
/// The theme is the default of the harness; a project overrides it with its own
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
    note("theme del harness en ~/.local/share/prim/harness");
}

/// Copies the role contracts to the Pi agents directory.
///
/// Pi autodetects `~/.pi/agent/agents/*.md`: there every role is an agent.
/// The content comes from the cloned repo (`harness/roles/*.md`), like the
/// instructions.
fn install_role_contracts(content: &Path, agent_dir: &Path) {
    let target = agent_dir.join("agents");
    let copied = copy_role_contracts(&content.join(ROLES_SUBDIR), &target);
    note(&format!(
        "{copied} contratos de rol copiados a {}",
        target.display()
    ));
}

/// Copies the role contracts to the destination.
///
/// The `.md` files of the roles folder are contracts; the README is not and is
/// skipped. Returns how many were copied. A missing or unreadable contract
/// does not stop the install: it warns and goes on.
fn copy_role_contracts(roles_dir: &Path, target: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(roles_dir) else {
        note("no se encontraron contratos de rol (continuo).");
        return 0;
    };
    if std::fs::create_dir_all(target).is_err() {
        note("no se pudo crear el directorio de agentes (continuo).");
        return 0;
    };
    let mut copied = 0;
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("md") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("README.md") {
            continue;
        }
        match std::fs::copy(&path, target.join(name)) {
            Ok(_) => copied += 1,
            Err(_) => note(&format!("no se pudo copiar el contrato {name} (continuo).")),
        }
    }
    copied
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

/// The Memory Protocol steps that replace the placeholder in the ODD.
const ODD_MEMORY_STEPS: &str = "\
   Before exploring, query your persistent memory (Engram) for relevant prior\n\
   decisions, conventions and bugs, so context accumulates across sessions\n\
   instead of resetting. After significant work, save the decision or learning.\n\n";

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

/// Runs a program with the script on its stdin.
fn pipe_to(program: &str, script: &str) -> bool {
    use std::io::Write as _;
    use std::process::Stdio;
    match Command::new(program).stdin(Stdio::piped()).spawn() {
        Ok(mut c) => {
            if let Some(mut stdin) = c.stdin.take() {
                let _ = stdin.write_all(script.as_bytes());
            }
            c.wait().map(|s| s.success()).unwrap_or(false)
        }
        Err(_) => false,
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

    /// The instruction body carries the Memory Protocol: the placeholder of
    /// the document is replaced when writing, so the own ODD travels with its
    /// memory policy.
    #[test]
    fn the_instruction_body_carries_the_memory_protocol() {
        let base = scratch("instruction-body");
        std::fs::create_dir_all(base.join("common/instructions")).expect("dir");
        std::fs::write(
            base.join("common/instructions/odd.md"),
            "---\nname: odd\n---\n\nSteps.\n<!-- ODD_MEMORY -->\nMore.\n",
        )
        .expect("odd.md");
        std::fs::write(
            base.join("manifest.toml"),
            "schema = \"v2\"\n\n[[agents]]\nid = \"pi\"\nrole = \"cag\"\ninstructions = [\"odd\"]\n\n[[instructions]]\nid = \"odd\"\nfile = \"common/instructions/odd.md\"\nscope = \"common\"\nalways = true\n",
        )
        .expect("manifest");

        let manifest = Manifest::load(&base.join("manifest.toml")).expect("manifest");
        let body = instruction_body(&manifest, &base);

        assert!(
            !body.contains("<!-- ODD_MEMORY -->"),
            "el placeholder se reemplaza: {body}"
        );
        assert!(
            body.contains(ODD_MEMORY_STEPS),
            "el Memory Protocol va adentro del ODD"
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

    /// A temp directory of its own for the test.
    fn scratch(name: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!("prim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    /// The role contracts are copied to the Pi agents directory, with the file
    /// name. The README is not a contract: it is not copied.
    #[test]
    fn the_role_contracts_are_copied_to_the_agents_dir() {
        let base = scratch("roles");
        let roles = base.join("roles");
        let agents = base.join("agents");
        std::fs::create_dir_all(&roles).expect("roles dir");
        std::fs::write(
            roles.join("architect.md"),
            "---\nname: architect\n---\nbody\n",
        )
        .expect("write architect");
        std::fs::write(
            roles.join("developer.md"),
            "---\nname: developer\n---\nbody\n",
        )
        .expect("write developer");
        std::fs::write(roles.join("README.md"), "not a contract\n").expect("write readme");

        let copied = copy_role_contracts(&roles, &agents);

        assert_eq!(copied, 2);
        let architect = agents.join("architect.md");
        assert!(architect.is_file());
        assert!(std::fs::read_to_string(&architect)
            .expect("read architect")
            .contains("name: architect"));
        assert!(agents.join("developer.md").is_file());
        assert!(!agents.join("README.md").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A contract that does not exist does not break the install: it goes on.
    #[test]
    fn a_missing_role_contract_does_not_break_the_install() {
        let base = scratch("roles-missing");
        let roles = base.join("roles");
        let agents = base.join("agents");
        std::fs::create_dir_all(&roles).expect("roles dir");

        let copied = copy_role_contracts(&roles, &agents);

        assert_eq!(copied, 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The tools of the frontmatter of a contract: the YAML list under
    /// `tools:`.
    fn contract_tools(text: &str) -> Vec<String> {
        let mut tools = Vec::new();
        let mut in_tools = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("---") {
                if in_tools {
                    break;
                }
                continue;
            }
            if trimmed == "tools:" {
                in_tools = true;
                continue;
            }
            if in_tools {
                if let Some(item) = trimmed.strip_prefix("- ") {
                    tools.push(item.trim().trim_matches('"').to_string());
                    continue;
                }
                break;
            }
        }
        tools
    }

    /// Every role of the manifest has a contract, and the tools of the
    /// contract are the canonical verbs mapped to Pi tools. A contract cannot
    /// ask for a tool Pi does not have (the `glob` verb does not exist in Pi).
    #[test]
    fn every_manifest_role_has_a_contract_with_mapped_tools() {
        let harness = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("el directorio del componente harness");
        let manifest: toml::Value = toml::from_str(
            &std::fs::read_to_string(harness.join("manifest.toml")).expect("manifest.toml"),
        )
        .expect("roles del manifest");
        let mapping: toml::Value = toml::from_str(
            &std::fs::read_to_string(harness.join("roles/tools.toml")).expect("tools.toml"),
        )
        .expect("mapa de verbos");

        let roles = manifest["roles"].as_array().expect("roles del manifest");
        assert!(!roles.is_empty(), "el manifest declara roles");
        for role in roles {
            let id = role["id"].as_str().expect("id del rol");
            let expected: Vec<String> = role["tools"]
                .as_array()
                .expect("tools del rol")
                .iter()
                .map(|verb| {
                    let verb = verb.as_str().expect("verbo");
                    mapping["map"]
                        .get(verb)
                        .and_then(|v| v.as_str())
                        .unwrap_or_else(|| panic!("verbo canonico sin mapear: {verb}"))
                        .to_string()
                })
                .collect();
            let text = std::fs::read_to_string(harness.join(format!("roles/{id}.md")))
                .unwrap_or_else(|e| panic!("falta el contrato de {id}: {e}"));
            assert_eq!(
                contract_tools(&text),
                expected,
                "tools del contrato {id} no son los verbos canonicos mapeados"
            );
        }
    }

    /// No orphan contract: every `.md` of roles/ is a role of the manifest.
    #[test]
    fn no_orphan_role_contract() {
        let harness = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("el directorio del componente harness");
        let manifest = std::fs::read_to_string(harness.join("manifest.toml")).expect("manifest");
        let mut contracts = 0;
        for entry in std::fs::read_dir(harness.join("roles")).expect("roles dir") {
            let path = entry.expect("entrada").path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if name == "README" {
                continue;
            }
            contracts += 1;
            assert!(
                manifest.contains(&format!("id = \"{name}\"")),
                "contrato sin rol en el manifest: {name}"
            );
        }
        assert!(contracts > 0, "hay contratos de rol");
    }
}
