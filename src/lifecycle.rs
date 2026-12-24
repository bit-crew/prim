//! prim lifecycle — install/update/uninstall/status across components.
//!
//! prim owns its binary: the root install.sh copies it to ~/.local/bin/prim
//! and `prim update` self-updates it from the repo's `latest` release before
//! updating components. Since P3 rig updates/uninstalls over Nix
//! (nix::activate/deactivate, prim-owned receipt); harness keeps its
//! install.sh forwarding. A component counts as installed when a receipt
//! exists (~/.local/share/prim/<key>.receipt.json — for rig, written by prim
//! itself) or, for machines set up before receipts, a legacy marker
//! (~/.local/share/chezmoi for rig, ~/.agents/skills for harness).
//!
//! Uninstall is receipt-driven by design: without a receipt prim cannot know
//! what an installer touched, so it refuses and points the user at
//! `prim update`, which makes the installer regenerate the receipt. Uninstall
//! never touches user data — each component's own script owns that contract.
//!
//! Subcommands:
//!   prim update               self-update + forward "update" to components
//!   prim uninstall [keys...]  forward "uninstall" to the named components
//!   prim status               prim version + per-receipt summary

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{nix, run_component, select_from, Component, COMPONENTS};

/// Base URL of the prim "latest" release assets (self-update source).
const RELEASE_BASE: &str = "https://github.com/bit-crew/prim/releases/download/latest";

// --- receipts ----------------------------------------------------------------

/// Receipts live at ~/.local/share/prim/<key>.receipt.json (one per component).
pub fn receipts_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".local/share/prim"))
}

/// True when <key>.receipt.json exists in the receipts dir.
fn has_receipt(key: &str) -> bool {
    receipts_dir()
        .map(|d| d.join(format!("{key}.receipt.json")).is_file())
        .unwrap_or(false)
}

/// Components present on this machine: receipt file first, legacy marker
/// (~/.local/share/chezmoi for rig, ~/.agents/skills for harness) as fallback
/// for installs that predate receipts.
pub fn installed_components() -> Vec<Component> {
    let Some(home) = dirs::home_dir() else {
        return vec![];
    };
    COMPONENTS
        .iter()
        .copied()
        .filter(|c| {
            has_receipt(c.key)
                || match c.key {
                    "rig" => home.join(".local/share/chezmoi").exists(),
                    "harness" => home.join(".agents/skills").exists(),
                    _ => false,
                }
        })
        .collect()
}

// --- update ------------------------------------------------------------------

/// `prim update`: self-update prim, then update every installed component
/// (rig: re-activate over Nix — the github ref re-evaluates to latest main,
/// lock pinning lives in the repo per S4; others: forward "update").
/// Actions touch only components present on the machine.
pub fn update() {
    self_update();
    let installed = installed_components();
    if installed.is_empty() {
        println!("[prim] no hay componentes instalados; nada que actualizar.");
        return;
    }
    let mut failures = 0;
    for comp in &installed {
        if comp.key == "rig" {
            println!("[prim] actualizando rig (nix)...");
            let profile = nix::resolve_profile(None);
            if !nix::activate(&profile) || nix::write_receipt(&profile).is_err() {
                eprintln!("[prim] fallo actualizando rig (continuo).");
                failures += 1;
            }
            continue;
        }
        let Some(path) = comp.install_path else {
            if comp.native {
                // core: the update is the installer again (it is idempotent).
                println!("[prim] actualizando core...");
                match instalar_core(org_del_receipt().as_deref()) {
                    Ok(()) => {}
                    Err(ErrorCore::Uso(mensaje)) => {
                        eprintln!("[prim] {mensaje}");
                        failures += 1;
                    }
                    Err(ErrorCore::Fallo(mensaje)) => {
                        eprintln!("error: {mensaje}");
                        failures += 1;
                    }
                }
                continue;
            }
            eprintln!("[prim] {} aun no es instalable; se omite.", comp.key);
            failures += 1;
            continue;
        };
        println!("[prim] actualizando {}...", comp.key);
        if !run_component(path, &["update"]) {
            eprintln!("[prim] fallo actualizando {} (continuo).", comp.key);
            failures += 1;
        }
    }
    if failures > 0 {
        std::process::exit(1);
    }
    println!("[prim] listo.");
}

/// Self-update ~/.local/bin/prim from the repo's `latest` release: download,
/// verify sha256, skip with a note when the installed binary already matches,
/// else atomically replace (tmp file in the same dir + rename) and chmod 755.
/// Non-fatal: on any failure it notes the problem and returns so component
/// updates still run.
fn self_update() {
    let suffix = match std::env::consts::ARCH {
        "x86_64" => "x86_64-linux",
        "aarch64" => "aarch64-linux",
        arch => {
            eprintln!("[prim] sin binario publicado para {arch}; no se actualiza prim.");
            return;
        }
    };
    let Some(home) = dirs::home_dir() else {
        eprintln!("[prim] no se pudo determinar $HOME; no se actualiza prim.");
        return;
    };
    let bin_dir = home.join(".local/bin");
    if let Err(e) = fs::create_dir_all(&bin_dir) {
        eprintln!("[prim] no se pudo crear {}: {e}", bin_dir.display());
        return;
    }
    let target = bin_dir.join("prim");
    let tmp = bin_dir.join(".prim.new");

    let bin_url = format!("{RELEASE_BASE}/prim-{suffix}");
    println!("[prim] buscando actualizacion de prim ({suffix})...");
    if !curl_to_file(&bin_url, &tmp) {
        let _ = fs::remove_file(&tmp);
        eprintln!("[prim] no se pudo descargar {bin_url}; no se actualiza prim.");
        return;
    }
    if !checksum_ok(&bin_url, &tmp) {
        let _ = fs::remove_file(&tmp);
        return;
    }
    if let (Some(new), Some(current)) = (sha256_of(&tmp), sha256_of(&target)) {
        if new == current {
            let _ = fs::remove_file(&tmp);
            println!("[prim] prim ya esta en la ultima version (checksum identico).");
            return;
        }
    }
    if let Err(e) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        eprintln!("[prim] no se pudo instalar {}: {e}", target.display());
        return;
    }
    let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o755));
    println!("[prim] prim actualizado: {}", target.display());
}

/// Verify `tmp` against the published `.sha256`. A missing checksum file or a
/// missing sha256 tool downgrades to a skip-verify note; a mismatch aborts.
fn checksum_ok(bin_url: &str, tmp: &Path) -> bool {
    let sum_path = tmp.with_file_name(".prim.new.sha256");
    let mut expected = None;
    if curl_to_file(&format!("{bin_url}.sha256"), &sum_path) {
        expected = fs::read_to_string(&sum_path)
            .ok()
            .and_then(|t| t.split_whitespace().next().map(str::to_string));
    } else {
        eprintln!("[prim] no se pudo descargar el .sha256 (continuo sin verificar).");
    }
    let _ = fs::remove_file(&sum_path);

    let Some(actual) = sha256_of(tmp) else {
        eprintln!("[prim] ni sha256sum ni shasum disponibles; no se verifica el binario.");
        return true;
    };
    match expected.as_deref() {
        Some(e) if e == actual => {
            println!("[prim] checksum verificado.");
            true
        }
        Some(_) => {
            eprintln!("[prim] checksum no coincide; no se actualiza prim.");
            false
        }
        // No checksum available anywhere: skip-verify, keep going.
        None => true,
    }
}

/// sha256 hex digest of `path` via sha256sum (shasum fallback); None when
/// neither tool is available.
fn sha256_of(path: &Path) -> Option<String> {
    let tools: [(&str, &[&str]); 2] = [("sha256sum", &[]), ("shasum", &["-a", "256"])];
    for (cmd, args) in tools {
        if let Ok(out) = Command::new(cmd).args(args).arg(path).output() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if let Some(first) = stdout.split_whitespace().next() {
                return Some(first.to_string());
            }
        }
    }
    None
}

