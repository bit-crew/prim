//! prim check — la puerta determinista del repo.
//!
//! Corre linters segun el lenguaje detectado (Cargo.toml = Rust, go.mod = Go,
//! pyproject.toml = Python), shellcheck sobre scripts y reglas estaticas propias.
//! Escribe un receipt line-oriented JSON.
//!
//! Un tool ausente es `skip`, no `fail`. Con `--strict` un skip falla el gate.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const SHELLCHECK_SCRIPTS: &[&str] = &[
    "install.sh",
    "harness/install.sh",
    "files/install.sh",
    "files/sync-work.sh",
    "rig/vps/harden-vps.sh",
    "rig/vps/prim-inbox-cleanup",
    "rig/vps/prim-view",
    "rig/client/img-grab",
    "rig/client/install-img-grab.sh",
    "rig/client/install-herramientas.sh",
];

pub struct Options {
    pub out: Option<PathBuf>,
    pub json: bool,
    pub strict: bool,
}

struct Entry {
    id: String,
    command: String,
    exit_code: Option<i32>,
    duration_ms: u128,
    verdict: &'static str,
    detail: String,
}

pub fn usage() -> String {
    "uso: prim check [--out <path>] [--json] [--strict]\n\
     \n\
     prim check — la puerta determinista del repo.\n\
     \n\
     \x20 --out <path>  escribe el receipt en <path> (atomico: tmp + rename)\n\
     \x20 --json        imprime solo el receipt JSON\n\
     \x20 --strict      un check omitido (tool ausente) cuenta como fallo"
        .to_string()
}

pub fn parse_args(args: &[String]) -> Option<Options> {
    let mut out = None;
    let mut json = false;
    let mut strict = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i)?));
            }
            a if a.starts_with("--out=") => out = Some(PathBuf::from(&a["--out=".len()..])),
            _ => return None,
        }
        i += 1;
    }
    Some(Options { out, json, strict })
}

pub fn run(opts: &Options) -> bool {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Some(root) = find_repo_root(&cwd) else {
        eprintln!("[prim] check: no se encontro raiz de proyecto.");
        return false;
    };

    let started_iso = now_iso();
    let mut entries = Vec::new();

    // Deteccion de Lenguajes
    let has_rust = root.join("Cargo.toml").is_file();
    let has_go = root.join("go.mod").is_file();
    let has_python =
        root.join("pyproject.toml").is_file() || root.join("requirements.txt").is_file();

    if has_rust {
        entries.push(cmd_check(
            &root,
            "fmt",
            "cargo",
            &["fmt", "--all", "--check"],
        ));
        entries.push(cmd_check(
            &root,
            "clippy",
            "cargo",
            &["clippy", "--workspace", "--", "-D", "warnings"],
        ));
        entries.push(cmd_check(&root, "test", "cargo", &["test", "--workspace"]));
    }
    if has_go {
        entries.push(cmd_check(&root, "go-fmt", "go", &["fmt", "./..."]));
        entries.push(cmd_check(&root, "go-vet", "go", &["vet", "./..."]));
        entries.push(cmd_check(&root, "go-test", "go", &["test", "./..."]));
    }
    if has_python {
        entries.push(cmd_check(
            &root,
            "ruff-format",
            "ruff",
            &["format", "--check", "."],
        ));
        entries.push(cmd_check(&root, "ruff-check", "ruff", &["check", "."]));
        entries.push(cmd_check(&root, "pytest", "pytest", &[]));
    }

    // Shellcheck comun
    entries.push(cmd_check(
        &root,
        "shellcheck",
        "shellcheck",
        SHELLCHECK_SCRIPTS,
    ));

    // Reglas Estaticas (Files component de prim)
    let f_install = fs::read_to_string(root.join("files/install.sh"));
    entries.push(rule_check(
        "work-dir-never-destroyed",
        &f_install,
        "files/install.sh",
        "`~/work` nunca se borra ni se renombra (S6)",
        rule_work_dir,
    ));
    entries.push(rule_check(
        "smb-secret-not-in-argv",
        &f_install,
        "files/install.sh",
        "el secreto SMB nunca viaja en argv (S5)",
        rule_argv,
    ));
    entries.push(rule_check(
        "smb-secret-not-in-receipt",
        &f_install,
        "files/install.sh",
        "el secreto SMB nunca se escribe en un receipt (S5)",
        rule_receipt,
    ));

    // Veredicto Global
    let mut failed = Vec::new();
    let mut skipped = Vec::new();
    for e in &entries {
        if e.verdict == "fail" {
            failed.push(e.id.as_str());
        }
        if e.verdict == "skip" {
            skipped.push(e.id.as_str());
        }
    }

    let (verdict, detail) = if !failed.is_empty() {
        ("fail", format!("checks en fallo: {}", failed.join(", ")))
    } else if opts.strict && !skipped.is_empty() {
        (
            "fail",
            format!(
                "checks omitidos (--strict cuenta un omitido como fallo): {}",
                skipped.join(", ")
            ),
        )
    } else {
        ("pass", String::new())
    };

    let body = receipt_body(&root, &started_iso, verdict, &detail, opts.strict, &entries);

    if let Some(out) = &opts.out {
        if let Err(e) = write_receipt_in(out, &body) {
            eprintln!("[prim] check: fallo escritura del receipt: {e}");
            return false;
        }
        if !opts.json {
            println!("[prim] receipt: {}", out.display());
        }
    } else if opts.json {
        print!("{body}");
    }

    if !opts.json {
        print_report(&root, &entries, verdict);
    }
    verdict == "pass"
}

