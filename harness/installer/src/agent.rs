//! Agent runtime install + curation (moved here from rig).
//!
//! Harness owns the agent: it installs the runtime (Pi, gentle-ai) and
//! configures it (Pi settings fix, instructions into AGENTS.md, Engram
//! local, skill-registry refresh).
//!
//! Toolchains are NOT the harness's job: `uv` belongs to the rig (nix profile
//! `vps`), Node is only pulled in because the external skills need `npx`. Skills themselves are installed by the
//! harness skill path (install_own_skills / install_external_skills in main.rs),
//! which the curation here calls IN-PROCESS — no `curl | sh` of install.sh.
//!
//! Non-fatal throughout: logs and continues so a partial install does not abort.

use crate::manifest::Manifest;
use std::path::{Path, PathBuf};
use std::process::Command;

/// El agente que estas instrucciones curan hoy.
pub(crate) const PI_AGENT: &str = "pi";

/// Los agentes que este instalador sabe configurar.
///
/// El adapter de ZeroClaw todavia no existe (W7): cuando se pide, se avisa y
/// se sigue, no se aborta la instalacion.
const SUPPORTED_AGENTS: &[&str] = &[PI_AGENT];

const BLUE: &str = "\x1b[1;34m";
const RESET: &str = "\x1b[0m";

fn note(msg: &str) {
    println!("{BLUE}[agent]{RESET} {msg}");
}

/// The monorepo, cloned (sparse) for the instructions / steering.
///
/// `PRIM_CONTENT_REPO` lo apunta a otro repo (uno local, un fork): asi el
/// instalador se puede probar sin publicar.
const CONTENT_REPO: &str = "https://github.com/bit-crew/prim.git";

/// De donde se saca el contenido, si se puede cambiar.
fn content_repo() -> String {
    std::env::var("PRIM_CONTENT_REPO").unwrap_or_else(|_| CONTENT_REPO.to_string())
}
const CONTENT_SUBPATH: &str = "harness";
/// La carpeta de los contratos de rol, relativa a la raiz del harness.
const ROLES_SUBDIR: &str = "roles";
/// La carpeta del theme, relativa a la raiz del harness.
const THEME_SUBPATH: &str = "theme";

/// Install the agent runtime: Pi, gentle-ai. The harness configures its own
/// agent; every other toolchain (uv, ZeroClaw, ...) belongs to the rig.
pub fn install_runtime() {
    install_pi();
    install_gentle();
    configure_pi_settings();
}

/// Pi — the base coding agent (gentle-ai refuses to run without it), so Pi
/// installs before gentle-ai. Official installer drops `pi` into ~/.local/bin.
fn install_pi() {
    if which("pi") {
        return;
    }
    note("Instalando Pi (install.sh oficial)...");
    let Some(script) = curl_text("https://pi.dev/install.sh") else {
        note("no se pudo descargar install.sh de Pi (continuo)");
        return;
    };
    if sh_stdin(&script) {
        note("Pi instalado.");
    } else {
        note("fallo instalacion de Pi (continuo)");
    }
}

/// gentle-ai — the agent configurator for the Gentleman ecosystem. Installed via
/// its bash-specific install script, then configured non-interactively for Pi.
fn install_gentle() {
    if !which("gentle-ai") {
        note("Instalando gentle-ai (install.sh oficial)...");
        let Some(script) = curl_text(
            "https://raw.githubusercontent.com/Gentleman-Programming/gentle-ai/main/scripts/install.sh",
        ) else {
            note("no se pudo descargar install.sh de gentle-ai (continuo)");
            return;
        };
        // gentle-ai's installer is bash-specific; pipe it to bash.
        if !bash_stdin(&script) {
            note("fallo instalacion de gentle-ai (continuo)");
            return;
        }
    }
    if !which("gentle-ai") {
        note("gentle-ai no quedo en PATH; se omite setup (continuo)");
        return;
    }
    // Non-interactive setup for the Pi agent (gentle-shell).
    note("Configurando gentle-ai para Pi (gentle-shell)...");
    let ok = Command::new("gentle-ai")
        .args([
            "install",
            "--agent",
            "pi",
            "--pi-background-subagents",
            "on",
            "--channel",
            "stable",
        ])
        .env("GENTLE_AI_INSTALL_SCOPE", "global")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        note("gentle-ai configurado para Pi.");
    } else {
        note("fallo gentle-ai install --agent pi (continuo)");
    }
}