/// Download `url` into `dest` with curl (IPv4 forced, like everywhere else).
pub(crate) fn curl_to_file(url: &str, dest: &Path) -> bool {
    Command::new("curl")
        .args(["-4", "-fsSL", "-o"])
        .arg(dest)
        .arg(url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

// --- uninstall ---------------------------------------------------------------

/// `prim uninstall [keys...]`: forward "uninstall" to the named components.
/// Explicit keys required (TTY gets a numbered picker); a key without a
/// receipt is refused — prim cannot know what an installer touched without
/// one, and `prim update` regenerates it.
pub fn uninstall(args: &[String]) {
    let keys = if !args.is_empty() {
        resolve_keys(args)
    } else if stdin_is_tty() {
        pick_uninstall()
    } else {
        eprintln!("uso: prim uninstall <componente>... (ej. prim uninstall rig harness)");
        std::process::exit(2);
    };
    if keys.is_empty() {
        eprintln!("[prim] nothing selected");
        std::process::exit(1);
    }

    let mut failures = 0;
    for comp in COMPONENTS.iter().filter(|c| keys.contains(&c.key)) {
        if !has_receipt(comp.key) {
            eprintln!(
                "[prim] {}: sin receipt no se desinstala — corre 'prim update' una vez para generar el receipt.",
                comp.key
            );
            failures += 1;
            continue;
        }
        // rig: over Nix (P3) — home-manager uninstall, then drop the receipt
        // prim itself wrote. Never forwarded to install.sh.
        if comp.key == "rig" {
            println!("[prim] desinstalando rig (nix)...");
            if !nix::deactivate() {
                eprintln!("[prim] fallo desinstalando rig (continuo).");
                failures += 1;
                continue;
            }
            if let Some(dir) = receipts_dir() {
                let _ = fs::remove_file(dir.join("rig.receipt.json"));
            }
            println!("[prim] receipt de rig eliminado.");
            continue;
        }
        let Some(path) = comp.install_path else {
            if comp.native {
                // core: the instance is provisioned by this CLI, so the
                // uninstall is here too: it removes what the receipt names.
                println!("[prim] desinstalando core...");
                match desinstalar_core() {
                    Ok(()) => {}
                    Err(ErrorCore::Uso(mensaje)) => {
                        eprintln!("[prim] {mensaje}");
                        failures += 1;
                    }
                    Err(ErrorCore::Fallo(mensaje)) => {
                        eprintln!("error: {mensaje}");
                        failures += 1;
                    }
                }
                continue;
            }
            eprintln!(
                "[prim] {} aun no es instalable; nada que desinstalar.",
                comp.key
            );
            failures += 1;
            continue;
        };
        println!("[prim] desinstalando {}...", comp.key);
        if !run_component(path, &["uninstall"]) {
            eprintln!("[prim] fallo desinstalando {} (continuo).", comp.key);
            failures += 1;
        }
    }
    if failures > 0 {
        std::process::exit(1);
    }
    println!("[prim] listo.");
}

/// Explicit keys only (case-insensitive); unknown keys are a usage error.
fn resolve_keys(args: &[String]) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = Vec::new();
    for arg in args {
        let lower = arg.to_lowercase();
        match COMPONENTS.iter().find(|c| c.key == lower) {
            Some(c) if !keys.contains(&c.key) => keys.push(c.key),
            Some(_) => {}
            None => {
                let valid = COMPONENTS
                    .iter()
                    .map(|c| c.key)
                    .collect::<Vec<_>>()
                    .join(", ");
                eprintln!("[prim] componente desconocido: {arg} (validos: {valid})");
                std::process::exit(2);
            }
        }
    }
    keys
}

/// Interactive picker over installed components (TTY only). Exits 0 when
/// nothing is installed — there is simply nothing to uninstall.
fn pick_uninstall() -> Vec<&'static str> {
    let installed = installed_components();
    if installed.is_empty() {
        println!("[prim] no hay componentes instalados.");
        std::process::exit(0);
    }
    println!("prim — desinstalacion\n");
    for (i, c) in installed.iter().enumerate() {
        println!("  {}) {} — {}", i + 1, c.key, c.name);
    }
    println!("  a) todo");
    print!("\nElige componentes a desinstalar (ej. 1 2, o 'a'): ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return vec![];
    }
    select_from(&installed, line.trim())
}

/// True when stdin is a terminal (decides picker vs usage error).
fn stdin_is_tty() -> bool {
    use std::io::IsTerminal;
    io::stdin().is_terminal()
}

// --- status ------------------------------------------------------------------

/// `prim status`: prim version plus one line per receipt (key, profile,
/// installed_at). The component installer writes the JSON; prim only scans it.
pub fn status() {
    println!("prim {}", env!("CARGO_PKG_VERSION"));
    let Some(dir) = receipts_dir() else {
        println!("[prim] sin receipts; nada instalado todavia.");
        return;
    };
    let mut receipts: Vec<String> = fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".receipt.json"))
                .collect()
        })
        .unwrap_or_default();
    receipts.sort();
    if receipts.is_empty() {
        println!("[prim] sin receipts; nada instalado todavia.");
        return;
    }
    for name in receipts {
        let key = name.trim_end_matches(".receipt.json");
        let text = fs::read_to_string(dir.join(&name)).unwrap_or_default();
        let profile = json_field(&text, "profile").unwrap_or_else(|| "-".into());
        let installed_at = json_field(&text, "installed_at_iso").unwrap_or_else(|| "-".into());
        println!("{key}: profile={profile} installed_at={installed_at}");
    }
}

/// Extract a string field from JSON text by scanning for `"field"` and the
/// first quoted value after the colon. Receipts are tiny; no parser needed.
pub(crate) fn json_field(text: &str, field: &str) -> Option<String> {
    let key = format!("\"{field}\"");
    let rest = &text[text.find(&key)? + key.len()..];
    let after_colon = &rest[rest.find(':')? + 1..];
    let start = after_colon.find('"')? + 1;
    let end = start + after_colon[start..].find('"')?;
    Some(after_colon[start..end].to_string())
}

// --- El Core: la instancia por organizacion (M2) ---------------------------

/// El error del instalador del Core: el mensaje y el codigo de salida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCore {
    /// Faltan argumentos: el codigo de salida es 2.
    Uso(String),
    /// Algo fallo: el codigo de salida es 1.
    Fallo(String),
}

impl ErrorCore {
    /// El mensaje que ve la persona.
    pub fn mensaje(&self) -> &str {
        match self {
            ErrorCore::Uso(m) | ErrorCore::Fallo(m) => m,
        }
    }
}

/// La API de la plataforma de Turso.
const API_TURSO: &str = "https://api.turso.io";

/// La API de Cloudflare.
const API_CLOUDFLARE: &str = "https://api.cloudflare.com/client/v4";

/// La API de Discord.
const API_DISCORD: &str = "https://discord.com/api/v10";

/// La API de Tailscale.
const API_TAILSCALE: &str = "https://api.tailscale.com/api/v2";

/// El nombre del Worker del Core.
const NOMBRE_WORKER: &str = "prim-core";

/// El nombre del bucket de R2.
const NOMBRE_BUCKET: &str = "prim-core";

/// El archivo local de secretos de la organizacion (dentro de `~/work/<org>`).
const ARCHIVO_DE_SECRETOS: &str = ".env.local";

/// Los campos del receipt del Core: el formato line-oriented de los otros.
type Campos = Vec<(String, String)>;

/// Los campos de un objeto JSON.
type Objetos = Vec<(String, Valor)>;

/// El valor de un campo del receipt.
fn campo(campos: &Campos, clave: &str) -> String {
    campos
        .iter()
        .find(|(k, _)| k == clave)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

/// Si el instalador creo ese recurso (y no lo reutilizo).
fn creado(campos: &Campos, clave: &str) -> bool {
    campo(campos, clave) == "true"
}

// --- El JSON minimo: lo que devuelven las APIs ------------------------------

/// Un valor JSON.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    /// `null`.
    Nulo,
    /// `true` o `false`.
    Bool(bool),
    /// Un numero.
    Numero(f64),
    /// Una cadena.
    Texto(String),
    /// Una lista.
    Lista(Vec<Valor>),
    /// Un objeto: sus campos, en el orden del texto.
    Objeto(Objetos),
}

impl Valor {
    /// El texto de un campo del objeto.
    pub fn texto(&self, clave: &str) -> Option<&str> {
        match self {
            Valor::Objeto(campos) => match campos.iter().find(|(k, _)| k == clave) {
                Some((_, Valor::Texto(t))) => Some(t.as_str()),
                _ => None,
            },
            _ => None,
        }
    }

    /// La lista de un campo del objeto.
    pub fn lista(&self, clave: &str) -> &[Valor] {
        match self {
            Valor::Objeto(campos) => match campos.iter().find(|(k, _)| k == clave) {
                Some((_, Valor::Lista(l))) => l.as_slice(),
                _ => &[],
            },
            _ => &[],
        }
    }

    /// El objeto de una lista que tiene ese texto en ese campo.
    pub fn con_texto(&self, clave: &str, texto: &str) -> Option<&Valor> {
        match self {
            Valor::Lista(lista) => lista.iter().find(|v| v.texto(clave) == Some(texto)),
            Valor::Objeto(campos) => campos
                .iter()
                .find_map(|(_, valor)| valor.con_texto(clave, texto)),
            _ => None,
        }
    }
}

