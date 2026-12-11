//! prim check — la puerta determinista del repo (T1/T2).
//!
//! `prim check` corre los checks deterministas del repo (los mismos que
//! exige el AGENTS.md del repo) mas un puñado de reglas de politica
//! estaticas sobre los propios scripts del repo, y escribe un receipt
//! line-oriented JSON que un gate puede consumir. No pregunta a ningun
//! modelo: cada veredicto sale del exit code de un comando o de una regla
//! sobre el contenido de un archivo, asi que el mismo arbol siempre da el
//! mismo receipt.
//!
//! Decisiones de diseno (ver odd/tasks/prim-check.md):
//!
//!   - El gate es de solo lectura: nada de sudo, nada de host, nada de red.
//!     Solo corre los checks del propio repo.
//!   - Una herramienta ausente es `skip`, nunca `fail`: `shellcheck` que no
//!     esta instalado en una laptop no puede simular un fallo. En CI esta
//!     instalado, asi que CI sigue cortando.
//!   - `--strict` cierra esa puerta: con `--strict` un check omitido hace
//!     fallar el veredicto global (exit 1). Sin el, un omitido no es un
//!     fallo (para poder correr el gate en una laptop sin shellcheck). La
//!     entrada del receipt sigue siendo `skip`: el artifact muestra las
//!     dos cosas (la entrada omitida y el veredicto global en fallo).
//!   - El receipt es JSON line-oriented (una field por linea, strings
//!     entrecomillados), la convencion del repo (src/nix.rs, src/lifecycle.rs):
//!     prim lo lee sin parser. Que sea JSON valido lo verifica CI con el
//!     parser del sistema (`python3 -m json.tool`): el paquete root no suma
//!     dependencias.
//!   - `prim check` se niega a correr fuera del workspace root: nunca
//!     adivina un repo ni usa rutas fijas.
//!
//! Reglas de politica (T2): tres invariantes del host, cada una con id y
//! razon, evaluados sobre el contenido de los scripts del repo. Sus limites
//! (por linea, no son un parser de shell) estan fijados en un test: son el
//! alcance de la garantia, no bugs.
//!
//! Uso: `prim check [--out <path>] [--json] [--strict]`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Los scripts que CI pasa por shellcheck: la misma lista que usa hoy
/// `.github/workflows/validate.yml`. Una sola lista, dos lectores.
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

/// Comandos destructivos: borrar o renombrar (S6).
const DESTRUCTIVE: &[&str] = &["rm", "rmdir", "mv", "shred"];

/// Builtins del shell: un secreto pasado a uno de estos nunca llega a la
/// tabla de procesos (no se crea un proceso aparte), asi que argv queda
/// limpio (S5).
const SHELL_BUILTINS: &[&str] = &[
    "printf", "echo", "read", "test", "[", "]", "local", "export", "readonly", "return", "exit",
    "set", "unset", "shift", "trap", "eval", "true", "false", ":", "cd", "pwd", "wait", "break",
    "continue", "let", "getopts", "umask", "ulimit", "source", ".",
];

/// Palabras clave del shell: no son comandos, asi que el detector de
/// argumentos las salta.
const SHELL_KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "fi", "do", "done", "while", "until", "case", "esac", "in", "!",
    "time", "{", "}",
];

/// Variables que guardan el secreto SMB en los scripts del repo.
const SECRET_VARS: &[&str] = &["pw", "SMB_PW", "SMB_PASSWORD"];

/// Una entrada del receipt: un check (comando) o una regla (politica).
struct Entry {
    id: String,
    /// El comando ejecutado; en las reglas, el archivo inspeccionado.
    command: String,
    exit_code: Option<i32>,
    duration_ms: u128,
    verdict: &'static str,
    detail: String,
}

/// Una regla de politica: id, razon y el archivo del repo que inspecciona.
struct Rule {
    id: &'static str,
    reason: &'static str,
    target: &'static str,
    check: fn(&str) -> Option<String>,
}

/// Las tres reglas de politica del gate (T2). Tabla chica y legible: anadir
/// una regla es agregar una fila.
const RULES: &[Rule] = &[
    Rule {
        id: "work-dir-never-destroyed",
        reason: "`~/work` nunca se borra ni se renombra (S6)",
        target: "files/install.sh",
        check: rule_work_dir_never_destroyed,
    },
    Rule {
        id: "smb-secret-not-in-argv",
        reason: "el secreto SMB nunca viaja en argv (S5)",
        target: "files/install.sh",
        check: rule_smb_secret_not_in_argv,
    },
    Rule {
        id: "smb-secret-not-in-receipt",
        reason: "el secreto SMB nunca se escribe en un receipt (S5)",
        target: "files/install.sh",
        check: rule_smb_secret_not_in_receipt,
    },
];