/// Post-install Pi settings fix. gentle-ai installs `gentle-pi`, whose `codemode`
/// tool collides with Pi's built-in `codemode`; write `-builtin:codemode` into
/// ~/.pi/agent/settings.json ahead of time. Non-fatal.
///
/// SOLO la instalacion completa desactiva el builtin: en el modo memoria no hay
/// gentle-pi, no hay colision, y el builtin debe quedar activo.
fn configure_pi_settings() {
    disable_builtin_codemode();
}

/// Escribe `-builtin:codemode` en los settings de Pi.
///
/// Es el paso que evita la colision con el `codemode` de gentle-pi, asi que
/// solo aplica cuando gentle-pi esta instalado.
fn disable_builtin_codemode() {
    let Some(home) = dirs::home_dir() else { return };
    let settings = pi_agent_dir(&home).join("settings.json");
    let Ok(raw) = std::fs::read_to_string(&settings) else {
        return; // no settings yet; Pi will resolve on first launch
    };
    let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let obj = match json.as_object_mut() {
        Some(o) => o,
        None => return,
    };
    let disabled = obj
        .entry("disabledExtensions")
        .or_insert_with(|| serde_json::Value::Array(vec![]));
    if let Some(arr) = disabled.as_array_mut() {
        let marker = serde_json::Value::String("-builtin:codemode".into());
        if !arr.contains(&marker) {
            arr.push(marker);
            if let Ok(out) = serde_json::to_string_pretty(&json) {
                if std::fs::write(&settings, out).is_ok() {
                    note(
                        "Pi settings: codemode builtin desactivado (evita colision con gentle-pi).",
                    );
                }
            }
        }
    }
}

// --- memory-only ------------------------------------------------------------

/// La version del core de Engram que instala el modo memoria.
///
/// Pinned: el daemon, la unidad de systemd y la extension tienen que hablar
/// con la misma version. Para bumpearla: cambiar el numero,mirar los assets
/// del tag contra la API de releases
/// (`https://api.github.com/repos/Gentleman-Programming/engram/releases/tags/v<version>`)
/// y actualizar el nombre del asset en `engram_asset_url`.
const ENGRAM_VERSION: &str = "3.7.2";

/// La base de los releases oficiales de Engram.
const ENGRAM_RELEASE_BASE: &str =
    "https://github.com/Gentleman-Programming/engram/releases/download";

/// El puerto del daemon de Engram (el default del core).
const ENGRAM_PORT: u16 = 7437;

/// El paquete npm de la integracion de Engram con Pi (fallback del setup).
const ENGRAM_PI_PACKAGE: &str = "npm:gentle-engram@0.8.0";

/// El nombre de la extension que keeps vivo el daemon.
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
    let done = false
    let socket: net.Socket | undefined
    const finish = (up: boolean): void => {
      if (done) return
      done = true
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
    const unit = spawnSync("systemctl", ["--user", "start", "engram.service"], {
      stdio: "ignore",
    })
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
  pi.on("session_start", () => {
    void ensure()
  })
  pi.on("before_agent_start", () => {
    void ensure()
  })
}
"#;

