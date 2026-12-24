//! prim — the umbrella orchestrator.
//!
//! A thin console selector turned lifecycle manager: `prim` picks which
//! components of the ecosystem to act on and invokes each component's own
//! installer, forwarding the verb (`install|update|uninstall`, default
//! install). Since P3 the split is: rig is activated over Nix directly
//! (src/nix.rs: home-manager against the global flake, prim-owned receipt),
//! while harness keeps its install.sh path. This honors the install
//! matrix: harness alone / rig+harness / core+harness / all. prim also
//! self-owns its binary (~/.local/bin/prim): the root install.sh puts it
//! there and `prim update` self-updates it from the repo's "latest"
//! release before updating components.
//!
//! S8 self-sufficiency: before installing rig (explicit `prim install`,
//! bare keys or the interactive selector), prim bootstraps the machine
//! itself — apt update/upgrade, official Nix single-user install and the
//! static identity file. `prim bootstrap` runs the same flow standalone.
//!
//! Each selected component's install.sh is fetched from raw.githubusercontent
//! and piped to `sh`. Components installed in order: rig (environment) first,
//! then harness (agent), then core — so the agent lands on a ready environment.
//! Optional components (S11b, e.g. files) never ride along 'all' installs:
//! they opt in per machine via explicit key or menu number.
//!
//! `prim check [--out <path>] [--json] [--strict]` is the deterministic
//! gate: it runs the repo's own checks (cargo fmt/clippy/test, shellcheck)
//! plus the host-safety policy rules, and writes a line-oriented JSON
//! receipt a gate can consume. No model judgment: same tree, same verdict.
//! `--strict` makes a skipped check (tool absent) fail the gate instead of
//! passing it silently.
//!
//! `prim doctor [--prune]` (P5) is read-only diagnostics of the Nix stack:
//! nix, rig receipt, flake reachability, store size, direnv GC roots and
//! pre-Nix leftovers (advisory only); `--prune` adds nix-collect-garbage.

use std::io::{self, Write};
use std::process::{Command, Stdio};

mod bootstrap;
mod check;
mod doctor;
mod dotfiles;
mod files;
mod lifecycle;
mod nix;
mod org;

/// Base raw URL of the monorepo's main branch.
const RAW_BASE: &str = "https://raw.githubusercontent.com/bit-crew/prim/main";

/// A selectable component.
#[derive(Clone, Copy)]
struct Component {
    key: &'static str,
    name: &'static str,
    description: &'static str,
    /// Path to the component's install.sh inside the repo. None = not shippable yet.
    install_path: Option<&'static str>,
    /// True = the installer lives in this CLI (there is no install.sh): the
    /// core's instance is provisioned with the APIs, not with a script.
    native: bool,
    /// False = excluded from 'all'/'todo' selections (files: the rig vps
    /// flow chains it instead — S1/S2 of odd/tasks/rig-workstation-files.md;
    /// an explicit key or menu number still installs/repairs it).
    in_all: bool,
}