/// Opciones de `prim check`.
pub struct Options {
    /// Donde escribir el receipt (None = stdout).
    pub out: Option<PathBuf>,
    /// Imprimir solo el receipt JSON (nada mas).
    pub json: bool,
    /// Un check omitido cuenta como fallo (gate estricto).
    pub strict: bool,
}

/// El uso del subcomando (tambien la ayuda de `prim check --help`).
pub fn usage() -> String {
    "uso: prim check [--out <path>] [--json] [--strict]\n\
     \n\
     prim check — la puerta determinista del repo (solo lectura).\n\
     \n\
     \x20 --out <path>  escribe el receipt en <path> (atomico: tmp + rename)\n\
     \x20 --json        imprime solo el receipt JSON (nada mas)\n\
     \x20 --strict      un check omitido (tool ausente) cuenta como fallo"
        .to_string()
}

/// `prim check [--out <path>] [--json] [--strict]`: corre los checks
/// deterministas, aplica las reglas de politica y escribe el receipt.
/// Devuelve false si algo fallo (o si no hay workspace root).
pub fn run(opts: &Options) -> bool {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Some(root) = find_workspace_root(&cwd) else {
        eprintln!("[prim] check: no se encontro el workspace root del repo prim.");
        eprintln!(
            "[prim] corre 'prim check' dentro del repo prim (el directorio con el Cargo.toml del workspace)."
        );
        return false;
    };

    let started_iso = epoch_to_iso(now_unix());
    let mut entries: Vec<Entry> = command_checks()
        .iter()
        .map(|spec| run_command_check(&root, spec))
        .collect();
    for rule in RULES {
        entries.push(run_rule_check(&root, rule));
    }

    let (verdict, detail) = global_verdict(&entries, opts.strict);
    let body = receipt_body(
        &root,
        &started_iso,
        &verdict,
        &detail,
        opts.strict,
        &entries,
    );

    if let Some(out) = &opts.out {
        if let Err(e) = write_receipt_in(out, &body) {
            eprintln!(
                "[prim] check: no se pudo escribir el receipt {}: {e}",
                out.display()
            );
            return false;
        }
        if !opts.json {
            println!("[prim] receipt: {}", out.display());
        }
    } else if opts.json {
        print!("{body}");
    }

    if !opts.json {
        print_report(&root, &entries, &verdict, opts.strict);
    }
    verdict == "pass"
}

/// El veredicto global y su motivo. Con `--strict` un check omitido
/// (tool ausente) cuenta como fallo: una puerta que certifica "pass" sin
/// haber corrido un check miente. La entrada del check sigue siendo
/// "skip" (el receipt muestra las dos cosas: la entrada omitida y el
/// veredicto global en fallo).
fn global_verdict(entries: &[Entry], strict: bool) -> (String, String) {
    let failures: Vec<&str> = entries
        .iter()
        .filter(|e| e.verdict == "fail")
        .map(|e| e.id.as_str())
        .collect();
    if !failures.is_empty() {
        return (
            "fail".to_string(),
            format!("checks en fallo: {}", failures.join(", ")),
        );
    }
    let skips: Vec<&str> = entries
        .iter()
        .filter(|e| e.verdict == "skip")
        .map(|e| e.id.as_str())
        .collect();
    if strict && !skips.is_empty() {
        return (
            "fail".to_string(),
            format!(
                "checks omitidos (--strict cuenta un omitido como fallo): {}",
                skips.join(", ")
            ),
        );
    }
    ("pass".to_string(), String::new())
}

/// Parsea los args de `prim check`: `--out <path>` (o `--out=<path>`),
/// `--json` y `--strict`. Cualquier otra cosa es un error de uso (None).
pub(crate) fn parse_args(args: &[String]) -> Option<Options> {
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

// --- workspace root ----------------------------------------------------------

/// El workspace root: el directorio mas cercano hacia arriba cuyo
/// `Cargo.toml` declara `[workspace]`. None = no estamos dentro del repo
/// (prim no adivina rutas ni repos).
fn find_workspace_root(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let manifest = d.join("Cargo.toml");
        if manifest.is_file() {
            if let Ok(text) = fs::read_to_string(&manifest) {
                if text.lines().any(|l| l.trim() == "[workspace]") {
                    return Some(d.to_path_buf());
                }
            }
        }
        dir = d.parent();
    }
    None
}

// --- checks ------------------------------------------------------------------

/// Un check de comando: id, programa y argumentos.
struct CommandSpec {
    id: &'static str,
    program: &'static str,
    args: Vec<String>,
}

/// Los cuatro checks deterministas del repo (los del AGENTS.md del repo).
fn command_checks() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "fmt",
            program: "cargo",
            args: vec!["fmt".into(), "--all".into(), "--check".into()],
        },
        CommandSpec {
            id: "clippy",
            program: "cargo",
            args: vec![
                "clippy".into(),
                "--workspace".into(),
                "--".into(),
                "-D".into(),
                "warnings".into(),
            ],
        },
        CommandSpec {
            id: "test",
            program: "cargo",
            args: vec!["test".into(), "--workspace".into()],
        },
        CommandSpec {
            id: "shellcheck",
            program: "shellcheck",
            args: SHELLCHECK_SCRIPTS.iter().map(|s| s.to_string()).collect(),
        },
    ]
}