// --- Helpers Planos ---

fn find_repo_root(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if d.join("Cargo.toml").is_file() || d.join("go.mod").is_file() || d.join(".git").is_dir() {
            return Some(d.to_path_buf());
        }
        dir = d.parent();
    }
    None
}

fn cmd_check(root: &Path, id: &str, program: &str, args: &[&str]) -> Entry {
    let start = Instant::now();
    let command_line = format!("{} {}", program, args.join(" "));
    let out = Command::new(program).args(args).current_dir(root).output();
    let duration_ms = start.elapsed().as_millis();
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Entry {
            id: id.into(),
            command: command_line,
            exit_code: None,
            duration_ms,
            verdict: "skip",
            detail: format!("{program} no esta instalado"),
        },
        Err(e) => Entry {
            id: id.into(),
            command: command_line,
            exit_code: None,
            duration_ms,
            verdict: "fail",
            detail: format!("error al ejecutar: {e}"),
        },
        Ok(o) => {
            let code = o.status.code();
            let verdict = if o.status.success() { "pass" } else { "fail" };
            let detail = if o.status.success() {
                String::new()
            } else {
                let txt = String::from_utf8_lossy(if o.stderr.is_empty() {
                    &o.stdout
                } else {
                    &o.stderr
                });
                let lines: Vec<_> = txt
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                let split = lines.len().saturating_sub(8);
                lines[split..].join(" | ")
            };
            Entry {
                id: id.into(),
                command: command_line,
                exit_code: code,
                duration_ms,
                verdict,
                detail,
            }
        }
    }
}

fn rule_check(
    id: &str,
    source: &std::io::Result<String>,
    target: &str,
    reason: &str,
    check_fn: fn(&str) -> Option<String>,
) -> Entry {
    let s = match source {
        Ok(t) => t,
        Err(e) => {
            return Entry {
                id: format!("rule:{id}"),
                command: target.into(),
                exit_code: None,
                duration_ms: 0,
                verdict: "fail",
                detail: format!("no se pudo leer {target}: {e}"),
            }
        }
    };
    match check_fn(s) {
        None => Entry {
            id: format!("rule:{id}"),
            command: target.into(),
            exit_code: None,
            duration_ms: 0,
            verdict: "pass",
            detail: String::new(),
        },
        Some(detail) => Entry {
            id: format!("rule:{id}"),
            command: target.into(),
            exit_code: None,
            duration_ms: 0,
            verdict: "fail",
            detail: format!("{reason}: {detail}"),
        },
    }
}

// Reglas por linea sin parser
fn rule_work_dir(source: &str) -> Option<String> {
    for (n, line) in source.lines().enumerate() {
        if line.trim().starts_with('#') {
            continue;
        }
        if line.contains("WORK_DIR") || line.contains("~/work") {
            for bad in ["rm ", "rmdir ", "mv ", "shred ", "-delete"] {
                if line.contains(bad) {
                    return Some(format!("linea {}: contiene '{bad}' hacia work", n + 1));
                }
            }
        }
    }
    None
}

