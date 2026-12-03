//! `visual` — el material visual del harness, sin gastar tokens.
//!
//! Hace tres cosas:
//!
//! - `visual theme` — el theme que aplica en el directorio actual.
//! - `visual render <archivo.d2>` — dibuja con D2 y deja el SVG con los
//!   colores del theme, listo para verse en claro y en oscuro.
//! - `visual check <archivo.svg>` — revisa que el material visual cumpla el
//!   estándar: colores del theme, sin sombras ni degradados, fuente
//!   embebida y etiquetas de hasta tres palabras.
//!
//! Contrato de salida: igual que el resto de los verificadores del harness.
//! Todo bien, código 0 y sin salida. Errores, código 1 y una línea `error: `
//! por problema en `stderr`. Avisos, código 0 y una línea `aviso: `.

use visual::chart::parse_csv;

use visual::check::check as check_material;
use visual::doc::markdown_to_html;
use visual::render::render;
use visual::theme::Theme;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("theme") => command_theme(),
        Some("render") => command_render(&args[1..]),
        Some("check") => command_check(&args[1..]),
        Some("chart") => command_chart(&args[1..]),
        Some("md") => command_md(&args[1..]),
        Some("-h") | Some("--help") | None => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: comando desconocido: {other}");
            print_usage();
            ExitCode::from(2)
        }
    }
}

/// Imprime el theme que aplica en el directorio actual.
fn command_theme() -> ExitCode {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, path) = Theme::resolve(&cwd);
    match serde_yaml::to_string(&theme) {
        Ok(yaml) => {
            println!(
                "# {}",
                path.unwrap_or_else(|| PathBuf::from("default del harness"))
                    .display()
            );
            println!("{yaml}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: no se pudo imprimir el theme: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Dibuja un diagrama con el theme aplicado.
fn command_render(args: &[String]) -> ExitCode {
    let Some(input) = args.first().map(PathBuf::from) else {
        eprintln!("error: falta el archivo .d2");
        return ExitCode::from(2);
    };
    let output = output_path(&input, args);

    let d2_bin = match find_in_path("d2") {
        Some(path) => path,
        None => {
            eprintln!(
                "error: d2 no está instalado; el harness lo instala como herramienta de sus skills"
            );
            return ExitCode::FAILURE;
        }
    };

    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, theme_path) = Theme::resolve(&cwd);
    let font = theme.font_file(theme_path.as_deref());

    match render(&d2_bin, &input, &output, &theme, font.as_deref()) {
        Ok(()) => {
            println!("{}", output.display());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Revisa un SVG contra el estándar.
fn command_check(args: &[String]) -> ExitCode {
    let Some(input) = args.first().map(PathBuf::from) else {
        eprintln!("error: falta el archivo .svg");
        return ExitCode::from(2);
    };
    let svg = match std::fs::read_to_string(&input) {
        Ok(svg) => svg,
        Err(e) => {
            eprintln!("error: no se pudo leer {}: {e}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, _) = Theme::resolve(&cwd);
    let findings = check_material(&svg, &theme);
    for error in &findings.errors {
        eprintln!("error: {error}");
    }
    for warning in &findings.warnings {
        eprintln!("aviso: {warning}");
    }
    if findings.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// La salida del render: el argumento `-o`, o el `.d2` con `.svg`.
fn output_path(input: &Path, args: &[String]) -> PathBuf {
    if let Some(index) = args.iter().position(|a| a == "-o") {
        if let Some(path) = args.get(index + 1) {
            return PathBuf::from(path);
        }
    }
    input.with_extension("svg")
}

/// Busca un binario en el PATH.
fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Dibuja un gráfico HTML nativo desde un CSV de dos columnas.
fn command_chart(args: &[String]) -> ExitCode {
    let Some(input) = args.first().map(PathBuf::from) else {
        eprintln!("error: falta el archivo .csv");
        return ExitCode::from(2);
    };
    let title = args
        .iter()
        .position(|a| a == "--title")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| "Gráfico".to_string());
    let output = match args.iter().position(|a| a == "-o") {
        Some(index) => match args.get(index + 1) {
            Some(path) => PathBuf::from(path),
            None => {
                eprintln!("error: falta el archivo de salida");
                return ExitCode::from(2);
            }
        },
        None => input.with_extension("html"),
    };

    let data = match std::fs::read_to_string(&input) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("error: no se pudo leer {}: {e}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let rows = parse_csv(&data);
    if rows.is_empty() {
        eprintln!("error: el CSV no tiene datos (etiqueta,valor por línea)");
        return ExitCode::FAILURE;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, _) = Theme::resolve(&cwd);
    let html = visual::chart::render_html(&rows, &theme, &title);
    match std::fs::write(&output, html) {
        Ok(()) => {
            println!("{}", output.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: no se pudo escribir {}: {e}", output.display());
            ExitCode::FAILURE
        }
    }
}

/// Convierte un Markdown en una página HTML con el theme.
fn command_md(args: &[String]) -> ExitCode {
    let Some(input) = args.first().map(PathBuf::from) else {
        eprintln!("error: falta el archivo .md");
        return ExitCode::from(2);
    };
    let title = args
        .iter()
        .position(|a| a == "--title")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| {
            input
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Documento".to_string())
        });
    let output = match args.iter().position(|a| a == "-o") {
        Some(index) => match args.get(index + 1) {
            Some(path) => PathBuf::from(path),
            None => {
                eprintln!("error: falta el archivo de salida");
                return ExitCode::from(2);
            }
        },
        None => input.with_extension("html"),
    };
    let markdown = match std::fs::read_to_string(&input) {
        Ok(markdown) => markdown,
        Err(e) => {
            eprintln!("error: no se pudo leer {}: {e}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (theme, _) = Theme::resolve(&cwd);
    let html = markdown_to_html(&markdown, &theme, &title);
    match std::fs::write(&output, html) {
        Ok(()) => {
            println!("{}", output.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: no se pudo escribir {}: {e}", output.display());
            ExitCode::FAILURE
        }
    }
}

/// Imprime cómo se usa el binario.
fn print_usage() {
    eprintln!(
        "visual — el material visual del harness.

Uso:
  visual theme                      el theme que aplica en este directorio
  visual render <archivo.d2> [-o salida.svg]
  visual check <archivo.svg>
  visual chart <archivo.csv> [-o salida.html] [--title \"Titulo\"]
  visual md <archivo.md> [-o salida.html] [--title \"Titulo\"]

Contrato:
  todo bien    salida 0, sin salida
  con errores  salida 1, una línea por error en stderr con prefijo \"error: \"
  con avisos   salida 0, una línea por aviso en stderr con prefijo \"aviso: \""
    );
}