/// Corre un check de comando desde el workspace root. Una herramienta
/// ausente es `skip` (con su razon), nunca `fail`: un tool que no esta
/// instalado no puede simular un fallo.
fn run_command_check(root: &Path, spec: &CommandSpec) -> Entry {
    let started = Instant::now();
    let command_line = format!("{} {}", spec.program, spec.args.join(" "));
    let out = Command::new(spec.program)
        .args(&spec.args)
        .current_dir(root)
        .output();
    let duration_ms = started.elapsed().as_millis();
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Entry {
            id: spec.id.into(),
            command: command_line,
            exit_code: None,
            duration_ms,
            verdict: "skip",
            detail: format!("{} no esta instalado en esta maquina", spec.program),
        },
        Err(e) => Entry {
            id: spec.id.into(),
            command: command_line,
            exit_code: None,
            duration_ms,
            verdict: "fail",
            detail: format!("no se pudo ejecutar {}: {e}", spec.program),
        },
        Ok(o) => {
            let code = o.status.code();
            if o.status.success() {
                Entry {
                    id: spec.id.into(),
                    command: command_line,
                    exit_code: code,
                    duration_ms,
                    verdict: "pass",
                    detail: String::new(),
                }
            } else {
                Entry {
                    id: spec.id.into(),
                    command: command_line,
                    exit_code: code,
                    duration_ms,
                    verdict: "fail",
                    detail: failure_detail(&o),
                }
            }
        }
    }
}

/// El motivo del fallo: las ultimas lineas utiles de stderr (o de stdout si
/// stderr vino vacio), en una sola linea para no romper el receipt.
fn failure_detail(out: &Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stderr).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&out.stdout).into_owned();
    }
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines.len().saturating_sub(8);
    lines[start..].join(" | ")
}

/// Aplica una regla de politica sobre el archivo que nombra. Un archivo
/// ilegible es un fallo de la regla (no se puede probar el invariante).
fn run_rule_check(root: &Path, rule: &Rule) -> Entry {
    let path = root.join(rule.target);
    let source = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            return Entry {
                id: format!("rule:{}", rule.id),
                command: rule.target.into(),
                exit_code: None,
                duration_ms: 0,
                verdict: "fail",
                detail: format!("no se pudo leer {}: {e}", rule.target),
            }
        }
    };
    match (rule.check)(&source) {
        None => Entry {
            id: format!("rule:{}", rule.id),
            command: rule.target.into(),
            exit_code: None,
            duration_ms: 0,
            verdict: "pass",
            detail: String::new(),
        },
        Some(detail) => Entry {
            id: format!("rule:{}", rule.id),
            command: rule.target.into(),
            exit_code: None,
            duration_ms: 0,
            verdict: "fail",
            detail: format!("{}: {detail}", rule.reason),
        },
    }
}

// --- reglas de politica ------------------------------------------------------

/// S6: `~/work` nunca se borra ni se renombra. Solo cuentan los comandos
/// destructivos cuyo objetivo menciona el work dir; `mkdir -p`, los
/// `find ... -exec chgrp/chmod` y los `chmod` sobre directorios son la
/// forma permitida.
fn rule_work_dir_never_destroyed(source: &str) -> Option<String> {
    for (n, line) in source.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mentions_work = t.contains("WORK_DIR") || t.contains("~/work");
        if !mentions_work {
            continue;
        }
        if let Some(cmd) = destructive_token(t) {
            return Some(format!("linea {}: '{cmd}' apunta a ~/work", n + 1));
        }
    }
    None
}

/// El comando destructivo de una linea, si hay: `rm`/`rmdir`/`mv`/`shred`
/// como palabra de comando, o el `-delete` de `find`.
fn destructive_token(line: &str) -> Option<String> {
    for cmd in split_commands(line) {
        for tok in tokenize(&cmd) {
            let bare = tok.trim_matches(|c: char| {
                !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '+' || c == '/')
            });
            if DESTRUCTIVE.contains(&bare) {
                return Some(bare.to_string());
            }
            if tok.contains("-delete") {
                return Some("-delete".to_string());
            }
        }
    }
    None
}