/// Order here is also the install order (rig → harness → core → files).
const COMPONENTS: &[Component] = &[
    Component {
        key: "rig",
        name: "Rig (dev environment)",
        description: "dev workstation: toolchains, herdr, editor, dotfiles, host infra + the ~/work SMB share (vps profile). No agent.",
        install_path: Some("install.sh"),
        native: false,
        in_all: true,
    },
    Component {
        key: "harness",
        name: "Harness (agent)",
        description:
            "agent runtime (Pi + gentle-ai) + skills. Use --skills-only for skills alone.",
        install_path: Some("harness/install.sh"),
        native: false,
        in_all: true,
    },
    Component {
        key: "core",
        name: "Core (operating core)",
        description: "the instance of the Core in your own accounts: Turso, R2, the Worker, Discord and Tailscale.",
        install_path: None,
        native: true,
        in_all: true,
    },
    Component {
        key: "files",
        name: "Files (SMB over Tailscale)",
        description: "workstation share of ~/work over SMB, tailnet-only. Installed with the rig (vps profile); explicit install repairs it.",
        install_path: Some("files/install.sh"),
        native: false,
        in_all: false,
    },
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `prim org ...` — organization management, not an install component.
    if args.first().map(|a| a == "org").unwrap_or(false) {
        org::run(&args[1..]);
        return;
    }

    // Explicit verbs; anything else is the back-compat path: bare component
    // keys (`prim rig harness`) or the no-arg interactive selector.
    match args.first().map(String::as_str) {
        Some("bootstrap") => {
            if args.len() != 1 {
                eprintln!("uso: prim bootstrap  (sin argumentos)");
                std::process::exit(2);
            }
            if let Err(e) = bootstrap::run() {
                eprintln!("[prim] bootstrap fallo: {e}");
                std::process::exit(1);
            }
        }
        Some("install") => install_components(&args[1..]),
        Some("update") => {
            if args.len() != 1 {
                eprintln!("uso: prim update  (sin argumentos; actualiza todo lo instalado)");
                std::process::exit(2);
            }
            lifecycle::update();
        }
        Some("uninstall") => lifecycle::uninstall(&args[1..]),
        // `prim config` — la configuracion efectiva de la organizacion, leida
        // y validada por el Core (el validador del canon vive en el Core: el
        // CLI no reimplementa las garantias).
        Some("config") => {
            if args.len() > 1 {
                eprintln!("uso: prim config  (sin argumentos)");
                std::process::exit(2);
            }
            if !config() {
                std::process::exit(1);
            }
        }
        // `prim files password [--rotate]` — the SMB credential of the
        // files component. The component generates it; this only reads
        // it back (or asks for a new one).
        Some("files") => match files::parse_args(&args[1..]) {
            files::FilesCmd::Password => {
                if !files::print_password() {
                    std::process::exit(1);
                }
            }
            files::FilesCmd::Rotate => {
                if !files::rotate_password() {
                    std::process::exit(1);
                }
            }
            files::FilesCmd::Set => {
                if !files::set_password() {
                    std::process::exit(1);
                }
            }
        },
        // `prim check [--out <path>] [--json] [--strict]` — the
        // deterministic gate: the repo's own checks plus the policy rules,
        // with a receipt. `--strict` turns a skipped check into a failure.
        Some("check") => {
            if args[1..].iter().any(|a| a == "--help" || a == "-h") {
                println!("{}", check::usage());
                return;
            }
            match check::parse_args(&args[1..]) {
                Some(opts) => {
                    if !check::run(&opts) {
                        std::process::exit(1);
                    }
                }
                None => {
                    eprintln!("{}", check::usage());
                    std::process::exit(2);
                }
            }
        }
        Some("status") => {
            if args.len() != 1 {
                eprintln!("uso: prim status");
                std::process::exit(2);
            }
            lifecycle::status();
        }
        // `prim doctor [--prune]` — read-only diagnostics; --prune adds
        // nix-collect-garbage (P5). Not a component: handled like org.
        Some("doctor") => match doctor::parse_args(&args[1..]) {
            Some(prune) => {
                if !doctor::run(prune) {
                    std::process::exit(1);
                }
            }
            None => {
                eprintln!("uso: prim doctor [--prune]");
                std::process::exit(2);
            }
        },
        _ => install_components(&args),
    }
}