/// Instala SOLO Engram (con Pi como runtime) y lo deja configurado.
///
/// El modo memoria: memoria persistente, sin harness. NO instala gentle-ai (el
/// binario Go), ni gentle-pi (el paquete npm del shell), ni skills propias ni
/// externas, ni theme/fuentes, ni refresca el skill-registry. NO desactiva el
/// builtin `-builtin:codemode` de Pi (eso solo lo hace la instalacion
/// completa, donde choca con el codemode de gentle-pi). NO toca el switch de
/// RDD ni el review nativo.
///
/// El modo instala el contenido del repo: las instrucciones (el ODD propio,
/// con el Memory Protocol ya adentro) y los contratos de rol. El agente se
/// rige por las reglas del repo, no por las de gentle.
pub fn install_memory_only() {
    note("Modo memoria: Pi + Engram + el contenido del repo (sin gentle-ai, gentle-pi, skills externas ni theme).");

    // 1. Pi es el runtime: sin el no hay agente que use la memoria.
    install_pi();

    // 2. El core de Engram (el daemon), verificado contra el release oficial.
    let core = install_engram_core();

    // 3. La integracion con Pi: el comando oficial del core, que sabe
    //    preservar la entrada npm en los settings de Pi.
    install_engram_for_pi();

    let Some(home) = dirs::home_dir() else {
        note("sin HOME; se omiten el daemon, el guard y el protocolo.");
        return;
    };

    // 4. El daemon vivo.
    install_engram_service(&home, core.as_deref());

    // 5. El guard: si alguien apago el daemon a mano, la extension lo levanta.
    install_engram_guard(&home);

    // 6. El contenido del repo: las instrucciones (el ODD propio, con el
    //    Memory Protocol adentro) y los contratos de rol. Un solo clon.
    install_repo_content(&pi_agent_dir(&home));

    note("Modo memoria listo.");
}

/// Instala el core de Engram si falta.
///
/// El binario sale del release OFICIAL, verificado contra `checksums.txt`
/// ANTES de extraer: un checksum que no coincide, o que no se puede verificar,
/// no instala nada. Del tarball se extrae SOLO el binario `engram`.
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
    let tarball = tmp.join(&asset);
    if !crate::run_ok(
        "curl",
        &["-4", "-fsSL", "-o", tarball.to_str().unwrap_or(""), &url],
    ) {
        note("no se pudo descargar el release de Engram (continuo).");
        let _ = std::fs::remove_dir_all(&tmp);
        return None;
    }

    match crate::sha256_of(&tarball) {
        Ok(actual) if actual == expected => {}
        Ok(_) => {
            note("el sha256 de Engram no coincide: no se instala (continuo).");
            let _ = std::fs::remove_dir_all(&tmp);
            return None;
        }
        Err(message) => {
            note(&format!(
                "no se pudo verificar el sha256 de Engram: {message} (continuo)."
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            return None;
        }
    }

    // Del tarball se extrae SOLO el binario: el release trae mas archivos.
    let Some(entry) = tar_binary_entry(&tarball, "engram") else {
        note("el tarball de Engram no trae el binario (no se instala).");
        let _ = std::fs::remove_dir_all(&tmp);
        return None;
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
        note("no se pudo extraer el binario de Engram (continuo).");
        let _ = std::fs::remove_dir_all(&tmp);
        return None;
    }

    let Some(home) = dirs::home_dir() else {
        note("sin HOME; no se instala el binario de Engram.");
        let _ = std::fs::remove_dir_all(&tmp);
        return None;
    };
    let bin_dir = home.join(".local/bin");
    let _ = std::fs::create_dir_all(&bin_dir);
    let dest = bin_dir.join("engram");
    if std::fs::copy(tmp.join(&entry), &dest).is_err() {
        note("no se pudo instalar el binario de Engram (continuo).");
        let _ = std::fs::remove_dir_all(&tmp);
        return None;
    }
    crate::set_executable(&dest);
    let _ = std::fs::remove_dir_all(&tmp);
    note(&format!(
        "Engram {ENGRAM_VERSION} instalado en {}",
        dest.display()
    ));

    // El binario tiene que correr: si no, se avisa y se sigue.
    if crate::run_ok("engram", &["--version"]) {
        note("Engram responde (--version).");
    } else {
        note("el binario de Engram no responde a --version (continuo).");
    }
    Some(dest)
}

/// El nombre del asset del release para una arquitectura.
fn engram_asset_name(version: &str, arch: &str) -> String {
    format!("engram_{version}_linux_{arch}.tar.gz")
}

/// La URL del asset del release oficial de Engram.
fn engram_asset_url(version: &str, arch: &str) -> String {
    format!(
        "{ENGRAM_RELEASE_BASE}/v{version}/{}",
        engram_asset_name(version, arch)
    )
}

/// La URL de los checksums del release oficial de Engram.
fn engram_checksums_url(version: &str) -> String {
    format!("{ENGRAM_RELEASE_BASE}/v{version}/checksums.txt")
}

/// La arquitectura del release: `x86_64` -> `amd64`, `aarch64` -> `arm64`.
fn engram_arch() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some("amd64"),
        "aarch64" => Some("arm64"),
        _ => None,
    }
}

