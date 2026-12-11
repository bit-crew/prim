//! `check_style` — verifica la **forma** de un texto, no su contenido.
//!
//! El estándar de estilo del harness (palabras sencillas y directas, sin
//! verborrrea, con menos conectores y frases cortas) se puede revisar en parte
//! de forma automática. Este binario lee un texto por la entrada estándar y
//! reporta lo que se puede comprobar sin juzgar el contenido.
//!
//! Contrato de salida:
//!
//! - Todo bien: código 0, sin salida.
//! - Errores: código 1, una línea por error en `stderr`, con prefijo
//!   `error: `.
//! - Avisos: código 0, una línea por aviso en `stderr`, con prefijo
//!   `aviso: `.
//!
//! Reglas que verifica:
//!
//! 1. Conectores dentro del máximo del idioma (por cada 100 palabras).
//! 2. Cero palabras de relleno.
//! 3. Cero modismos.
//! 4. Frases de hasta 20 palabras (los bloques de código y las filas de tabla
//!    no cuentan como prosa).
//! 5. La primera línea no arranca con un preámbulo.
//! 6. Sin emojis.
//! 7. Aviso (no error) si el texto pasa las 15 líneas.
//!
//! El idioma del texto se detecta por sus palabras funcionales. Para ampliar el
//! estándar alcanza con editar `lists.json`: se agrega el idioma con sus listas
//! de palabras y, si hace falta, su límite de conectores. El JSON va embebido
//! en el binario, así que no hay dependencias en runtime.

mod lists;
mod rules;
mod text;

use std::io::{self, Read};

fn main() {
    let mut skip_length = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--largo" => skip_length = true,
            "-h" | "--help" => {
                print_usage();
                return;
            }
            other => {
                eprintln!("error: argumento desconocido: {other}");
                print_usage();
                std::process::exit(2);
            }
        }
    }

    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("error: no se pudo leer la entrada estándar");
        std::process::exit(2);
    }

    let lists = lists::Lists::load();
    let findings = rules::check(&input, &lists, skip_length);

    for error in &findings.errors {
        eprintln!("error: {error}");
    }
    for warning in &findings.warnings {
        eprintln!("aviso: {warning}");
    }
    if !findings.errors.is_empty() {
        std::process::exit(1);
    }
}

/// Imprime cómo se usa el binario.
fn print_usage() {
    eprintln!(
        "check_style — verifica la forma de un texto, no su contenido.

Uso:
  check_style [--largo] < texto

  --largo   omite el aviso de longitud
  -h       muestra esta ayuda

Contrato:
  todo bien    salida 0, sin salida
  con errores  salida 1, una línea por error en stderr con prefijo \"error: \"
  con avisos   salida 0, una línea por aviso en stderr con prefijo \"aviso: \""
    );
}