/// S5: el secreto SMB nunca llega como argumento de un comando. Un builtin
/// o una funcion del propio script no exponen argv (no hay proceso
/// aparte); un comando externo si. La forma permitida es el pipe:
/// `printf ... "$pw" | smbpasswd -a -s "$SMB_USER"` (la clave entra por
/// stdin, no por argv).
fn rule_smb_secret_not_in_argv(source: &str) -> Option<String> {
    let safe = safe_commands(source);
    for (n, line) in source.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        for cmd in split_commands(t) {
            let tokens = tokenize(&cmd);
            let Some((name, args)) = first_command(&tokens) else {
                continue;
            };
            if safe.iter().any(|s| s == &name) {
                continue;
            }
            if args.iter().any(|a| references_secret(a)) {
                return Some(format!(
                    "linea {}: el secreto SMB viaja como argumento de '{name}'",
                    n + 1
                ));
            }
        }
    }
    None
}

/// S5: el secreto SMB nunca se escribe en un receipt. Se miran dos cosas:
/// cualquier linea que nombre un receipt y un secreto a la vez, y el cuerpo
/// de la funcion que escribe el receipt.
fn rule_smb_secret_not_in_receipt(source: &str) -> Option<String> {
    for (n, line) in source.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mentions_receipt = t.to_lowercase().contains("receipt");
        if mentions_receipt && tokenize(t).iter().any(|a| references_secret(a)) {
            return Some(format!(
                "linea {}: el secreto SMB se escribe en un receipt",
                n + 1
            ));
        }
    }
    for func in script_functions(source) {
        if !func.name.contains("receipt") {
            continue;
        }
        for line in &func.body {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if tokenize(t).iter().any(|a| references_secret(a)) {
                return Some(format!(
                    "la funcion '{}' escribe el secreto SMB en el receipt",
                    func.name
                ));
            }
        }
    }
    None
}

/// Los comandos que no exponen argv: builtins del shell mas las funciones
/// definidas en el propio script (se ejecutan en el mismo proceso).
fn safe_commands(source: &str) -> Vec<String> {
    let mut names: Vec<String> = SHELL_BUILTINS.iter().map(|s| s.to_string()).collect();
    for func in script_functions(source) {
        names.push(func.name);
    }
    names
}

/// Una funcion de shell: nombre y lineas del cuerpo.
struct Function {
    name: String,
    body: Vec<String>,
}

/// Las funciones definidas en el script. Acepta las dos formas que usa el
/// shell: la llave en la misma linea (`name() {`) y la llave en la linea
/// siguiente (`name()` newline `{`). Sin esa segunda forma, el cuerpo de
/// una funcion asi escrita no se inspeccionaba y la regla del receipt
/// dejaba pasar un secreto.
fn script_functions(source: &str) -> Vec<Function> {
    let lines: Vec<&str> = source.lines().collect();
    let mut funcs: Vec<Function> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        i += 1;
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let Some(name) = function_name(t) else {
            continue;
        };
        let mut body: Vec<String> = Vec::new();
        if t.ends_with('}') {
            // Definicion de una sola linea: el cuerpo esta en la propia linea.
            body.push(line.to_string());
        } else {
            // La llave abre el cuerpo: puede estar en esta linea o en la
            // siguiente.
            let mut j = i;
            if !t.ends_with('{') {
                match lines.get(j) {
                    Some(next) if next.trim().starts_with('{') => j += 1,
                    _ => continue, // no es una declaracion de funcion legible
                }
            }
            while j < lines.len() {
                let l = lines[j];
                j += 1;
                if l.trim() == "}" {
                    break;
                }
                body.push(l.to_string());
            }
            i = j;
        }
        funcs.push(Function { name, body });
    }
    funcs
}

/// El nombre de una funcion de shell declarada en una linea (`name() {`,
/// o `name()` con la llave en la linea siguiente).
fn function_name(t: &str) -> Option<String> {
    let idx = t.find("()")?;
    let rest = t[idx + 2..].trim();
    if !(rest.is_empty() || rest.starts_with('{')) {
        return None;
    }
    let name = t[..idx].trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return None;
    }
    Some(name.to_string())
}

/// Divide una linea en comandos, cortando en los separadores que estan
/// fuera de comillas (`;`, `|`, `&&`, `||`).
fn split_commands(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    cur.push(c);
                }
                ';' => out.push(std::mem::take(&mut cur)),
                '|' => {
                    out.push(std::mem::take(&mut cur));
                    if chars.peek() == Some(&'|') {
                        chars.next();
                    }
                }
                '&' => {
                    out.push(std::mem::take(&mut cur));
                    if chars.peek() == Some(&'&') {
                        chars.next();
                    }
                }
                _ => cur.push(c),
            },
        }
    }
    out.push(cur);
    out.into_iter().filter(|s| !s.trim().is_empty()).collect()
}

/// Los tokens de un comando: palabras separadas por espacios, sin la
/// punctuacion de shell que las envuelve.
fn tokenize(cmd: &str) -> Vec<String> {
    cmd.split_whitespace()
        .map(|t| {
            t.trim_matches(|c: char| {
                c == '(' || c == ')' || c == '{' || c == '}' || c == ';' || c == '&' || c == '|'
            })
            .to_string()
        })
        .filter(|t| !t.is_empty())
        .collect()
}