/// El sha256 que el `checksums.txt` del release le da a un asset.
fn expected_sha256(checksums: &str, asset: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let sum = parts.next()?;
        let name = parts.next()?;
        (name.trim_start_matches('*') == asset).then(|| sum.to_string())
    })
}

/// La entrada del tarball que es el binario.
///
/// El tarball del release trae mas cosas (scripts, docs): de ahi la lista
/// previa y el filtro por nombre.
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

/// La entrada del listado del tarball que es el binario.
///
/// Acepta el nombre pelado (`engram`) y el con carpeta (`bin/engram`).
fn tar_entry_in_listing(listing: &str, name: &str) -> Option<String> {
    listing
        .lines()
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .find(|entry| *entry == name || entry.ends_with(&format!("/{name}")))
        .map(str::to_string)
}

/// Configura Pi para usar la memoria.
///
/// El comando oficial del core (`engram setup pi`) es el que sabe preservar
/// una entrada npm con el mismo nombre en los settings de Pi: por eso los
/// settings NO se editan a mano, nunca. Si el comando falla, el camino
/// directo es `pi install npm:gentle-engram@<version>`.
///
/// No se registra Engram como MCP: el setup oficial no lo hace y no hace falta.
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

/// La unidad systemd de usuario que deja el daemon vivo.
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

/// Deja el daemon vivo: unidad systemd de usuario, o el daemon detached.
///
/// `engram serve [port]` corre en foreground: con systemd lo supervisa el
/// servicio. Sin systemd de usuario (no hay bus), el plan B es `engram run -d`.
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

/// Escribe la extension que vuelve a levantar el daemon si alguien lo apago.
///
/// Pi autodetecta `~/.pi/agent/extensions/*.ts`.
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

/// Curate the agent after installing it: inject our instructions into AGENTS.md,
/// keep Engram local, refresh the skill index. `install_skills` is a callback so
/// the skills are installed IN-PROCESS by the harness (no curl|sh recursion).
///
/// `agents` says who to install. Empty means every agent the manifest declares.
/// The callback gets the agents that were actually installed: their tools are
/// theirs alone.
pub fn curate(agents: &[String], install_skills: impl Fn(&Manifest, &Path, &[String])) {
    let Some(home) = dirs::home_dir() else {
        note("sin HOME; se omite la curaduria.");
        return;
    };

    let Some(content) = clone_content() else {
        note("no se pudo clonar prim para las instrucciones (continuo).");
        ensure_engram_local();
        refresh_index();
        return;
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
            return;
        }
    };

    install_instructions(&manifest, &content, &pi_agent_dir(&home));
    install_role_contracts(&content, &pi_agent_dir(&home));
    install_theme(&content);

    // Quien se instala: los pedidos, o los que declara el manifest.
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

    install_skills(&manifest, &content, &installed);

    let _ = std::fs::remove_dir_all(&content);

    ensure_engram_local();
    refresh_index();

    note("Curaduria del agente completa.");
}

/// Los agentes a instalar: los pedidos, o los que declara el manifest.
///
/// Sin lista, instala todos: el manifest es la fuente canonica.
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