/// Install flow (also the back-compat bare-keys path): resolve the selection
/// (accepting `--profile <p>` / `--profile=<p>` anywhere for rig), ask the
/// harness mode once, then run each selected component — rig over Nix, the
/// rest through their own install.sh.
fn install_components(args: &[String]) {
    let (args, profile_arg) = strip_profile_arg(args);
    let (args, agents_arg) = strip_agents_arg(&args);
    let (args, org_arg) = strip_org_arg(&args);
    let chosen = if args.is_empty() {
        interactive_select()
    } else {
        select_from(COMPONENTS, &args.join(" "))
    };

    if chosen.is_empty() {
        eprintln!("[prim] nothing selected");
        std::process::exit(1);
    }

    // S8: prim is self-sufficient — when rig is selected, bootstrap the
    // machine (apt, Nix, identity) once per invocation, before components.
    if chosen.contains(&"rig") {
        if let Err(e) = bootstrap::run() {
            eprintln!("[prim] bootstrap fallo: {e}");
            std::process::exit(1);
        }
    }

    // Ask the harness install mode once, up front, if harness is selected.
    let harness_skills_only = if chosen.contains(&"harness") {
        ask_skills_only()
    } else {
        false
    };

    let mut failures = 0;
    let mut chained_files = false;
    for comp in COMPONENTS.iter().filter(|c| chosen.contains(&c.key)) {
        // rig: prim speaks Nix directly (P3) — activate the flake and write
        // prim's own receipt; rig/install.sh is no longer invoked.
        if comp.key == "rig" {
            println!("[prim] instalando rig (nix)...");
            let profile = nix::resolve_profile(profile_arg.as_deref());
            if !nix::activate(&profile) || nix::write_receipt(&profile).is_err() {
                eprintln!("[prim] fallo instalando rig (continuo).");
                failures += 1;
                continue;
            }
            // Workstation share (S1/S2): the vps profile IS the workstation,
            // so the rig install configures the ~/work SMB share right after
            // the activation. Client profiles never serve SMB.
            if profile == "vps" {
                if nix::dry_run() {
                    println!("[prim] PRIM_DRY_RUN=1: no se ejecuta files; encadenaria 'files/install.sh' (share de ~/work) y el hardening del host.");
                } else {
                    println!("[prim] instalando files (share ~/work del workstation)...");
                    if !run_component("files/install.sh", &[]) {
                        eprintln!("[prim] fallo instalando files (continuo).");
                        failures += 1;
                    } else {
                        chained_files = true;
                    }
                    // Host hardening (firewall + sshd baseline): the rig owns
                    // it, so every rig update re-applies it. Same chain as
                    // files, but as root: it owns /etc, nftables and sshd.
                    println!("[prim] aplicando hardening del host (firewall + sshd)...");
                    if !run_component_root("rig/vps/harden-vps.sh", &["--confirm"]) {
                        eprintln!("[prim] fallo aplicando hardening (continuo).");
                        failures += 1;
                    }
                }
            }
            continue;
        }
        // The rig chain already installed files; skip the explicit pass.
        if comp.key == "files" && chained_files {
            continue;
        }
        // core: the installer is this CLI (there is no install.sh): it
        // provisions the instance with the APIs of each provider.
        if comp.native {
            println!("[prim] instalando {}...", comp.key);
            match lifecycle::instalar_core(org_arg.as_deref()) {
                Ok(()) => {}
                Err(e) => match e {
                    lifecycle::ErrorCore::Uso(_) => {
                        eprintln!("[prim] {}", e.mensaje());
                        std::process::exit(2);
                    }
                    lifecycle::ErrorCore::Fallo(_) => {
                        eprintln!("error: {}", e.mensaje());
                        failures += 1;
                    }
                },
            }
            continue;
        }
        match comp.install_path {
            None => {
                eprintln!("[prim] {} aun no es instalable; se omite.", comp.key);
            }
            Some(path) => {
                let extra = if comp.key == "harness" {
                    harness_extra(harness_skills_only, agents_arg.as_deref())
                } else {
                    Vec::new()
                };
                let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
                println!("[prim] instalando {}...", comp.key);
                if !run_component(path, &extra) {
                    eprintln!("[prim] fallo instalando {} (continuo).", comp.key);
                    failures += 1;
                }
            }
        }
    }

    if failures > 0 {
        std::process::exit(1);
    }
    println!("[prim] listo.");
}

/// Remove `--org <nombre>` (also `--org=<nombre>`) from install args and
/// return the remaining args plus the organization name, if given.
///
/// The core's instance belongs to an organization: `--org` says which one
/// when there is more than one.
fn strip_org_arg(args: &[String]) -> (Vec<String>, Option<String>) {
    let mut rest = Vec::new();
    let mut org = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            org = Some(arg.clone());
            skip_next = false;
        } else if arg == "--org" {
            skip_next = true;
        } else if let Some(v) = arg.strip_prefix("--org=") {
            org = Some(v.to_string());
        } else {
            rest.push(arg.clone());
        }
    }
    (rest, org)
}

/// `prim config`: la configuracion efectiva de la organizacion.
///
/// El Core la lee y la valida (`core/src/config.rs`): el CLI muestra lo que
/// el Core dice y sale con codigo 1 si contradice una garantia.
fn config() -> bool {
    let Some(binario) = lifecycle::binario_del_core() else {
        eprintln!(
            "error: no se encontro el binario del core (prim-mcp): corre 'prim install core' o 'cargo build -p prim-core --bin prim-mcp'"
        );
        return false;
    };
    match Command::new(binario).arg("--config").output() {
        Ok(salida) => {
            print!("{}", String::from_utf8_lossy(&salida.stdout));
            if !salida.status.success() {
                let stderr = String::from_utf8_lossy(&salida.stderr).trim().to_string();
                if !stderr.is_empty() {
                    eprintln!("error: {stderr}");
                }
            }
            salida.status.success()
        }
        Err(e) => {
            eprintln!("error: no se pudo correr el binario del core: {e}");
            false
        }
    }
}