/// El comando y sus argumentos en un fragmento: se saltan keywords,
/// asignaciones y redirecciones.
fn first_command(tokens: &[String]) -> Option<(String, Vec<String>)> {
    let mut name: Option<String> = None;
    let mut args: Vec<String> = Vec::new();
    for tok in tokens {
        if name.is_some() {
            args.push(tok.clone());
            continue;
        }
        if SHELL_KEYWORDS.contains(&tok.as_str()) {
            continue;
        }
        if tok.starts_with('>') || tok.starts_with('<') {
            continue;
        }
        if tok.contains('=') && !tok.starts_with('"') && !tok.starts_with('\'') {
            continue; // asignacion de variable
        }
        name = Some(tok.clone());
    }
    name.map(|n| (n, args))
}

/// True cuando el token referencia una variable de secreto (`$pw`,
/// `${pw}`, `$SMB_PASSWORD`, ...). Los sufijos (`$SMB_PASSWORD_SET`) no
/// cuentan: no son el secreto.
fn references_secret(token: &str) -> bool {
    let t = token.trim_matches(|c: char| c == '"' || c == '\'' || c == '(' || c == ')');
    for name in SECRET_VARS {
        for pattern in [format!("${{{name}}}"), format!("${name}")] {
            if let Some(pos) = t.find(&pattern) {
                let after = &t[pos + pattern.len()..];
                let boundary = after
                    .chars()
                    .next()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                if boundary {
                    return true;
                }
            }
        }
    }
    false
}

// --- receipt -----------------------------------------------------------------

/// El receipt: JSON line-oriented (una field por linea, strings
/// entrecomillados), la convencion del repo (src/nix.rs, src/lifecycle.rs).
fn receipt_body(
    root: &Path,
    started_iso: &str,
    verdict: &str,
    detail: &str,
    strict: bool,
    entries: &[Entry],
) -> String {
    let mut s = String::from("{\n");
    s.push_str("\"component\": \"check\",\n");
    s.push_str("\"schema\": 1,\n");
    s.push_str(&format!(
        "\"started_at_iso\": \"{}\",\n",
        json_escape(started_iso)
    ));
    s.push_str(&format!(
        "\"repo_root\": \"{}\",\n",
        json_escape(&root.display().to_string())
    ));
    s.push_str(&format!("\"verdict\": \"{verdict}\",\n"));
    s.push_str(&format!("\"strict\": {strict},\n"));
    s.push_str(&format!("\"detail\": \"{}\",\n", json_escape(detail)));
    s.push_str("\"checks\": [\n");
    for (i, e) in entries.iter().enumerate() {
        let exit = e
            .exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "null".to_string());
        s.push_str(&format!(
            "{{\"id\": \"{}\", \"command\": \"{}\", \"exit_code\": {exit}, \"duration_ms\": {}, \"verdict\": \"{}\", \"detail\": \"{}\"}}",
            json_escape(&e.id),
            json_escape(&e.command),
            e.duration_ms,
            e.verdict,
            json_escape(&e.detail)
        ));
        if i + 1 < entries.len() {
            s.push(',');
        }
        s.push('\n');
    }
    s.push_str("]\n}\n");
    s
}

/// Escribe el receipt en disco de forma atomica (tmp + rename en el mismo
/// directorio), como `write_receipt_in` de src/nix.rs.
fn write_receipt_in(path: &Path, body: &str) -> std::io::Result<()> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(d) = dir {
        fs::create_dir_all(d)?;
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "check-receipt.json".to_string());
    let tmp = match dir {
        Some(d) => d.join(format!(".{file_name}.tmp")),
        None => PathBuf::from(format!(".{file_name}.tmp")),
    };
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)
}

/// Escapa un valor para dejarlo en una linea JSON entrecomillada.
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// El reporte legible (voz del repo): una linea por check y el veredicto.
fn print_report(root: &Path, entries: &[Entry], verdict: &str, strict: bool) {
    println!("[prim] check — puerta determinista del repo (solo lectura).");
    println!("[prim]   repo: {}", root.display());
    for e in entries {
        let label = match e.id.strip_prefix("rule:") {
            Some(rule) => format!("regla {rule}"),
            None => e.id.clone(),
        };
        match e.verdict {
            "pass" => println!("[prim]   {label}: ok ({} ms)", e.duration_ms),
            "skip" => {
                if strict {
                    println!(
                        "[prim]   {label}: omitido — {} (con --strict un omitido cuenta como fallo)",
                        e.detail
                    );
                } else {
                    println!("[prim]   {label}: omitido — {}", e.detail);
                }
            }
            _ => println!("[prim]   {label}: FALLO — {}", e.detail),
        }
    }
    let pass = entries.iter().filter(|e| e.verdict == "pass").count();
    let fail = entries.iter().filter(|e| e.verdict == "fail").count();
    let skip = entries.iter().filter(|e| e.verdict == "skip").count();
    println!("[prim] verdict: {verdict} ({pass} ok, {fail} fallos, {skip} omitidos).");
}