/// Write the agent's instructions into its AGENTS.md.
///
/// The managed content lives in a marked region that is replaced on every
/// install, so the file does not grow. Content outside the region is never
/// touched.
/// El cuerpo del bloque administrado: las instrucciones del agente, con el
/// placeholder del Memory Protocol ya reemplazado por su texto.
///
/// El Memory Protocol viaja con las instrucciones a proposito: es el respaldo
/// para los subagentes, a los que el README de gentle-engram aclara que el
/// protocolo NO se inyecta en el prompt.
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

/// El marcador de inicio del bloque administrado.
const REGION_BEGIN: &str = "<!-- prim:harness:begin -->";

/// El marcador de fin del bloque administrado.
const REGION_END: &str = "<!-- prim:harness:end -->";

/// Los marcadores de las versiones anteriores del instalador.
const LEGACY_MARKERS: &[&str] = &[
    "<!-- Managed by devlab-install. Source: prim-skills -->",
    "<!-- Managed by harness-install. Source: prim/harness -->",
];

/// Pone el bloque administrado en el texto.
///
/// Si el archivo es solo bloques viejos, se reemplazan enteros (esas son las
/// copias que dejo la version anterior). Si tiene contenido propio, los bloques
/// viejos se dejan y el nuevo se agrega al final.
fn upsert_region(existing: &str, body: &str) -> String {
    let region = format!("{REGION_BEGIN}\n{body}\n{REGION_END}\n");
    if let Some((begin, end)) = region_span(existing) {
        let mut out = String::with_capacity(existing.len() + region.len());
        out.push_str(&existing[..begin]);
        out.push_str(&region);
        out.push_str(&existing[end..]);
        return out;
    }
    if existing.trim().is_empty() || is_only_legacy(existing) {
        return region;
    }
    let mut out = existing.trim_end().to_string();
    out.push_str("\n\n");
    out.push_str(&region);
    out
}

/// Los limites del bloque administrado, si esta.
fn region_span(text: &str) -> Option<(usize, usize)> {
    let begin = text.find(REGION_BEGIN)?;
    let mut end = text[begin..].find(REGION_END)? + begin + REGION_END.len();
    if text[end..].starts_with('\n') {
        end += 1;
    }
    Some((begin, end))
}

/// Si el archivo solo tiene bloques del instalador viejo.
///
/// Cada bloque va de su marcador al siguiente (o al final del archivo), asi
/// que el contenido entre marcadores es del bloque y no del usuario.
fn is_only_legacy(text: &str) -> bool {
    let mut rest = text.trim();
    while !rest.is_empty() {
        let next = LEGACY_MARKERS
            .iter()
            .filter_map(|marker| rest.find(marker).map(|index| (index, *marker)))
            .min_by_key(|(index, _)| *index);
        let Some((index, marker)) = next else {
            return false;
        };
        rest = &rest[index + marker.len()..];
        let following = LEGACY_MARKERS
            .iter()
            .filter_map(|m| rest.find(m).map(|i| (i, *m)))
            .min_by_key(|(i, _)| *i);
        rest = match following {
            Some((index, _)) => &rest[index..],
            None => "",
        };
    }
    true
}

/// Leave the theme and the fonts where the tools look for them.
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

/// Copia los contratos de rol al directorio de agentes de Pi.
///
/// Pi autodetecta `~/.pi/agent/agents/*.md`: ahi cada rol existe como agente.
/// El contenido sale del repo clonado (`harness/roles/*.md`), igual que las
/// instrucciones.
fn install_role_contracts(content: &Path, agent_dir: &Path) {
    let target = agent_dir.join("agents");
    let copied = copy_role_contracts(&content.join(ROLES_SUBDIR), &target);
    note(&format!(
        "{copied} contratos de rol copiados a {}",
        target.display()
    ));
}