/// Show the menu and read the user's selection from stdin.
fn interactive_select() -> Vec<&'static str> {
    println!("prim — selector de instalacion\n");
    // Only the primary components are menu entries: files rides with the rig
    // (vps profile) and stays reachable by explicit key for repair.
    for (i, c) in COMPONENTS.iter().filter(|c| c.in_all).enumerate() {
        let tag = if c.install_path.is_none() && !c.native {
            " (proximamente)"
        } else {
            ""
        };
        println!("  {}) {}{} — {}", i + 1, c.name, tag, c.description);
    }
    println!("  a) todo");
    print!("\nElige componentes (ej. 1 2, o 'a'): ");
    let _ = io::stdout().flush();

    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return vec![];
    }
    select_from(COMPONENTS, line.trim())
}

/// Ask whether to install harness as agent runtime+skills or skills only.
fn ask_skills_only() -> bool {
    print!("[prim] harness: instalar el agente completo (Pi + gentle-ai) o solo skills? [completo/skills] (completo): ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return false;
    }
    matches!(
        line.trim().to_lowercase().as_str(),
        "skills" | "s" | "solo" | "skills-only"
    )
}

/// Map a raw selection string to keys from `list`. 'a'/'all'/'todo' = every
/// in_all component (optional ones like files are skipped, S11b); otherwise
/// 1-based indices (positions in `list`) or component keys by name. Used for
/// both the install menu (all components) and the uninstall picker
/// (installed components only).
fn select_from(list: &[Component], input: &str) -> Vec<&'static str> {
    let lower = input.to_lowercase();
    if matches!(lower.as_str(), "a" | "all" | "todo") {
        return list.iter().filter(|c| c.in_all).map(|c| c.key).collect();
    }
    let mut out = Vec::new();
    for tok in lower.split([' ', ',']).filter(|s| !s.is_empty()) {
        if let Ok(n) = tok.parse::<usize>() {
            if n >= 1 && n <= list.len() {
                push_unique(&mut out, list[n - 1].key);
            }
        } else if let Some(c) = list.iter().find(|c| c.key == tok) {
            push_unique(&mut out, c.key);
        }
    }
    out
}

fn push_unique(v: &mut Vec<&'static str>, key: &'static str) {
    if !v.contains(&key) {
        v.push(key);
    }
}

/// The flags the harness component gets.
///
/// The harness installs what each agent needs (S42), so the agent list has to
/// reach it; the skills-only mode is the other switch it understands.
fn harness_extra(skills_only: bool, agents: Option<&str>) -> Vec<String> {
    let mut extra = Vec::new();
    if skills_only {
        extra.push("--skills-only".to_string());
    }
    if let Some(agents) = agents {
        extra.push("--agents".to_string());
        extra.push(agents.to_string());
    }
    extra
}

/// Remove `--agents <lista>` (also `--agents=<lista>`) from install args and
/// return the remaining args plus the agent list, if given.
///
/// The harness installs different content per agent (S42): the tools of the
/// agent's role, not the ones of everybody.
fn strip_agents_arg(args: &[String]) -> (Vec<String>, Option<String>) {
    let mut rest = Vec::new();
    let mut agents = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            agents = Some(arg.clone());
            skip_next = false;
        } else if arg == "--agents" {
            skip_next = true;
        } else if let Some(v) = arg.strip_prefix("--agents=") {
            agents = Some(v.to_string());
        } else {
            rest.push(arg.clone());
        }
    }
    (rest, agents)
}

/// Remove `--profile <p>` (also `--profile=<p>`) from install args and
/// return the remaining args plus the profile value, if given.
fn strip_profile_arg(args: &[String]) -> (Vec<String>, Option<String>) {
    let mut rest = Vec::new();
    let mut profile = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            profile = Some(arg.clone());
            skip_next = false;
        } else if arg == "--profile" {
            skip_next = true;
        } else if let Some(v) = arg.strip_prefix("--profile=") {
            profile = Some(v.to_string());
        } else {
            rest.push(arg.clone());
        }
    }
    (rest, profile)
}

