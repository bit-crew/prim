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
fn configure_pi_settings() {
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
fn install_instructions(manifest: &Manifest, content: &Path, agent_dir: &Path) {
    let Some(agent) = manifest.agent(PI_AGENT) else {
        note("el manifest no declara el agente pi (continuo).");
        return;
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
    use super::{resolve_agents, strip_frontmatter, upsert_region, REGION_BEGIN, REGION_END};
    use crate::manifest::Manifest;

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
}
