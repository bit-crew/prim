//! El servidor MCP de Prim: el Core, servido por MCP.
//!
//! Con `--stdio` —el default— habla JSON-RPC por la entrada y la salida
//! estándar; con `--http --puerto <n>` escucha en `127.0.0.1`. En los dos
//! casos avisa por stderr cómo se conecta: stdout es solo del protocolo.
//!
//! `--content <ruta>` lee las skills de un directorio, en vez de las
//! embebidas.

use std::path::PathBuf;
use std::process::ExitCode;

use prim_core::api::{http, mcp, skills, stdio};
use prim_core::domain::store;

/// El puerto por defecto del transporte HTTP.
const PUERTO_POR_DEFECTO: u16 = 8765;

/// Las opciones del servidor.
struct Opciones {
    /// `stdio` u `http`.
    modo: String,
    /// El puerto del transporte HTTP.
    puerto: u16,
    /// El directorio del contenido, si lo hay.
    contenido: Option<PathBuf>,
}

/// El uso del binario.
fn uso() -> String {
    "uso: prim-mcp [--stdio | --http [--puerto <n>]] [--content <ruta>]\n\
     \n\
     prim-mcp — el servidor MCP del Core de Prim.\n\
     \n\
     \x20 --stdio            JSON-RPC por stdin y stdout (el default)\n\
     \x20 --http             HTTP/1.1 en 127.0.0.1, en POST /mcp\n\
     \x20 --puerto <n>       el puerto del transporte HTTP (8765)\n\
     \x20 --content <ruta>   las skills se leen de un directorio, no de las embebidas"
        .to_string()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match ejecutar(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensaje) => {
            eprintln!("prim-mcp: {mensaje}");
            ExitCode::from(1)
        }
    }
}

/// Levanta el servidor.
fn ejecutar(args: &[String]) -> Result<(), String> {
    let opciones = parsear(args)?;
    let catalogo = match &opciones.contenido {
        Some(ruta) => skills::Catalogo::de_directorio(ruta)?,
        None => skills::Catalogo::embebido(),
    };
    let store = store::open()?;
    match opciones.modo.as_str() {
        "http" => {
            let escucha = http::escuchar(opciones.puerto)?;
            let direccion = escucha
                .local_addr()
                .map(|addr| addr.port())
                .unwrap_or(opciones.puerto);
            eprintln!(
                "prim-mcp: MCP por http en http://127.0.0.1:{direccion}{} (protocolo {})",
                http::RUTA,
                mcp::VERSION_PROTOCOLO
            );
            http::atender(&store, &catalogo, escucha)
        }
        _ => {
            eprintln!(
                "prim-mcp: MCP por stdio (protocolo {})",
                mcp::VERSION_PROTOCOLO
            );
            stdio::atender(&store, &catalogo)
        }
    }
}

/// Lee las opciones de la línea de comandos.
fn parsear(args: &[String]) -> Result<Opciones, String> {
    let mut modo = "stdio".to_string();
    let mut puerto = PUERTO_POR_DEFECTO;
    let mut contenido: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--stdio" => modo = "stdio".to_string(),
            "--http" => modo = "http".to_string(),
            "--puerto" | "--port" => {
                i += 1;
                let valor = args.get(i).ok_or_else(|| "falta el puerto".to_string())?;
                puerto = valor
                    .parse()
                    .map_err(|_| format!("puerto inválido: {valor}"))?;
            }
            "--content" => {
                i += 1;
                let valor = args
                    .get(i)
                    .ok_or_else(|| "falta la ruta del contenido".to_string())?;
                contenido = Some(PathBuf::from(valor));
            }
            "-h" | "--help" => {
                println!("{}", uso());
                std::process::exit(0);
            }
            otro => return Err(format!("argumento desconocido: {otro}\n\n{}", uso())),
        }
        i += 1;
    }
    Ok(Opciones {
        modo,
        puerto,
        contenido,
    })
}