/// Copia los contratos de rol al destino.
///
/// Los `.md` de la carpeta de roles son contratos; el README no lo es y se
/// salta. Devuelve cuantos se copiaron. Un contrato ausente o ilegible no
/// corta la instalacion: se avisa y se sigue.
fn copy_role_contracts(roles_dir: &Path, target: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(roles_dir) else {
        note("no se encontraron contratos de rol (continuo).");
        return 0;
    };
    if std::fs::create_dir_all(target).is_err() {
        note("no se pudo crear el directorio de agentes (continuo).");
        return 0;
    }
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

/// Instala el contenido del repo en el home del agente: las instrucciones
/// (el ODD propio, con el Memory Protocol adentro) y los contratos de rol.
///
/// Un solo clon. En el modo memoria el agente se rige por las reglas del
/// repo, no por las de gentle.
fn install_repo_content(agent_dir: &Path) {
    let Some(content) = clone_content() else {
        note("no se pudo clonar prim para las instrucciones y los contratos (continuo).");
        return;
    };
    match Manifest::load(&content.join("manifest.toml")) {
        Ok(manifest) => {
            install_instructions(&manifest, &content, agent_dir);
            install_role_contracts(&content, agent_dir);
        }
        Err(message) => note(&format!("{message} (continuo).")),
    }
    let _ = std::fs::remove_dir_all(&content);
}

/// Sparse-clone the harness (manifest, instructions, skills, theme) into a temp dir.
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

const ODD_MEMORY_STEPS: &str = "\
   Before exploring, query your persistent memory (Engram) for relevant prior\n\
   decisions, conventions and bugs, so context accumulates across sessions\n\
   instead of resetting. After significant work, save the decision or learning.\n\n";

/// Keep Engram LOCAL only (intent assertion; local is the default).
fn ensure_engram_local() {
    note("Engram en modo local (sin Engram Cloud).");
}

/// Regenerate gentle's skill index so it reflects the curated set.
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

/// Is `bin` on PATH? (adds .exe/.cmd on Windows for local dev/testing).
fn which(bin: &str) -> bool {
    which_path(bin).is_some()
}

/// La ruta del binario, si esta en el PATH.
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

/// Fetch a URL's body as text. IPv4 forced to avoid hanging on broken IPv6.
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

fn sh_stdin(script: &str) -> bool {
    pipe_to("sh", script)
}

fn bash_stdin(script: &str) -> bool {
    pipe_to("bash", script)
}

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
    use super::{
        copy_role_contracts, engram_asset_name, engram_asset_url, engram_checksums_url,
        expected_sha256, instruction_body, render_engram_unit, resolve_agents, strip_frontmatter,
        tar_entry_in_listing, upsert_region, ENGRAM_GUARD_EXTENSION, ENGRAM_VERSION,
        ODD_MEMORY_STEPS, REGION_BEGIN, REGION_END,
    };
    use crate::manifest::Manifest;
    use std::path::Path;

    /// El manifest con dos agentes, para probar el reparto.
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

    /// La URL del asset tiene el nombre exacto que publica el release, para
    /// cada arquitectura soportada.
    #[test]
    fn the_release_url_is_built_for_every_arch() {
        let cases = [("amd64", "linux_amd64"), ("arm64", "linux_arm64")];
        for (arch, suffix) in cases {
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

    /// Los checksums se bajan del mismo tag que el asset.
    #[test]
    fn the_checksums_url_is_the_same_tag() {
        assert_eq!(
            engram_checksums_url(ENGRAM_VERSION),
            format!(
                "https://github.com/Gentleman-Programming/engram/releases/download/v{ENGRAM_VERSION}/checksums.txt"
            )
        );
    }

    /// El sha256 se busca por nombre de asset, no por posicion.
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

    /// La unidad systemd apunta al binario absoluto y reinicia siempre.
    #[test]
    fn the_systemd_unit_is_complete() {
        let unit = render_engram_unit(Path::new("/home/user/.local/bin/engram"));
        assert!(unit.contains("ExecStart=/home/user/.local/bin/engram serve 7437"));
        assert!(unit.contains("Restart=always"));
        assert!(unit.contains("WantedBy=default.target"));
        assert!(unit.contains("Type=simple"));
    }

    /// La extension del guard busca el puerto de memoria y levanta el daemon.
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

    /// El modo memoria NO desactiva el builtin codemode de Pi: sin gentle-pi no
    /// hay colision, asi que el builtin tiene que quedar activo.
    ///
    /// Se comprueba sobre el codigo: la ruta de memoria no puede llamar ni a
    /// `configure_pi_settings` ni a `disable_builtin_codemode`.
    #[test]
    fn the_memory_mode_keeps_the_builtin_codemode() {
        let source = include_str!("agent.rs");
        let body = source
            .split("pub fn install_memory_only()")
            .nth(1)
            .expect("install_memory_only");
        let body = body.split("\n}").next().unwrap_or(body);
        assert!(!body.contains("disable_builtin_codemode"));
        assert!(!body.contains("configure_pi_settings"));
    }

    /// La ruta de instalacion completa sigue desactivando el builtin (eso evita
    /// la colision con el codemode de gentle-pi).
    #[test]
    fn the_full_install_still_disables_the_builtin_codemode() {
        let source = include_str!("agent.rs");
        let body = source
            .split("fn configure_pi_settings()")
            .nth(1)
            .expect("configure_pi_settings");
        let body = body.split("\n}").next().unwrap_or(body);
        assert!(body.contains("disable_builtin_codemode"));
    }

    /// El cuerpo de las instrucciones lleva el Memory Protocol adentro: el
    /// placeholder del documento se reemplaza al escribir, asi el ODD propio
    /// viaja con su politica de memoria.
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

    /// El binario del tarball se busca por nombre, entre los archivos de mas.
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

    /// Un directorio temporal propio del test.
    fn scratch(name: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!("prim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    /// Los contratos de rol se copian al directorio de agentes de Pi, con el
    /// nombre del archivo. El README no es un contrato: no se copia.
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

    /// Un contrato que no existe no rompe la instalacion: se sigue y se avisa.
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

    /// Los tools del frontmatter de un contrato: la lista YAML bajo `tools:`.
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

    /// Cada rol del manifest tiene un contrato, y los tools del contrato son
    /// los verbos canonicos mapeados a tools de Pi. Un contrato no puede pedir
    /// una tool que Pi no tiene (el verbo `glob` no existe en Pi).
    #[test]
    fn every_manifest_role_has_a_contract_with_mapped_tools() {
        use serde::Deserialize;
        use std::collections::BTreeMap;

        #[derive(Deserialize)]
        struct RoleEntry {
            id: String,
            tools: Vec<String>,
        }
        #[derive(Deserialize)]
        struct RolesFile {
            roles: Vec<RoleEntry>,
        }
        #[derive(Deserialize)]
        struct MapFile {
            map: BTreeMap<String, String>,
        }

        let harness = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("el directorio del componente harness");
        let manifest: RolesFile = toml::from_str(
            &std::fs::read_to_string(harness.join("manifest.toml")).expect("manifest.toml"),
        )
        .expect("roles del manifest");
        let mapping: MapFile = toml::from_str(
            &std::fs::read_to_string(harness.join("roles/tools.toml")).expect("tools.toml"),
        )
        .expect("mapa de verbos");

        assert!(!manifest.roles.is_empty(), "el manifest declara roles");
        for role in &manifest.roles {
            let contract = harness.join(format!("roles/{}.md", role.id));
            let text = std::fs::read_to_string(&contract)
                .unwrap_or_else(|e| panic!("falta el contrato de {}: {e}", role.id));
            let expected: Vec<String> = role
                .tools
                .iter()
                .map(|verb| {
                    mapping
                        .map
                        .get(verb)
                        .unwrap_or_else(|| panic!("verbo canonico sin mapear: {verb}"))
                        .clone()
                })
                .collect();
            assert_eq!(
                contract_tools(&text),
                expected,
                "tools del contrato {} no son los verbos canonicos mapeados",
                role.id
            );
        }
    }

    /// Ningun contrato huerfano: todo `.md` de roles/ es un rol del manifest.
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