// --- tiempo ------------------------------------------------------------------

/// Segundos unix de ahora.
fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Epoch -> "YYYY-MM-DDTHH:MM:SSZ" (UTC), sin crates: civil-from-days.
fn epoch_to_iso(unix: u64) -> String {
    let (y, m, d) = civil_from_days((unix / 86_400) as i64);
    let t = unix % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        t / 3600,
        (t % 3600) / 60,
        t % 60
    )
}

/// Dias desde 1970-01-01 -> (anio, mes, dia) (proleptic gregorian).
fn civil_from_days(z: i64) -> (i64, u64, u64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// --- tests -------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// El archivo del repo que las reglas inspeccionan (el repo real, no una
    /// copia: la regla existe para el codigo que vive en el arbol).
    fn repo_source() -> String {
        let root = find_workspace_root(&std::env::current_dir().expect("cwd"))
            .or_else(|| find_workspace_root(Path::new(env!("CARGO_MANIFEST_DIR"))))
            .expect("workspace root del repo prim");
        fs::read_to_string(root.join("files/install.sh")).expect("files/install.sh")
    }

    /// Workspace root: se sube hasta el Cargo.toml con `[workspace]`; un
    /// directorio sin repo no inventa uno.
    #[test]
    fn workspace_root_found_by_walking_up() {
        let root = find_workspace_root(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("root");
        assert!(root.join("Cargo.toml").is_file());
        assert!(fs::read_to_string(root.join("Cargo.toml"))
            .unwrap()
            .contains("[workspace]"));
        // Desde un subdirectorio del repo se llega al mismo root.
        let sub = root.join("files");
        assert_eq!(find_workspace_root(&sub).as_deref(), Some(root.as_path()));
        // Fuera del repo no hay root: prim no adivina.
        let outside = std::env::temp_dir();
        assert_eq!(find_workspace_root(&outside), None);
    }

    /// Parseo de args: `--out <path>`, `--out=<path>`, `--json`, `--strict` y
    /// el error de uso para cualquier otra cosa.
    #[test]
    fn parse_args_matrix() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let plain = parse_args(&args(&[])).expect("sin args");
        assert!(plain.out.is_none());
        assert!(!plain.json);
        assert!(!plain.strict);

        let with_out = parse_args(&args(&["--out", "check-receipt.json"])).expect("out");
        assert_eq!(
            with_out.out.as_deref(),
            Some(Path::new("check-receipt.json"))
        );

        let with_eq = parse_args(&args(&["--out=check-receipt.json", "--json"])).expect("out=");
        assert_eq!(
            with_eq.out.as_deref(),
            Some(Path::new("check-receipt.json"))
        );
        assert!(with_eq.json);

        let strict = parse_args(&args(&["--strict", "--json"])).expect("strict");
        assert!(strict.strict);
        assert!(strict.json);

        assert!(
            parse_args(&args(&["--json", "--out"])).is_none(),
            "out sin valor"
        );
        assert!(
            parse_args(&args(&["--verbose"])).is_none(),
            "flag desconocida"
        );
        assert!(
            parse_args(&args(&["check-receipt.json"])).is_none(),
            "suelto"
        );
    }

    /// S6: el `files/install.sh` del repo pasa la regla — nada borra ni
    /// renombra `~/work` (solo cambia permisos de directorios).
    #[test]
    fn rule_work_dir_current_repo_passes() {
        assert_eq!(rule_work_dir_never_destroyed(&repo_source()), None);
    }

    /// S6: un snippet que borra bajo `$WORK_DIR` se rechaza; las formas
    /// permitidas (mkdir, find -exec chgrp/chmod) se aceptan.
    #[test]
    fn rule_work_dir_rejects_destruction() {
        let violating = [
            "sudo rm -rf \"$WORK_DIR/old\"",
            "rm -rf ~/work/tmp",
            "mv \"$WORK_DIR\" \"$WORK_DIR.bak\"",
            "find \"$WORK_DIR\" -type f -delete",
            "sudo shred \"$WORK_DIR/secret\"",
        ];
        for snippet in violating {
            assert!(
                rule_work_dir_never_destroyed(snippet).is_some(),
                "debio rechazar: {snippet}"
            );
        }
        let allowed = [
            "mkdir -p \"$WORK_DIR\"",
            "sudo find \"$WORK_DIR\" -type d -exec chgrp \"$GROUP\" {} +",
            "sudo find \"$WORK_DIR\" -type d -exec chmod g+rwxs {} +",
            "# nunca se borra nada de $WORK_DIR",
            "sudo rm -f \"$CRED_FILE\"",
        ];
        for snippet in allowed {
            assert_eq!(
                rule_work_dir_never_destroyed(snippet),
                None,
                "debio aceptar: {snippet}"
            );
        }
    }

    /// S5: el `files/install.sh` del repo pasa la regla — la clave SMB
    /// entra por stdin (`smbpasswd -a -s`), nunca por argv.
    #[test]
    fn rule_smb_argv_current_repo_passes() {
        assert_eq!(rule_smb_secret_not_in_argv(&repo_source()), None);
    }

    /// S5: pasar la clave como argumento se rechaza; el pipe por stdin y
    /// los builtins se aceptan.
    #[test]
    fn rule_smb_argv_rejects_secret_as_argument() {
        let violating = [
            "sudo smbpasswd -a \"$pw\"",
            "smbpasswd -a -s \"$pw\"",
            "sudo passwd \"$pw\"",
        ];
        for snippet in violating {
            assert!(
                rule_smb_secret_not_in_argv(snippet).is_some(),
                "debio rechazar: {snippet}"
            );
        }
        let allowed = [
            "printf '%s\\n%s\\n' \"$pw\" \"$pw\" | sudo smbpasswd -a -s \"$SMB_USER\"",
            "sudo smbpasswd -a -s \"$SMB_USER\"",
            "printf '%s\\n' \"$pw\" > \"$CRED_FILE\"",
            "printf '%s\\n' \"${SMB_PASSWORD_SET:-false}\"",
        ];
        for snippet in allowed {
            assert_eq!(
                rule_smb_secret_not_in_argv(snippet),
                None,
                "debio aceptar: {snippet}"
            );
        }
    }

    /// S5: el `files/install.sh` del repo pasa la regla — el receipt lleva
    /// si la clave existe, nunca la clave.
    #[test]
    fn rule_smb_receipt_current_repo_passes() {
        assert_eq!(rule_smb_secret_not_in_receipt(&repo_source()), None);
    }

    /// S5: escribir la clave en el receipt se rechaza (linea directa y
    /// cuerpo de la funcion que escribe el receipt).
    #[test]
    fn rule_smb_receipt_rejects_secret_in_receipt() {
        let violating = [
            "printf '\"smb_password\": \"%s\"\\n' \"$pw\" > \"$RECEIPT\"",
            "printf '\"pw\": \"%s\"\\n' \"$pw\" >> \"$RECEIPT\"",
            "write_receipt() {\n    printf '\"pw\": \"%s\"\\n' \"$pw\"\n    printf 'x' > \"$RECEIPT\"\n}",
        ];
        for snippet in violating {
            assert!(
                rule_smb_secret_not_in_receipt(snippet).is_some(),
                "debio rechazar: {snippet}"
            );
        }
        let allowed = [
            "printf '\"smb_password_set\": \"%s\"\\n' \"${SMB_PASSWORD_SET:-false}\" > \"$RECEIPT\"",
            "RECEIPT=\"${HOME}/.local/share/prim/files.receipt.json\"",
        ];
        for snippet in allowed {
            assert_eq!(
                rule_smb_secret_not_in_receipt(snippet),
                None,
                "debio aceptar: {snippet}"
            );
        }
    }

    /// Correccion 3: una funcion con la llave en la linea siguiente tambien
    /// se identifica y su cuerpo se inspecciona (antes la regla del receipt
    /// la dejaba pasar). La forma de una linea sigue detectandose.
    #[test]
    fn rule_smb_receipt_detects_brace_on_next_line() {
        let brace_next_line = "write_receipt()\n{\n    printf '\"pw\": \"%s\"\\n' \"$pw\"\n    printf 'x' > \"$RECEIPT\"\n}\n";
        assert!(
            rule_smb_secret_not_in_receipt(brace_next_line).is_some(),
            "la llave en la linea siguiente debe detectarse"
        );
        let same_line = "write_receipt() {\n    printf '\"pw\": \"%s\"\\n' \"$pw\"\n    printf 'x' > \"$RECEIPT\"\n}\n";
        assert!(
            rule_smb_secret_not_in_receipt(same_line).is_some(),
            "la llave en la misma linea debe detectarse"
        );
    }

    /// Limites documentados de las reglas (L7), fijados en codigo: son
    /// line-based y shell-aware, no un parser de shell. Estos casos NO se
    /// detectan; el test falla si ese comportamiento cambia (para que nadie
    /// lea el codigo creyendo que la garantia es mas fuerte de lo que es).
    #[test]
    fn documented_limits_are_not_detected() {
        // 1. comando destructivo partido con continuacion de linea.
        let continuation = "rm \\\n    -rf \"$WORK_DIR/old\"";
        assert_eq!(
            rule_work_dir_never_destroyed(continuation),
            None,
            "una continuacion de linea queda fuera del alcance"
        );
        // 2. secreto pasado dentro de un heredoc hacia un receipt.
        let heredoc = "cat > \"$RECEIPT\" <<EOF\n\"pw\": \"$pw\"\nEOF";
        assert_eq!(
            rule_smb_secret_not_in_receipt(heredoc),
            None,
            "un heredoc queda fuera del alcance"
        );
        // 3. builtins: argv-seguros por diseno (no forkean).
        assert_eq!(
            rule_smb_secret_not_in_argv("echo \"$pw\""),
            None,
            "echo es un builtin: argv-seguro por diseno"
        );
        assert_eq!(
            rule_smb_secret_not_in_argv("printf '%s' \"$pw\""),
            None,
            "printf es un builtin: argv-seguro por diseno"
        );
    }

    /// `--strict`: un check omitido (tool ausente) hace fallar el veredicto
    /// global, pero su entrada sigue siendo "skip" (el receipt muestra las
    /// dos cosas).
    #[test]
    fn strict_turns_skip_into_failure() {
        let entries = vec![
            Entry {
                id: "fmt".into(),
                command: "cargo fmt --all --check".into(),
                exit_code: Some(0),
                duration_ms: 1,
                verdict: "pass",
                detail: String::new(),
            },
            Entry {
                id: "shellcheck".into(),
                command: "shellcheck".into(),
                exit_code: None,
                duration_ms: 0,
                verdict: "skip",
                detail: "shellcheck no esta instalado en esta maquina".into(),
            },
        ];
        let (verdict, detail) = global_verdict(&entries, false);
        assert_eq!(verdict, "pass", "sin --strict un omitido no es fallo");
        assert_eq!(detail, "");

        let (verdict, detail) = global_verdict(&entries, true);
        assert_eq!(verdict, "fail", "con --strict un omitido es fallo");
        assert!(
            detail.contains("shellcheck"),
            "el motivo nombra el check omitido: {detail}"
        );
        assert_eq!(entries[1].verdict, "skip", "la entrada sigue siendo skip");

        // Un fallo real manda igual (strict o no).
        let mut failed = entries;
        failed[0].verdict = "fail";
        assert_eq!(global_verdict(&failed, false).0, "fail");
        assert_eq!(global_verdict(&failed, true).0, "fail");
    }

    /// El receipt: una field por linea, quoted strings, y las fields que
    /// el gate lee con `lifecycle::json_field`.
    #[test]
    fn receipt_body_shape() {
        let entries = vec![
            Entry {
                id: "fmt".into(),
                command: "cargo fmt --all --check".into(),
                exit_code: Some(0),
                duration_ms: 12,
                verdict: "pass",
                detail: String::new(),
            },
            Entry {
                id: "rule:shellcheck".into(),
                command: "shellcheck".into(),
                exit_code: None,
                duration_ms: 0,
                verdict: "skip",
                detail: "shellcheck no esta instalado en esta maquina".into(),
            },
        ];
        let body = receipt_body(
            Path::new("/tmp/prim"),
            "2026-12-05T10:00:00Z",
            "pass",
            "",
            false,
            &entries,
        );
        assert!(body.starts_with("{\n"), "abre la llave: {body}");
        assert!(body.ends_with("]\n}\n"), "cierra la llave: {body}");
        assert!(body.contains("\"component\": \"check\","));
        assert!(body.contains("\"verdict\": \"pass\","));
        assert!(body.contains("\"strict\": false,"));
        assert!(body.contains("\"exit_code\": 0,"));
        assert!(body.contains("\"exit_code\": null,"));
        // Cada entrada de check va en una sola linea.
        let check_lines = body.lines().filter(|l| l.contains("\"id\":")).count();
        assert_eq!(check_lines, 2, "una linea por check: {body}");
        // El scanner del repo lo lee sin parser.
        assert_eq!(
            crate::lifecycle::json_field(&body, "component").as_deref(),
            Some("check")
        );
        assert_eq!(
            crate::lifecycle::json_field(&body, "verdict").as_deref(),
            Some("pass")
        );
    }

    /// Escritura atomica del receipt: tmp + rename en el mismo directorio.
    #[test]
    fn receipt_written_atomically() {
        let dir = std::env::temp_dir().join("prim-check-receipt-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("check-receipt.json");
        write_receipt_in(&path, "{\n\"component\": \"check\"\n}\n").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"component\": \"check\""));
        let leftovers: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "tmp renombrado: {leftovers:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Epoch -> ISO: instants conocidos (epoch, bisiesto, fin de anio).
    #[test]
    fn epoch_to_iso_known_dates() {
        let cases = [
            (0u64, "1970-01-01T00:00:00Z"),
            (951_782_400u64, "2000-02-29T00:00:00Z"),
            (1_735_689_599u64, "2024-12-31T23:59:59Z"),
            (1_735_689_600u64, "2025-01-01T00:00:00Z"),
        ];
        for (unix, iso) in cases {
            assert_eq!(epoch_to_iso(unix), iso, "unix={unix}");
        }
    }
}