/// El parser de JSON: minimo, para leer lo que devuelven las APIs.
struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    /// El parser, con el texto adentro.
    fn nuevo(texto: &str) -> Parser {
        Parser {
            chars: texto.chars().collect(),
            pos: 0,
        }
    }

    /// Un valor, con lo que sobra.
    fn valor(&mut self) -> Result<Valor, String> {
        self.espacios();
        match self.chars.get(self.pos) {
            Some('{') => self.objeto(),
            Some('[') => self.lista(),
            Some('"') => Ok(Valor::Texto(self.texto()?)),
            Some('t') => self.literal("true", Valor::Bool(true)),
            Some('f') => self.literal("false", Valor::Bool(false)),
            Some('n') => self.literal("null", Valor::Nulo),
            Some(_) => self.numero(),
            None => Err("el JSON termino antes de tiempo".to_string()),
        }
    }

    /// Un objeto.
    fn objeto(&mut self) -> Result<Valor, String> {
        self.pos += 1; // '{'
        let mut campos: Objetos = Vec::new();
        self.espacios();
        if self.chars.get(self.pos) == Some(&'}') {
            self.pos += 1;
            return Ok(Valor::Objeto(campos));
        }
        loop {
            self.espacios();
            let clave = self.texto()?;
            self.espacios();
            if self.chars.get(self.pos) != Some(&':') {
                return Err(format!("falta ':' en el JSON, en la posicion {}", self.pos));
            }
            self.pos += 1;
            let valor = self.valor()?;
            campos.push((clave, valor));
            self.espacios();
            match self.chars.get(self.pos) {
                Some(',') => self.pos += 1,
                Some('}') => {
                    self.pos += 1;
                    return Ok(Valor::Objeto(campos));
                }
                _ => return Err("el objeto del JSON no cierra".to_string()),
            }
        }
    }

    /// Una lista.
    fn lista(&mut self) -> Result<Valor, String> {
        self.pos += 1; // '['
        let mut items: Vec<Valor> = Vec::new();
        self.espacios();
        if self.chars.get(self.pos) == Some(&']') {
            self.pos += 1;
            return Ok(Valor::Lista(items));
        }
        loop {
            items.push(self.valor()?);
            self.espacios();
            match self.chars.get(self.pos) {
                Some(',') => self.pos += 1,
                Some(']') => {
                    self.pos += 1;
                    return Ok(Valor::Lista(items));
                }
                _ => return Err("la lista del JSON no cierra".to_string()),
            }
        }
    }

    /// Una cadena, con sus escapes.
    fn texto(&mut self) -> Result<String, String> {
        if self.chars.get(self.pos) != Some(&'"') {
            return Err(format!("falta la comilla, en la posicion {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(c) = self.chars.get(self.pos).copied() {
            self.pos += 1;
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let escapado = self
                        .chars
                        .get(self.pos)
                        .copied()
                        .ok_or("el JSON termino en un escape")?;
                    self.pos += 1;
                    match escapado {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        'b' => out.push('\u{8}'),
                        'u' => {
                            let hex: String = self.chars[self.pos..(self.pos + 4)].iter().collect();
                            self.pos += 4;
                            let codigo = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "escape unicode invalido".to_string())?;
                            out.push(char::from_u32(codigo).unwrap_or('\u{fffd}'));
                        }
                        otro => out.push(otro),
                    }
                }
                otro => out.push(otro),
            }
        }
        Err("la cadena del JSON no cierra".to_string())
    }

    /// Un literal: `true`, `false` o `null`.
    fn literal(&mut self, texto: &str, valor: Valor) -> Result<Valor, String> {
        for esperado in texto.chars() {
            if self.chars.get(self.pos) != Some(&esperado) {
                return Err(format!("el JSON no tiene {texto}"));
            }
            self.pos += 1;
        }
        Ok(valor)
    }

    /// Un numero.
    fn numero(&mut self) -> Result<Valor, String> {
        let inicio = self.pos;
        while let Some(c) = self.chars.get(self.pos) {
            if c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let texto: String = self.chars[inicio..self.pos].iter().collect();
        texto
            .parse::<f64>()
            .map(Valor::Numero)
            .map_err(|_| format!("numero invalido en el JSON: {texto}"))
    }

    /// Los espacios que se pueden saltar.
    fn espacios(&mut self) {
        while matches!(self.chars.get(self.pos), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }
}

/// Lee un JSON.
pub fn leer_json(texto: &str) -> Result<Valor, String> {
    let mut parser = Parser::nuevo(texto);
    let valor = parser.valor()?;
    parser.espacios();
    if parser.pos != parser.chars.len() {
        return Err("sobro texto al final del JSON".to_string());
    }
    Ok(valor)
}

// --- El HTTP: lo que hacen las APIs del alta --------------------------------

/// Una peticion HTTP: el codigo de estado y el cuerpo.
///
/// Los secretos viajan en un archivo de configuracion de curl (modo 0600, en
/// un directorio temporal), nunca en la linea de comandos: en el `ps` de la
/// maquina no puede quedar un token.
fn http(
    metodo: &str,
    url: &str,
    cabeceras: &[(String, String)],
    cuerpo: Option<&str>,
) -> Result<(u16, String), String> {
    let dir = std::env::temp_dir().join(format!("prim-core-http-{}", unico()));
    fs::create_dir_all(&dir).map_err(|e| format!("no se pudo crear {dir:?}: {e}"))?;
    let config = dir.join("curl.conf");
    let mut texto = String::new();
    for (clave, valor) in cabeceras {
        texto.push_str(&format!(
            "header = \"{}: {}\"\n",
            clave,
            valor.replace('\\', "\\\\").replace('"', "\\\"")
        ));
    }
    fs::write(&config, texto).map_err(|e| format!("no se pudo escribir la config: {e}"))?;
    let _ = fs::set_permissions(&config, fs::Permissions::from_mode(0o600));

    let mut cmd = Command::new("curl");
    cmd.args(["-4", "-sS", "-o", "-", "-w", "\n%{http_code}", "--config"])
        .arg(&config)
        .args(["-X", metodo]);
    if cuerpo.is_some() {
        cmd.arg("--data-binary").arg("@-");
    }
    cmd.arg(url);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut hijo = cmd
        .spawn()
        .map_err(|e| format!("no se pudo correr curl: {e}"))?;
    let mut entrada = hijo.stdin.take();
    if let (Some(entrada), Some(cuerpo)) = (entrada.as_mut(), cuerpo) {
        let _ = entrada.write_all(cuerpo.as_bytes());
    }
    drop(entrada);
    let salida = hijo
        .wait_with_output()
        .map_err(|e| format!("curl fallo: {e}"))?;
    let _ = fs::remove_dir_all(&dir);
    if !salida.status.success() {
        return Err(format!(
            "la peticion fallo: {}",
            String::from_utf8_lossy(&salida.stderr).trim()
        ));
    }
    let texto = String::from_utf8_lossy(&salida.stdout).to_string();
    let (cuerpo, codigo) = texto
        .rsplit_once('\n')
        .ok_or("la respuesta no tiene codigo de estado")?;
    let codigo = codigo
        .trim()
        .parse::<u16>()
        .map_err(|_| "la respuesta no tiene codigo de estado".to_string())?;
    Ok((codigo, cuerpo.to_string()))
}

/// Un numero unico: el sufijo del directorio temporal.
fn unico() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

/// El texto de base64: lo necesita el Basic de Tailscale.
fn base64(bytes: &[u8]) -> String {
    const ALFABETO: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for grupo in bytes.chunks(3) {
        let b = [
            grupo[0],
            *grupo.get(1).unwrap_or(&0),
            *grupo.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(ALFABETO[((n >> 18) & 63) as usize] as char);
        out.push(ALFABETO[((n >> 12) & 63) as usize] as char);
        out.push(if grupo.len() > 1 {
            ALFABETO[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if grupo.len() > 2 {
            ALFABETO[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// La hora de ahora, en ISO: lo que va en el receipt.
fn ahora_iso() -> String {
    Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
}

// --- Los pasos del alta ------------------------------------------------------

/// Lo que el paso de Turso deja.
struct Turso {
    /// Si la base la creo este instalador (o ya existia).
    creado: bool,
    /// La organizacion de Turso donde vive la base.
    org: String,
    /// El nombre de la base.
    base: String,
    /// El DSN de la base.
    dsn: String,
    /// El token de escritura de la base.
    token: String,
}

/// Lo que el paso de R2 deja.
struct R2 {
    /// Si el bucket lo creo este instalador (o ya existia).
    creado: bool,
    /// El nombre del bucket.
    bucket: String,
}

/// Lo que el paso del Worker deja.
struct Worker {
    /// Si el Worker lo deployed este instalador (o ya existia).
    creado: bool,
    /// La URL del endpoint del Core.
    url: String,
}

/// Lo que el paso de Discord deja.
struct Discord {
    /// Si los canales los creo este instalador.
    creado: bool,
    /// Los canales: el id y el nombre.
    canales: Vec<(String, String)>,
}

/// Lo que el paso de Tailscale deja.
struct Tailscale {
    /// Si la llave la creo este instalador.
    creado: bool,
    /// El id de la llave.
    id: String,
    /// La llave (el secreto).
    llave: String,
}

/// El paso de Turso: la base del Core y su token de escritura.
///
/// Idempotente: si la base ya existe, se reutiliza. El token se miente
/// siempre, porque los tokens de Turso no se pueden volver a leer.
fn paso_turso(variables: &BTreeMap<String, String>, org: &str) -> Result<Turso, String> {
    let token = variables
        .get("PRIM_TURSO_API_TOKEN")
        .filter(|t| !t.is_empty())
        .ok_or("falta PRIM_TURSO_API_TOKEN (el Platform API Token de Turso)")?;
    let org_turso = variables
        .get("PRIM_TURSO_ORG")
        .filter(|o| !o.is_empty())
        .cloned()
        .unwrap_or_else(|| org.to_string());
    let nombre = format!("{org}-core");
    let cabeceras = vec![("Authorization".to_string(), format!("Bearer {token}"))];

    // ¿La base ya existe?
    let (codigo, cuerpo) = http(
        "GET",
        &format!("{API_TURSO}/v1/organizations/{org_turso}/databases"),
        &cabeceras,
        None,
    )?;
    if codigo >= 400 {
        return Err(format!("Turso respondio {codigo}: {}", cuerpo.trim()));
    }
    let bases = leer_json(&cuerpo)?;
    let existente = bases
        .con_texto("name", &nombre)
        .and_then(|b| b.texto("url"));
    let (creado, dsn) = match existente {
        Some(dsn) => (false, dsn.to_string()),
        None => {
            let (codigo, cuerpo) = http(
                "POST",
                &format!("{API_TURSO}/v1/organizations/{org_turso}/databases"),
                &cabeceras,
                Some(&format!("{{\"name\":\"{nombre}\"}}")),
            )?;
            if codigo >= 400 {
                return Err(format!("Turso respondio {codigo}: {}", cuerpo.trim()));
            }
            let base = leer_json(&cuerpo)?;
            let dsn = base
                .texto("url")
                .map(|u| u.to_string())
                .ok_or("Turso no devolvio la URL de la base")?;
            (true, dsn)
        }
    };

    // El token de la base: uno de escritura.
    let (codigo, cuerpo) = http(
        "POST",
        &format!("{API_TURSO}/v1/organizations/{org_turso}/databases/{nombre}/auth/tokens"),
        &cabeceras,
        Some("{\"permissions\":\"rw\"}"),
    )?;
    if codigo >= 400 {
        return Err(format!("Turso respondio {codigo}: {}", cuerpo.trim()));
    }
    let token_base = leer_json(&cuerpo)?
        .texto("token")
        .map(|t| t.to_string())
        .ok_or("Turso no devolvio el token de la base")?;

    Ok(Turso {
        creado,
        org: org_turso,
        base: nombre,
        dsn,
        token: token_base,
    })
}

/// El paso de R2: el bucket de los documentos.
fn paso_r2(variables: &BTreeMap<String, String>) -> Result<R2, String> {
    let token = variables
        .get("PRIM_CF_API_TOKEN")
        .filter(|t| !t.is_empty())
        .ok_or("falta PRIM_CF_API_TOKEN (el API Token de Cloudflare)")?;
    let cuenta = variables
        .get("PRIM_CF_ACCOUNT_ID")
        .filter(|c| !c.is_empty())
        .ok_or("falta PRIM_CF_ACCOUNT_ID (el id de la cuenta de Cloudflare)")?;
    let cabeceras = vec![("Authorization".to_string(), format!("Bearer {token}"))];

    // ¿El bucket ya existe?
    let (codigo, cuerpo) = http(
        "GET",
        &format!("{API_CLOUDFLARE}/accounts/{cuenta}/r2/buckets"),
        &cabeceras,
        None,
    )?;
    if codigo >= 400 {
        return Err(format!("Cloudflare respondio {codigo}: {}", cuerpo.trim()));
    }
    let buckets = leer_json(&cuerpo)?;
    if buckets
        .lista("result")
        .iter()
        .any(|b| b.texto("name") == Some(NOMBRE_BUCKET))
    {
        return Ok(R2 {
            creado: false,
            bucket: NOMBRE_BUCKET.to_string(),
        });
    }

    let (codigo, cuerpo) = http(
        "POST",
        &format!("{API_CLOUDFLARE}/accounts/{cuenta}/r2/buckets"),
        &cabeceras,
        Some(&format!(
            "{{\"name\":\"{NOMBRE_BUCKET}\",\"location\":\"weur\"}}"
        )),
    )?;
    if codigo >= 400 {
        return Err(format!("Cloudflare respondio {codigo}: {}", cuerpo.trim()));
    }
    Ok(R2 {
        creado: true,
        bucket: NOMBRE_BUCKET.to_string(),
    })
}

/// El paso del Worker: el despliegue y el secreto de la base.
///
/// El despliegue lo hace `wrangler`: el token va en el ambiente, nunca en la
/// linea de comandos.
fn paso_worker(
    variables: &BTreeMap<String, String>,
    turso: Option<&Turso>,
) -> Result<Worker, String> {
    let Some(turso) = turso else {
        return Err("falta la base de Turso: sin DSN ni token no hay Worker".to_string());
    };
    let token = variables
        .get("PRIM_CF_API_TOKEN")
        .filter(|t| !t.is_empty())
        .ok_or("falta PRIM_CF_API_TOKEN (el API Token de Cloudflare)")?;
    let cuenta = variables
        .get("PRIM_CF_ACCOUNT_ID")
        .filter(|c| !c.is_empty())
        .ok_or("falta PRIM_CF_ACCOUNT_ID (el id de la cuenta de Cloudflare)")?;
    let dominio = variables
        .get("PRIM_CF_WORKER_DOMAIN")
        .filter(|d| !d.is_empty())
        .ok_or("falta PRIM_CF_WORKER_DOMAIN (el dominio propio del Core)")?;
    if deploy_dir().is_none() {
        return Err("no se encontro core/deploy: corré el instalador desde el repo".to_string());
    }
    let entorno = vec![
        ("CLOUDFLARE_API_TOKEN".to_string(), token.clone()),
        ("CLOUDFLARE_ACCOUNT_ID".to_string(), cuenta.clone()),
    ];
    desplegar_wrangler(
        &["deploy", "--var", &format!("PRIM_DOCS_DSN:{}", turso.dsn)],
        &entorno,
    )
    .map_err(|e| format!("wrangler deploy fallo: {e}"))?;
    // El token de la base, como secreto del Worker: no va en el repositorio
    // ni en el receipt.
    desplegar_wrangler_con_entrada(
        &["secret", "put", "PRIM_DOCS_TOKEN"],
        &entorno,
        &turso.token,
    )
    .map_err(|e| format!("wrangler secret put fallo: {e}"))?;

    Ok(Worker {
        creado: true,
        url: format!("https://{dominio}/mcp"),
    })
}

/// El paso de Discord: los canales del proyecto.
///
/// Los canales que ya existen se reutilizan: el instalador no toca lo que hay.
fn paso_discord(
    variables: &BTreeMap<String, String>,
    canales: &[String],
) -> Result<Discord, String> {
    let token = variables
        .get("PRIM_DISCORD_BOT_TOKEN")
        .filter(|t| !t.is_empty())
        .ok_or("falta PRIM_DISCORD_BOT_TOKEN (el token del bot)")?;
    let servidor = variables
        .get("PRIM_DISCORD_GUILD_ID")
        .filter(|g| !g.is_empty())
        .ok_or("falta PRIM_DISCORD_GUILD_ID (el id del servidor de Discord)")?;
    let cabeceras = vec![("Authorization".to_string(), format!("Bot {token}"))];

    let (codigo, cuerpo) = http(
        "GET",
        &format!("{API_DISCORD}/guilds/{servidor}/channels"),
        &cabeceras,
        None,
    )?;
    if codigo >= 400 {
        return Err(format!("Discord respondio {codigo}: {}", cuerpo.trim()));
    }
    let existentes = leer_json(&cuerpo)?;

    let mut hechos: Vec<(String, String)> = Vec::new();
    let mut creado = false;
    for nombre in canales {
        let ya_esta = existentes
            .con_texto("name", nombre)
            .and_then(|c| c.texto("id"))
            .map(|id| id.to_string());
        if let Some(id) = ya_esta {
            hechos.push((id, nombre.clone()));
            continue;
        }
        let (codigo, cuerpo) = http(
            "POST",
            &format!("{API_DISCORD}/guilds/{servidor}/channels"),
            &cabeceras,
            Some(&format!("{{\"name\":\"{nombre}\",\"type\":0}}")),
        )?;
        if codigo >= 400 {
            return Err(format!(
                "Discord respondio {codigo} al crear el canal {nombre}: {}",
                cuerpo.trim()
            ));
        }
        let canal = leer_json(&cuerpo)?;
        let id = canal
            .texto("id")
            .map(|i| i.to_string())
            .ok_or("Discord no devolvio el id del canal")?;
        hechos.push((id, nombre.clone()));
        creado = true;
    }
    Ok(Discord {
        creado,
        canales: hechos,
    })
}

/// El paso de Tailscale: la auth key de la organizacion.
///
/// Si el `.env.local` ya tiene una llave, se reutiliza: el instalador no
/// crea una segunda.
fn paso_tailscale(variables: &BTreeMap<String, String>, org: &str) -> Result<Tailscale, String> {
    if let Some(llave) = variables
        .get("PRIM_TAILSCALE_AUTH_KEY")
        .filter(|k| !k.is_empty())
    {
        return Ok(Tailscale {
            creado: false,
            id: String::new(),
            llave: llave.clone(),
        });
    }
    let token = token_de_tailscale(variables)?;
    let tailnet = variables
        .get("PRIM_TAILSCALE_TAILNET")
        .filter(|t| !t.is_empty())
        .ok_or("falta PRIM_TAILSCALE_TAILNET (el tailnet de la organizacion)")?;
    let cuerpo = format!(
        "{{\"capability\":[\"device\"],\"description\":\"prim core {org}\",\"key\":{{\"reusable\":true,\"ephemeral\":false,\"preauthorized\":true}}}}"
    );
    let (codigo, texto) = http(
        "POST",
        &format!("{API_TAILSCALE}/tailnet/{tailnet}/keys"),
        &[("Authorization".to_string(), format!("Bearer {token}"))],
        Some(&cuerpo),
    )?;
    if codigo >= 400 {
        return Err(format!("Tailscale respondio {codigo}: {}", texto.trim()));
    }
    let respuesta = leer_json(&texto)?;
    let id = respuesta
        .texto("id")
        .map(|i| i.to_string())
        .unwrap_or_default();
    let llave = respuesta
        .texto("key")
        .map(|k| k.to_string())
        .ok_or("Tailscale no devolvio la auth key")?;
    Ok(Tailscale {
        creado: true,
        id,
        llave,
    })
}

/// El token de acceso a la API de Tailscale: el del OAuth client.
///
/// El OAuth client es de la organizacion: el instalador lo usa, no lo crea.
fn token_de_tailscale(variables: &BTreeMap<String, String>) -> Result<String, String> {
    let id = variables
        .get("PRIM_TAILSCALE_OAUTH_CLIENT_ID")
        .filter(|i| !i.is_empty())
        .ok_or("falta PRIM_TAILSCALE_OAUTH_CLIENT_ID (el OAuth client de Tailscale)")?;
    let secreto = variables
        .get("PRIM_TAILSCALE_OAUTH_CLIENT_SECRET")
        .filter(|s| !s.is_empty())
        .ok_or("falta PRIM_TAILSCALE_OAUTH_CLIENT_SECRET (el OAuth client de Tailscale)")?;
    let (codigo, cuerpo) = http(
        "POST",
        &format!("{API_TAILSCALE}/oauth/token"),
        &[(
            "Authorization".to_string(),
            format!("Basic {}", base64(format!("{id}:{secreto}").as_bytes())),
        )],
        Some(""),
    )?;
    if codigo >= 400 {
        return Err(format!("Tailscale respondio {codigo}: {}", cuerpo.trim()));
    }
    leer_json(&cuerpo)?
        .texto("access_token")
        .map(|t| t.to_string())
        .ok_or_else(|| "Tailscale no devolvio el token de acceso".to_string())
}

// --- El instalador -----------------------------------------------------------

/// Instala la instancia del Core de la organizacion.
///
/// Crea, en este orden, lo que se puede crear con las API: la base de Turso,
/// el bucket de R2, el despliegue del Worker, los canales del proyecto en
/// Discord y la auth key de Tailscale. Es idempotente: lo que ya existe se
/// reutiliza. Al final imprime el paquete de conexion del MCP y escribe el
/// receipt con lo que escribio, para que el uninstall lo saque.
///
/// Lo que no se puede crear (falta un token, o la API no lo permite) queda
/// anotado con el paso manual exacto: no falla en silencio.
pub fn instalar_core(org: Option<&str>) -> Result<(), ErrorCore> {
    let Some(home) = dirs::home_dir() else {
        return Err(ErrorCore::Fallo("no se pudo determinar $HOME".to_string()));
    };
    let org = match org {
        Some(org) => org.to_string(),
        None => unica_org(&home)?,
    };
    let dir = home.join("work").join(&org);
    if !dir.is_dir() {
        return Err(ErrorCore::Fallo(format!(
            "la organizacion no existe: {} (corre: prim org new {org})",
            dir.display()
        )));
    }
    let env_local = dir.join(ARCHIVO_DE_SECRETOS);
    let variables = leer_variables(&env_local);
    let mut manuales: Vec<String> = Vec::new();

    // 0. El binario del Core (`prim-mcp`): sin el no hay quien lea la
    // configuracion de la organizacion ni quien imprima el paquete de
    // conexion.
    if binario_del_core().is_none() {
        match instalar_binario_del_core(&home) {
            Ok(()) => println!("[prim] el binario del core (prim-mcp) quedo instalado."),
            Err(motivo) => manuales.push(format!(
                "El binario del Core (prim-mcp): {motivo}. Sin el no se puede leer la configuracion de la organizacion ni imprimir el paquete de conexion."
            )),
        }
    }

    // 1. La base de Turso: el estado transaccional del Core.
    let turso = match paso_turso(&variables, &org) {
        Ok(turso) => Some(turso),
        Err(motivo) => {
            manuales.push(format!(
                "La base de Turso: {motivo}. Crea la base a mano y poné PRIM_DOCS_DSN y PRIM_DOCS_TOKEN en {}.",
                env_local.display()
            ));
            None
        }
    };

    // 2. El bucket de R2: los documentos del Core.
    let r2 = match paso_r2(&variables) {
        Ok(r2) => Some(r2),
        Err(motivo) => {
            manuales.push(format!("El bucket de R2: {motivo}."));
            None
        }
    };

    // 3. El Worker: la puerta del Core para los agentes.
    let worker = match paso_worker(&variables, turso.as_ref()) {
        Ok(worker) => Some(worker),
        Err(motivo) => {
            manuales.push(format!("El Worker: {motivo}."));
            None
        }
    };

    // 4. Los canales del proyecto en Discord.
    let canales = nombres_de_canales(&variables);
    let discord = match paso_discord(&variables, &canales) {
        Ok(discord) => Some(discord),
        Err(motivo) => {
            manuales.push(format!("Los canales de Discord: {motivo}."));
            None
        }
    };

    // 5. La auth key de Tailscale: el acceso a la red privada.
    let tailscale = match paso_tailscale(&variables, &org) {
        Ok(tailscale) => Some(tailscale),
        Err(motivo) => {
            manuales.push(format!("La auth key de Tailscale: {motivo}."));
            None
        }
    };

    // Las variables que el Core necesita, en el archivo local de secretos.
    if let Some(turso) = &turso {
        escribir_variable(&env_local, "PRIM_DOCS_DSN", &turso.dsn)?;
        escribir_variable(&env_local, "PRIM_DOCS_TOKEN", &turso.token)?;
    }
    if let Some(tailscale) = &tailscale {
        escribir_variable(&env_local, "PRIM_TAILSCALE_AUTH_KEY", &tailscale.llave)?;
    }
    let url = worker.as_ref().map(|w| w.url.clone()).or_else(|| {
        variables
            .get("PRIM_MCP_URL")
            .cloned()
            .filter(|u| !u.is_empty())
    });
    if let Some(url) = &url {
        escribir_variable(&env_local, "PRIM_MCP_URL", url)?;
    }
    let token_acceso = variables
        .get("PRIM_CF_ACCESS_CLIENT_SECRET")
        .cloned()
        .filter(|t| !t.is_empty());
    if let Some(token) = &token_acceso {
        escribir_variable(&env_local, "PRIM_MCP_TOKEN", token)?;
    } else {
        manuales.push(format!(
            "El token de Cloudflare Access: crea un Service Auth token (client id y client secret) en el panel de Access y poné PRIM_CF_ACCESS_CLIENT_ID y PRIM_CF_ACCESS_CLIENT_SECRET en {}.",
            env_local.display()
        ));
    }

    // El receipt: lo que escribio este instalador.
    escribir_receipt(
        &home,
        &org,
        turso.as_ref(),
        r2.as_ref(),
        worker.as_ref(),
        discord.as_ref(),
        tailscale.as_ref(),
    )
    .map_err(ErrorCore::Fallo)?;

    // El paquete de conexion del MCP: el mismo bloque que `prim-mcp --conexion`.
    println!();
    match (&url, &token_acceso) {
        (Some(url), Some(token)) => imprimir_conexion(url, token),
        _ => {
            println!(
                "El paquete de conexion del MCP sale cuando esten el Worker y el token de Access:"
            );
            println!("  PRIM_MCP_URL={}", url.as_deref().unwrap_or("(falta)"));
            println!("  PRIM_MCP_TOKEN=(falta el service token de Access)");
            println!("Despues: prim-mcp --conexion");
        }
    }

    // Los pasos manuales: los que la persona tiene que hacer.
    if !manuales.is_empty() {
        println!();
        println!("Pasos manuales (lo que no se puede automatizar):");
        for paso in &manuales {
            println!("  - {paso}");
        }
    }
    Ok(())
}

/// Desinstala la instancia del Core: saca lo que el receipt nombra.
///
/// El receipt dice que creo el instalador: lo que ya existia antes no se
/// toca. Los tokens salen del archivo local de secretos de la organizacion
/// (el receipt nunca lleva secretos).
pub fn desinstalar_core() -> Result<(), ErrorCore> {
    let Some(home) = dirs::home_dir() else {
        return Err(ErrorCore::Fallo("no se pudo determinar $HOME".to_string()));
    };
    let Some(campos) = leer_receipt(&home) else {
        return Err(ErrorCore::Fallo(
            "no hay receipt del core: no se sabe que desinstalar".to_string(),
        ));
    };
    let org = campo(&campos, "org");
    let variables = leer_variables(&home.join("work").join(&org).join(ARCHIVO_DE_SECRETOS));
    let mut fallidos: Vec<String> = Vec::new();

    // Los canales de Discord.
    if creado(&campos, "created_discord") {
        let canales = campo(&campos, "discord_channels");
        match variables.get("PRIM_DISCORD_BOT_TOKEN") {
            Some(token) => {
                for id in canales.split(',').filter(|c| !c.is_empty()) {
                    let url = format!("{API_DISCORD}/channels/{id}");
                    let cabeceras = vec![("Authorization".to_string(), format!("Bot {token}"))];
                    match http("DELETE", &url, &cabeceras, None) {
                        Ok((codigo, _)) if codigo < 400 => {}
                        Ok((codigo, cuerpo)) => fallidos.push(format!(
                            "el canal {id} (Discord respondio {codigo}: {})",
                            cuerpo.trim()
                        )),
                        Err(motivo) => fallidos.push(format!("el canal {id} ({motivo})")),
                    }
                }
            }
            None => fallidos.push("los canales de Discord (falta el token del bot)".to_string()),
        }
    }

    // La auth key de Tailscale.
    let llave = campo(&campos, "tailscale_key_id");
    if creado(&campos, "created_tailscale") && !llave.is_empty() {
        match token_de_tailscale(&variables) {
            Ok(token) => {
                let tailnet = variables
                    .get("PRIM_TAILSCALE_TAILNET")
                    .cloned()
                    .unwrap_or_else(|| "-".to_string());
                let url = format!("{API_TAILSCALE}/tailnet/{tailnet}/keys/{llave}");
                match http(
                    "DELETE",
                    &url,
                    &[("Authorization".to_string(), format!("Bearer {token}"))],
                    None,
                ) {
                    Ok((codigo, _)) if codigo < 400 => {}
                    Ok((codigo, cuerpo)) => fallidos.push(format!(
                        "la auth key de Tailscale (respondio {codigo}: {})",
                        cuerpo.trim()
                    )),
                    Err(motivo) => fallidos.push(format!("la auth key de Tailscale ({motivo})")),
                }
            }
            Err(motivo) => fallidos.push(format!("la auth key de Tailscale ({motivo})")),
        }
    }

    // El bucket de R2.
    let bucket = campo(&campos, "r2_bucket");
    if creado(&campos, "created_r2") && !bucket.is_empty() {
        match (
            variables.get("PRIM_CF_API_TOKEN"),
            variables.get("PRIM_CF_ACCOUNT_ID"),
        ) {
            (Some(token), Some(cuenta)) => {
                let url = format!("{API_CLOUDFLARE}/accounts/{cuenta}/r2/buckets/{bucket}");
                let cabeceras = vec![("Authorization".to_string(), format!("Bearer {token}"))];
                match http("DELETE", &url, &cabeceras, None) {
                    Ok((codigo, _)) if codigo < 400 => {}
                    Ok((codigo, cuerpo)) => fallidos.push(format!(
                        "el bucket de R2 (Cloudflare respondio {codigo}: {})",
                        cuerpo.trim()
                    )),
                    Err(motivo) => fallidos.push(format!("el bucket de R2 ({motivo})")),
                }
            }
            _ => fallidos.push("el bucket de R2 (falta el token de Cloudflare)".to_string()),
        }
    }

    // El Worker.
    if creado(&campos, "created_worker") {
        if let Err(motivo) =
            desplegar_wrangler(&["delete", "--name", NOMBRE_WORKER, "--force"], &[])
        {
            fallidos.push(format!("el Worker ({motivo})"));
        }
    }

    // La base de Turso: la ultima, porque el Worker la usa.
    let base = campo(&campos, "turso_database");
    if creado(&campos, "created_turso") && !base.is_empty() {
        match variables.get("PRIM_TURSO_API_TOKEN") {
            Some(token) => {
                let org_turso = campo(&campos, "turso_org");
                let url = format!("{API_TURSO}/v1/organizations/{org_turso}/databases/{base}");
                let cabeceras = vec![("Authorization".to_string(), format!("Bearer {token}"))];
                match http("DELETE", &url, &cabeceras, None) {
                    Ok((codigo, _)) if codigo < 400 => {}
                    Ok((codigo, cuerpo)) => fallidos.push(format!(
                        "la base de Turso (respondio {codigo}: {})",
                        cuerpo.trim()
                    )),
                    Err(motivo) => fallidos.push(format!("la base de Turso ({motivo})")),
                }
            }
            None => fallidos.push("la base de Turso (falta el Platform API Token)".to_string()),
        }
    }

    // El receipt se va: ya no dice que hay que desinstalar.
    if let Some(dir) = receipts_dir() {
        let _ = fs::remove_file(dir.join("core.receipt.json"));
    }

    if !fallidos.is_empty() {
        println!("No se pudo sacar:");
        for motivo in &fallidos {
            println!("  - {motivo}");
        }
        return Err(ErrorCore::Fallo(
            "la instancia del core quedo a medias: lo de arriba no se pudo sacar".to_string(),
        ));
    }
    println!("La instancia del core quedo desinstalada.");
    Ok(())
}

// --- Los helpers -------------------------------------------------------------

/// Las variables del `.env.local` de la organizacion.
fn leer_variables(archivo: &Path) -> BTreeMap<String, String> {
    let texto = fs::read_to_string(archivo).unwrap_or_default();
    texto
        .lines()
        .filter_map(|linea| {
            let linea = linea.trim();
            if linea.is_empty() || linea.starts_with('#') {
                return None;
            }
            linea.split_once('=').map(|(clave, valor)| {
                (
                    clave.trim().to_string(),
                    valor.trim().trim_matches('"').to_string(),
                )
            })
        })
        .collect()
}

/// Escribe una variable en el `.env.local` de la organizacion.
///
/// El archivo queda con permisos 0600: es el archivo de los secretos.
fn escribir_variable(archivo: &Path, clave: &str, valor: &str) -> Result<(), ErrorCore> {
    let contenido = fs::read_to_string(archivo).unwrap_or_default();
    let nuevo = if valor.chars().any(|c| c.is_whitespace()) {
        format!("{clave}=\"{valor}\"")
    } else {
        format!("{clave}={valor}")
    };
    let mut out = String::with_capacity(contenido.len() + nuevo.len() + 1);
    let mut reemplazado = false;
    for linea in contenido.split_inclusive('\n') {
        if !reemplazado && linea.starts_with(&format!("{clave}=")) {
            out.push_str(&nuevo);
            out.push('\n');
            reemplazado = true;
        } else {
            out.push_str(linea);
        }
    }
    if !reemplazado {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&nuevo);
        out.push('\n');
    }
    fs::write(archivo, out)
        .map_err(|e| ErrorCore::Fallo(format!("no se pudo escribir {}: {e}", archivo.display())))?;
    let _ = fs::set_permissions(archivo, fs::Permissions::from_mode(0o600));
    Ok(())
}

/// La organizacion: la que dice el argumento, o la unica que hay.
fn unica_org(home: &Path) -> Result<String, ErrorCore> {
    if let Ok(org) = std::env::var("PRIM_ORG") {
        if !org.trim().is_empty() {
            return Ok(org.trim().to_string());
        }
    }
    let work = home.join("work");
    let mut organizaciones: Vec<String> = Vec::new();
    if let Ok(entradas) = fs::read_dir(&work) {
        for entrada in entradas.filter_map(|e| e.ok()) {
            if entrada.path().join(".envrc").is_file() {
                organizaciones.push(entrada.file_name().to_string_lossy().to_string());
            }
        }
    }
    organizaciones.sort();
    match organizaciones.len() {
        0 => Err(ErrorCore::Uso(
            "no hay ninguna organizacion: corre 'prim org new <nombre>'".to_string(),
        )),
        1 => Ok(organizaciones.remove(0)),
        _ => Err(ErrorCore::Uso(format!(
            "hay mas de una organizacion ({}): decime cual con 'prim install core --org <nombre>'",
            organizaciones.join(", ")
        ))),
    }
}

/// Los nombres de los canales: los del `.env.local` o los del Core.
///
/// El Core es la fuente de verdad de la configuracion de la organizacion
/// (los proyectos son los canales): si el binario del Core esta, se le
/// pregunta a el.
fn nombres_de_canales(variables: &BTreeMap<String, String>) -> Vec<String> {
    if let Some(lista) = variables
        .get("PRIM_DISCORD_CHANNELS")
        .filter(|l| !l.is_empty())
    {
        return lista
            .split(',')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
    }
    let Some(binario) = binario_del_core() else {
        return Vec::new();
    };
    let salida = Command::new(&binario)
        .arg("--config")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    salida
        .lines()
        .find_map(|linea| linea.strip_prefix("canales:"))
        .map(|c| {
            c.split(',')
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
                .collect::<Vec<String>>()
        })
        .unwrap_or_default()
}

/// Instala el binario del Core (`prim-mcp`) desde el repo.
///
/// El binario va a `~/.local/bin`: es la parte local del Core, la que lee la
/// configuracion de la organizacion y habla MCP por stdio.
fn instalar_binario_del_core(home: &Path) -> Result<(), String> {
    let raiz = raiz_del_repo()
        .ok_or("no se encontro el repo de prim: corré el instalador desde el repo")?;
    let destino = home.join(".local");
    let salida = Command::new("cargo")
        .args([
            "install",
            "--path",
            raiz.join("core").to_string_lossy().as_ref(),
            "--root",
            destino.to_string_lossy().as_ref(),
            "--locked",
        ])
        .output()
        .map_err(|e| format!("no se pudo correr cargo: {e}"))?;
    if !salida.status.success() {
        return Err(format!(
            "cargo install fallo: {}",
            String::from_utf8_lossy(&salida.stderr).trim()
        ));
    }
    Ok(())
}

/// El binario del Core (`prim-mcp`): el que lee y valida la configuracion.
pub fn binario_del_core() -> Option<PathBuf> {
    if let Ok(ruta) = std::env::var("PRIM_MCP_BIN") {
        let ruta = PathBuf::from(ruta);
        if ruta.is_file() {
            return Some(ruta);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidato = dir.join("prim-mcp");
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    if let Some(home) = dirs::home_dir() {
        for dir in [home.join(".local/bin"), home.join(".cargo/bin")] {
            let candidato = dir.join("prim-mcp");
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    if let Some(raiz) = raiz_del_repo() {
        for perfil in ["release", "debug"] {
            let candidato = raiz.join("target").join(perfil).join("prim-mcp");
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    None
}

/// Imprime el paquete de conexion del MCP.
///
/// Es el mismo bloque que `prim-mcp --conexion`: el CLI no lo reimplementa,
/// se lo pide al Core.
fn imprimir_conexion(url: &str, token: &str) {
    match binario_del_core() {
        Some(binario) => {
            let salida = Command::new(binario)
                .arg("--conexion")
                .env("PRIM_MCP_URL", url)
                .env("PRIM_MCP_TOKEN", token)
                .output();
            match salida {
                Ok(salida) => {
                    print!("{}", String::from_utf8_lossy(&salida.stdout));
                    if !salida.status.success() {
                        eprintln!("error: {}", String::from_utf8_lossy(&salida.stderr).trim());
                    }
                }
                Err(e) => eprintln!("error: no se pudo correr el binario del core: {e}"),
            }
        }
        None => {
            println!("El paquete de conexion del MCP (el binario `prim-mcp` no esta instalado):");
            println!("  endpoint:   {url}");
            println!("  transporte: streamable-http");
            println!("  token:      la cabecera Authorization, con el valor de PRIM_MCP_TOKEN");
        }
    }
}

/// El directorio de despliegue del Core: `core/deploy` del repo.
fn deploy_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("PRIM_CORE_DEPLOY") {
        let dir = PathBuf::from(dir);
        if dir.join("wrangler.toml").is_file() {
            return Some(dir);
        }
    }
    let raiz = raiz_del_repo()?;
    let dir = raiz.join("core/deploy");
    dir.join("wrangler.toml").is_file().then_some(dir)
}

/// La raiz del repo: el directorio que tiene el `Cargo.toml` de la raiz.
fn raiz_del_repo() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        if dir.join("core/Cargo.toml").is_file() && dir.join("Cargo.toml").is_file() {
            return Some(dir);
        }
        dir = dir.parent()?.to_path_buf();
    }
}

/// Corre `wrangler` en el directorio de despliegue.
///
/// El token va en el ambiente: en la linea de comandos no viaja ningun
/// secreto.
fn desplegar_wrangler(argumentos: &[&str], entorno: &[(String, String)]) -> Result<(), String> {
    desplegar_wrangler_con_entrada(argumentos, entorno, "")
}

/// Lo mismo, pero con algo para escribir en la entrada estandar.
fn desplegar_wrangler_con_entrada(
    argumentos: &[&str],
    entorno: &[(String, String)],
    entrada: &str,
) -> Result<(), String> {
    let dir = deploy_dir().ok_or("no se encontro core/deploy")?;
    let mut cmd = Command::new("wrangler");
    cmd.current_dir(&dir);
    for (clave, valor) in entorno {
        cmd.env(clave, valor);
    }
    cmd.args(argumentos);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut hijo = cmd
        .spawn()
        .map_err(|e| format!("no se pudo correr wrangler: {e}"))?;
    let mut stdin = hijo.stdin.take();
    if let Some(stdin) = stdin.as_mut() {
        let _ = stdin.write_all(entrada.as_bytes());
    }
    drop(stdin);
    let salida = hijo
        .wait_with_output()
        .map_err(|e| format!("wrangler fallo: {e}"))?;
    if !salida.status.success() {
        return Err(String::from_utf8_lossy(&salida.stderr).trim().to_string());
    }
    Ok(())
}

/// La organizacion del receipt: la instancia instalada.
pub fn org_del_receipt() -> Option<String> {
    let home = dirs::home_dir()?;
    let campos = leer_receipt(&home)?;
    let org = campo(&campos, "org");
    (!org.is_empty()).then_some(org)
}

/// Escribe el receipt del Core: lo que el instalador escribio.
///
/// Es JSON line-oriented (un campo por linea), como los otros receipts: el
/// `status` de prim lo lee sin parser. Los secretos no van: el uninstall
/// los saca del archivo local de secretos de la organizacion.
fn escribir_receipt(
    home: &Path,
    org: &str,
    turso: Option<&Turso>,
    r2: Option<&R2>,
    worker: Option<&Worker>,
    discord: Option<&Discord>,
    tailscale: Option<&Tailscale>,
) -> Result<(), String> {
    let campos: Campos = vec![
        ("component".to_string(), "core".to_string()),
        ("schema".to_string(), "1".to_string()),
        (
            "installed_at_unix".to_string(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default()
                .to_string(),
        ),
        ("installed_at_iso".to_string(), ahora_iso()),
        ("org".to_string(), org.to_string()),
        ("worker".to_string(), NOMBRE_WORKER.to_string()),
        (
            "created_turso".to_string(),
            turso.map(|t| t.creado).unwrap_or(false).to_string(),
        ),
        (
            "turso_database".to_string(),
            turso.map(|t| t.base.clone()).unwrap_or_default(),
        ),
        (
            "turso_url".to_string(),
            turso.map(|t| t.dsn.clone()).unwrap_or_default(),
        ),
        (
            "turso_org".to_string(),
            turso
                .map(|t| t.org.clone())
                .unwrap_or_else(|| org.to_string()),
        ),
        (
            "created_r2".to_string(),
            r2.map(|r| r.creado).unwrap_or(false).to_string(),
        ),
        (
            "r2_bucket".to_string(),
            r2.map(|r| r.bucket.clone()).unwrap_or_default(),
        ),
        (
            "created_worker".to_string(),
            worker.map(|w| w.creado).unwrap_or(false).to_string(),
        ),
        (
            "worker_url".to_string(),
            worker.map(|w| w.url.clone()).unwrap_or_default(),
        ),
        (
            "discord_channels".to_string(),
            discord
                .map(|d| {
                    d.canales
                        .iter()
                        .map(|(id, _)| id.clone())
                        .collect::<Vec<String>>()
                        .join(",")
                })
                .unwrap_or_default(),
        ),
        (
            "created_discord".to_string(),
            discord.map(|d| d.creado).unwrap_or(false).to_string(),
        ),
        (
            "tailscale_key_id".to_string(),
            tailscale.map(|t| t.id.clone()).unwrap_or_default(),
        ),
        (
            "created_tailscale".to_string(),
            tailscale.map(|t| t.creado).unwrap_or(false).to_string(),
        ),
        ("secrets".to_string(), "ninguno".to_string()),
    ];
    let dir = home.join(".local/share/prim");
    fs::create_dir_all(&dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
    let mut texto = String::from("{\n");
    for (clave, valor) in &campos {
        texto.push_str(&format!(
            "\"{clave}\": \"{}\",\n",
            valor.replace('\\', "\\\\").replace('"', "'")
        ));
    }
    texto.push_str("\"fin\": \"\"\n}\n");
    fs::write(dir.join("core.receipt.json"), texto)
        .map_err(|e| format!("no se pudo escribir el receipt: {e}"))?;
    Ok(())
}

/// Lee el receipt del Core.
fn leer_receipt(home: &Path) -> Option<Campos> {
    let dir = home.join(".local/share/prim");
    let texto = fs::read_to_string(dir.join("core.receipt.json")).ok()?;
    let campos: Campos = texto
        .lines()
        .filter_map(|linea| {
            let linea = linea.trim().trim_end_matches(',');
            let (clave, valor) = linea.split_once(':')?;
            let clave = clave.trim().trim_matches('"');
            let valor = valor.trim().trim_matches('"');
            if clave.is_empty() {
                return None;
            }
            Some((clave.to_string(), valor.to_string()))
        })
        .collect();
    Some(campos)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un HOME de prueba: los tests no tocan el del usuario.
    fn home_de_prueba(nombre: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("prim-core-{nombre}-{}", unico()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("home");
        dir
    }

    /// El archivo local de secretos se lee: los comentarios y las lineas
    /// vacias no cuentan, y las comillas se van.
    #[test]
    fn el_archivo_de_secretos_se_lee() {
        let dir = home_de_prueba("env");
        let archivo = dir.join(ARCHIVO_DE_SECRETOS);
        fs::write(
            &archivo,
            "# un comentario\nPRIM_CF_API_TOKEN=secreto\n\nPRIM_CF_ACCOUNT_ID=cuenta\nPRIM_MCP_URL=\"https://core/mcp\"\n",
        )
        .expect("escritura");
        let variables = leer_variables(&archivo);
        assert_eq!(
            variables.get("PRIM_CF_API_TOKEN").map(String::as_str),
            Some("secreto")
        );
        assert_eq!(
            variables.get("PRIM_CF_ACCOUNT_ID").map(String::as_str),
            Some("cuenta")
        );
        assert_eq!(
            variables.get("PRIM_MCP_URL").map(String::as_str),
            Some("https://core/mcp")
        );
        assert_eq!(variables.get("PRIM_COMENTARIO"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Escribir una variable reemplaza la suya y deja el resto del archivo
    /// como estaba: el archivo de los secretos no se pisa entero.
    #[test]
    fn escribir_una_variable_deja_el_resto() {
        let dir = home_de_prueba("escribe");
        let archivo = dir.join(ARCHIVO_DE_SECRETOS);
        fs::write(&archivo, "PRIM_CF_API_TOKEN=viejo\nOTRA=se queda\n").expect("escritura");
        escribir_variable(&archivo, "PRIM_CF_API_TOKEN", "nuevo").expect("variable");
        let texto = fs::read_to_string(&archivo).expect("lectura");
        assert!(texto.contains("PRIM_CF_API_TOKEN=nuevo"), "{texto}");
        assert!(!texto.contains("viejo"), "{texto}");
        assert!(texto.contains("OTRA=se queda"), "{texto}");
        // Y el archivo de los secretos es del usuario solamente.
        let permisos = fs::metadata(&archivo).expect("meta").permissions().mode() & 0o777;
        assert_eq!(permisos, 0o600, "{permisos:o}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// El JSON de las APIs se lee: los objetos, las listas y los textos.
    #[test]
    fn el_json_se_lee() {
        let valor =
            leer_json(r#"{"name":"acme","items":[{"name":"uno"},{"name":"dos"}],"ok":true}"#)
                .expect("json");
        assert_eq!(valor.texto("name"), Some("acme"));
        assert_eq!(valor.lista("items").len(), 2);
        assert_eq!(
            valor.con_texto("name", "dos").and_then(|v| v.texto("name")),
            Some("dos")
        );
        assert!(leer_json("{mal}").is_err());
    }

    /// El base64 del Basic de Tailscale.
    #[test]
    fn el_base64_es_el_de_todo_siempre() {
        assert_eq!(base64(b"id:secreto"), "aWQ6c2VjcmV0bw==");
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
    }

    /// Los canales salen de las variables o del Core: el archivo local tiene la
    /// palabra.
    #[test]
    fn los_canales_salen_de_las_variables() {
        let mut variables = BTreeMap::new();
        variables.insert(
            "PRIM_DISCORD_CHANNELS".to_string(),
            "app, web ,".to_string(),
        );
        assert_eq!(nombres_de_canales(&variables), vec!["app", "web"]);
    }

    /// El receipt dice lo que el instalador escribio, y ningun secreto.
    #[test]
    fn el_receipt_no_lleva_secretos() {
        let dir = home_de_prueba("receipt");
        let turso = Turso {
            creado: true,
            org: "acme".to_string(),
            base: "acme-core".to_string(),
            dsn: "libsql://acme-core-acme.turso.io".to_string(),
            token: "secreto-de-la-base".to_string(),
        };
        escribir_receipt(&dir, "acme", Some(&turso), None, None, None, None).expect("receipt");
        let campos = leer_receipt(&dir).expect("el receipt esta");
        assert_eq!(campo(&campos, "component"), "core");
        assert_eq!(campo(&campos, "org"), "acme");
        assert_eq!(campo(&campos, "turso_database"), "acme-core");
        assert_eq!(campo(&campos, "turso_org"), "acme");
        assert!(creado(&campos, "created_turso"));
        assert!(!creado(&campos, "created_r2"));
        let texto =
            fs::read_to_string(dir.join(".local/share/prim/core.receipt.json")).expect("lectura");
        assert!(!texto.contains("secreto-de-la-base"), "{texto}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Field scan finds quoted values, misses absent fields, and needs whole
    /// quoted keys ("at" must not match inside "installed_at").
    #[test]
    fn json_field_scans_receipt_fields() {
        let receipt = r#"{"key":"rig","profile":"dc1","installed_at_iso":"2026-11-03T10:00:00Z"}"#;
        assert_eq!(json_field(receipt, "profile").as_deref(), Some("dc1"));
        assert_eq!(
            json_field(receipt, "installed_at_iso").as_deref(),
            Some("2026-11-03T10:00:00Z")
        );
        assert_eq!(json_field(receipt, "at"), None);
        assert_eq!(json_field(receipt, "missing"), None);
        assert_eq!(json_field("", "profile"), None);
    }
}