/// Download a component's install.sh and run it with `sh`, passing `extra` args.
/// The script is fetched via curl and piped to `sh -s -- <extra>`.
fn run_component(install_path: &str, extra: &[&str]) -> bool {
    let url = format!("{RAW_BASE}/{install_path}");
    let script = match curl_text(&url) {
        Some(s) => s,
        None => {
            eprintln!("[prim] no se pudo descargar {url}");
            return false;
        }
    };
    let mut args = vec!["-s", "--"];
    args.extend_from_slice(extra);
    pipe_to_sh(&script, &args)
}

/// Like run_component, but the script runs as root. The host hardening owns
/// /etc, the nftables table and the sshd drop-in, so it cannot run as the
/// unprivileged user that `prim install rig` starts from.
fn run_component_root(install_path: &str, extra: &[&str]) -> bool {
    let url = format!("{RAW_BASE}/{install_path}");
    let script = match curl_text(&url) {
        Some(s) => s,
        None => {
            eprintln!("[prim] no se pudo descargar {url}");
            return false;
        }
    };
    let mut args = vec!["sh", "-s", "--"];
    args.extend_from_slice(extra);
    pipe_to_cmd("sudo", &args, &script)
}

/// Fetch a URL body as text (IPv4 forced to avoid broken-IPv6 hangs).
fn curl_text(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-4", "-fsSL", url])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Pipe `script` to `sh` with the given args, inheriting stdout/stderr/stdin so
/// the component installer's own prompts (e.g. rig's dc1/vps question) work.
fn pipe_to_sh(script: &str, args: &[&str]) -> bool {
    pipe_to_cmd("sh", args, script)
}

/// Same, but with a different program: `sudo sh -s --` runs the script as
/// root, which the host hardening needs (/etc, nftables, sshd).
fn pipe_to_cmd(program: &str, args: &[&str], script: &str) -> bool {
    let child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .spawn();
    match child {
        Ok(mut c) => {
            if let Some(mut stdin) = c.stdin.take() {
                let _ = stdin.write_all(script.as_bytes());
                drop(stdin); // close so sh starts reading
            }
            c.wait().map(|s| s.success()).unwrap_or(false)
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Selection accepts indices, keys, 'all', mixed separators, and drops
    /// unknown tokens (the back-compat bare-keys contract).
    #[test]
    fn select_from_maps_tokens_to_keys() {
        assert_eq!(select_from(COMPONENTS, "1 2"), vec!["rig", "harness"]);
        assert_eq!(
            select_from(COMPONENTS, "rig,harness"),
            vec!["rig", "harness"]
        );
        assert_eq!(select_from(COMPONENTS, "RIG"), vec!["rig"]);
        assert_eq!(select_from(COMPONENTS, "a"), vec!["rig", "harness", "core"]);
        assert_eq!(select_from(COMPONENTS, "2 2"), vec!["harness"]);
        assert!(select_from(COMPONENTS, "zzz").is_empty());
        assert!(select_from(COMPONENTS, "9").is_empty());
    }

    /// Optional components (files, S11b): 'all'/'todo' skip them — a
    /// default install never grows the Samba share — while the bare key
    /// and the menu index still select them explicitly.
    #[test]
    fn select_from_all_excludes_optional_components() {
        assert_eq!(
            select_from(COMPONENTS, "all"),
            vec!["rig", "harness", "core"]
        );
        assert_eq!(
            select_from(COMPONENTS, "todo"),
            vec!["rig", "harness", "core"]
        );
        assert_eq!(select_from(COMPONENTS, "files"), vec!["files"]);
        assert_eq!(select_from(COMPONENTS, "4"), vec!["files"]);
    }

    /// --profile is accepted and stripped anywhere in install args, in both
    /// `--profile <p>` and `--profile=<p>` forms; everything else passes
    /// through untouched.
    #[test]
    fn strip_profile_arg_matrix() {
        fn s(v: &[&str]) -> Vec<String> {
            v.iter().map(|x| x.to_string()).collect()
        }
        let cases: Vec<(&str, Vec<&str>, Vec<&str>, Option<&str>)> = vec![
            (
                "split form after key",
                vec!["rig", "--profile", "dc1"],
                vec!["rig"],
                Some("dc1"),
            ),
            (
                "split form before keys",
                vec!["--profile", "vps", "rig", "harness"],
                vec!["rig", "harness"],
                Some("vps"),
            ),
            (
                "equals form",
                vec!["--profile=dc1", "rig"],
                vec!["rig"],
                Some("dc1"),
            ),
            (
                "no profile at all",
                vec!["rig", "harness"],
                vec!["rig", "harness"],
                None,
            ),
            (
                "dangling flag keeps rest",
                vec!["rig", "--profile"],
                vec!["rig"],
                None,
            ),
        ];
        for (name, input, rest, profile) in cases {
            let (got_rest, got_profile) = strip_profile_arg(&s(&input));
            assert_eq!(got_rest, s(&rest), "{name}");
            assert_eq!(got_profile.as_deref(), profile, "{name}");
        }
    }

    /// --agents is accepted and stripped anywhere in install args, in both
    /// `--agents <lista>` and `--agents=<lista>` forms; everything else passes
    /// through untouched. The harness installs what each agent needs, so the
    /// list has to reach the component.
    #[test]
    fn strip_agents_arg_matrix() {
        fn s(v: &[&str]) -> Vec<String> {
            v.iter().map(|x| x.to_string()).collect()
        }
        let cases: Vec<(&str, Vec<&str>, Vec<&str>, Option<&str>)> = vec![
            (
                "split form after key",
                vec!["harness", "--agents", "pi,zeroclaw"],
                vec!["harness"],
                Some("pi,zeroclaw"),
            ),
            (
                "split form before keys",
                vec!["--agents", "pi", "rig", "harness"],
                vec!["rig", "harness"],
                Some("pi"),
            ),
            (
                "equals form",
                vec!["--agents=zeroclaw", "harness"],
                vec!["harness"],
                Some("zeroclaw"),
            ),
            (
                "no agents at all",
                vec!["rig", "harness"],
                vec!["rig", "harness"],
                None,
            ),
            (
                "dangling flag keeps rest",
                vec!["harness", "--agents"],
                vec!["harness"],
                None,
            ),
        ];
        for (name, input, rest, agents) in cases {
            let (got_rest, got_agents) = strip_agents_arg(&s(&input));
            assert_eq!(got_rest, s(&rest), "{name}");
            assert_eq!(got_agents.as_deref(), agents, "{name}");
        }
    }

    /// --org is accepted and stripped anywhere in install args, in both
    /// `--org <p>` and `--org=<p>` forms; everything else passes through.
    #[test]
    fn strip_org_arg_matrix() {
        fn s(v: &[&str]) -> Vec<String> {
            v.iter().map(|x| x.to_string()).collect()
        }
        let cases: Vec<(&str, Vec<&str>, Vec<&str>, Option<&str>)> = vec![
            (
                "split form",
                vec!["core", "--org", "acme"],
                vec!["core"],
                Some("acme"),
            ),
            (
                "equals form",
                vec!["--org=acme", "core"],
                vec!["core"],
                Some("acme"),
            ),
            ("no org at all", vec!["core"], vec!["core"], None),
            (
                "dangling flag keeps rest",
                vec!["core", "--org"],
                vec!["core"],
                None,
            ),
        ];
        for (name, input, rest, org) in cases {
            let (got_rest, got_org) = strip_org_arg(&s(&input));
            assert_eq!(got_rest, s(&rest), "{name}");
            assert_eq!(got_org.as_deref(), org, "{name}");
        }
    }

    /// The harness component gets the flags it understands: the agent list
    /// and, if asked, the skills-only mode. Other components get nothing.
    #[test]
    fn harness_extra_matrix() {
        let cases: Vec<(bool, Option<&str>, Vec<&str>)> = vec![
            (false, None, vec![]),
            (false, Some("pi"), vec!["--agents", "pi"]),
            (false, Some("pi,zeroclaw"), vec!["--agents", "pi,zeroclaw"]),
            (true, None, vec!["--skills-only"]),
            (true, Some("pi"), vec!["--skills-only", "--agents", "pi"]),
        ];
        for (skills_only, agents, expected) in cases {
            let got = harness_extra(skills_only, agents);
            assert_eq!(got, expected, "{skills_only}/{agents:?}");
        }
    }
}
