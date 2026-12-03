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
//!   update        update external skills to latest (`skills update`)
//!   uninstall     remove managed skills
//!
//! Dependencies: uv (agent runtime; ensured here if missing), Node/npx (external
//! skills), git (sparse clone), curl/bash (official agent installers).

use manifest::Manifest;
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
    let arg = std::env::args().nth(1).unwrap_or_default();
    let result = match arg.as_str() {
        "update" => run_update(),
        "uninstall" => run_uninstall(),
        "--skills-only" | "skills-only" => run_skills_only(),
        _ => run_install(),
    };
    if let Err(e) = result {
        err(&format!("fallo: {e}"));
        std::process::exit(1);
    }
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
                    let _ = install_skills(&dest, &manifest, &content);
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

/// Full install: ensure uv, install the agent runtime, install skills, curate.
fn run_install() -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("sin HOME"))?;
    let dest = agents_skills_dir(&home);
    std::fs::create_dir_all(&dest)?;

    ensure_node();
    ensure_d2();
    ensure_embed_model();
    agent::install_runtime();

    // Curation installs the skills in-process (no curl|sh recursion).
    agent::curate(|manifest, source| {
        let _ = install_skills(&dest, manifest, source);
    });

    ok("Agente instalado y configurado (runtime + skills + curaduria).");
    Ok(())
}

/// Install own + external skills into `dest`. Shared by full install and
/// --skills-only and the curation callback.
fn install_skills(dest: &Path, manifest: &Manifest, source: &Path) -> io::Result<()> {
    install_own_skills(dest, manifest, source)?;
    install_external_skills();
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
fn sha256_of(path: &Path) -> Result<String, String> {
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
fn set_executable(path: &Path) {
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
fn install_own_skills(dest: &Path, manifest: &Manifest, source: &Path) -> io::Result<()> {
    let Some(agent) = manifest.agent("pi") else {
        err("el manifest no declara el agente pi (continuo).");
        return Ok(());
    };
    let mut n = 0;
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

fn run_ok(program: &str, args: &[&str]) -> bool {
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