fn rule_argv(source: &str) -> Option<String> {
    for (n, line) in source.lines().enumerate() {
        if line.trim().starts_with('#') || line.contains("printf") || line.contains("echo") {
            continue;
        }
        for sec in ["$pw", "${pw}", "$SMB_PW", "$SMB_PASSWORD"] {
            if line.contains(sec) && !line.contains(&format!("{}_SET", sec)) {
                return Some(format!("linea {}: pasa {sec} por argv", n + 1));
            }
        }
    }
    None
}

fn rule_receipt(source: &str) -> Option<String> {
    let mut in_receipt_fn = false;
    for (n, line) in source.lines().enumerate() {
        if line.trim().starts_with('#') {
            continue;
        }
        if line.contains("receipt()") {
            in_receipt_fn = true;
        }
        if in_receipt_fn && line.contains('}') {
            in_receipt_fn = false;
        }

        if (line.to_lowercase().contains("receipt") || in_receipt_fn)
            && (line.contains("$pw") || line.contains("${pw}"))
        {
            return Some(format!("linea {}: escribe el secreto en receipt", n + 1));
        }
    }
    None
}

// Receipt & Time
fn receipt_body(
    root: &Path,
    started: &str,
    verdict: &str,
    detail: &str,
    strict: bool,
    entries: &[Entry],
) -> String {
    let mut s = String::from("{\n");
    s.push_str("\"component\": \"check\",\n\"schema\": 1,\n");
    s.push_str(&format!("\"started_at_iso\": \"{started}\",\n"));
    s.push_str(&format!(
        "\"repo_root\": \"{}\",\n",
        json_escape(&root.display().to_string())
    ));
    s.push_str(&format!(
        "\"verdict\": \"{verdict}\",\n\"strict\": {strict},\n"
    ));
    s.push_str(&format!("\"detail\": \"{}\",\n", json_escape(detail)));
    s.push_str("\"checks\": [\n");
    for (i, e) in entries.iter().enumerate() {
        let exit = e
            .exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "null".into());
        s.push_str(&format!(
            "{{\"id\": \"{}\", \"command\": \"{}\", \"exit_code\": {exit}, \"duration_ms\": {}, \"verdict\": \"{}\", \"detail\": \"{}\"}}",
            json_escape(&e.id), json_escape(&e.command), e.duration_ms, e.verdict, json_escape(&e.detail)
        ));
        if i + 1 < entries.len() {
            s.push(',');
        }
        s.push('\n');
    }
    s.push_str("]\n}\n");
    s
}

fn write_receipt_in(path: &Path, body: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

fn now_iso() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .ok();
    out.and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
}

fn print_report(root: &Path, entries: &[Entry], verdict: &str) {
    println!("[prim] check — puerta determinista del repo.");
    println!("[prim]   repo: {}", root.display());
    let mut ok = 0;
    let mut fail = 0;
    let mut skip = 0;
    for e in entries {
        let label = e.id.strip_prefix("rule:").unwrap_or(&e.id);
        match e.verdict {
            "pass" => {
                println!("[prim]   {label}: ok ({} ms)", e.duration_ms);
                ok += 1;
            }
            "skip" => {
                println!("[prim]   {label}: omitido — {}", e.detail);
                skip += 1;
            }
            _ => {
                println!("[prim]   {label}: FALLO — {}", e.detail);
                fail += 1;
            }
        }
    }
    println!("[prim] verdict: {verdict} ({ok} ok, {fail} fallos, {skip} omitidos).");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_flags() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(parse_args(&a(&["--strict", "--json"])).unwrap().strict);
        assert_eq!(
            parse_args(&a(&["--out=foo.json"])).unwrap().out.unwrap(),
            Path::new("foo.json")
        );
    }

    #[test]
    fn simple_rule_detection() {
        assert!(rule_work_dir("rm -rf $WORK_DIR").is_some());
        assert!(rule_work_dir("mkdir -p $WORK_DIR").is_none());
        assert!(rule_argv("smbpasswd -a $pw").is_some());
        assert!(rule_argv("echo $pw").is_none());
        assert!(rule_receipt("receipt() { echo $pw }").is_some());
    }
}
