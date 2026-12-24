//! El servidor MCP de Prim: el Core, servido por MCP.
//!
//! Con `--stdio` —el default— habla JSON-RPC por la entrada y la salida
//! estándar; con `--http --puerto <n>` escucha en `127.0.0.1`. En los dos
//! casos avisa por stderr cómo se conecta: stdout es solo del protocolo.
//!
//! `--content <ruta>` lee las skills de un directorio, en vez de las
//! embebidas.
//!
//! `--install-skills <dir>` no levanta el servidor: escribe las skills del
//! canon en `<dir>` y lista lo que escribio. Es la segunda entrega del canon:
//! la primera es el MCP; esta es la copia que instala el harness en el
//! runtime, hecha desde el Core y no a mano.
//!
//! `--config` no levanta el servidor tampoco: muestra la configuracion de la
//! organizacion (la capa de la empresa) y la valida contra las garantias del
//! canon. Sale con codigo 1 si la configuracion contradice una garantia.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use prim_core::api::{http, mcp, skills, stdio};
use prim_core::config;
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
    /// El directorio donde se instalan las skills del canon, si lo hay.
    instalar_skills: Option<PathBuf>,
    /// Si hay que mostrar la configuracion de la organizacion.
    mostrar_config: bool,
    /// El archivo de la organizacion, si lo dice la linea de comandos.
    archivo_config: Option<PathBuf>,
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
     \x20 --content <ruta>   las skills se leen de un directorio, no de las embebidas\n\
     \x20 --install-skills <dir>  escribe las skills del canon en <dir> y las lista\n\
     \x20 --config          muestra la configuracion de la organizacion y la valida\n\
     \x20 --org-config <ruta>  el archivo de la organizacion (PRIM_ORG_CONFIG)"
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
    if let Some(destino) = &opciones.instalar_skills {
        return instalar_skills(&catalogo, destino);
    }
    if opciones.mostrar_config {
        return mostrar_config(opciones.archivo_config.as_deref());
    }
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

/// Escribe las skills del canon en un directorio.
///
/// Los bytes son los que el Core sirve: el digest que anuncia el MCP es el
/// del archivo instalado. Cada skill se escribe en su carpeta, y lo que habia
/// de antes se borra: la copia del canon no arrastra archivos viejos.
///
/// Por stdout sale el nombre de cada skill escrita, una por linea: el que
/// instala el runtime usa esa lista para saber que dejo en disco.
fn instalar_skills(catalogo: &skills::Catalogo, destino: &Path) -> Result<(), String> {
    std::fs::create_dir_all(destino)
        .map_err(|e| format!("no se pudo crear {}: {e}", destino.display()))?;
    for skill in catalogo.skills() {
        let carpeta = destino.join(&skill.nombre);
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta)
            .map_err(|e| format!("no se pudo crear {}: {e}", carpeta.display()))?;
        for archivo in &skill.archivos {
            let path = carpeta.join(&archivo.ruta);
            if let Some(padre) = path.parent() {
                std::fs::create_dir_all(padre)
                    .map_err(|e| format!("no se pudo crear {}: {e}", padre.display()))?;
            }
            std::fs::write(&path, &archivo.bytes)
                .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
        }
        println!("{}", skill.nombre);
    }
    Ok(())
}

/// Muestra la configuracion de la organizacion y la valida.
///
/// La configuracion effective es la que se lee (el archivo que dice
/// `PRIM_ORG_CONFIG`, o el de siempre) y la que valida el Core contra las
/// garantias del canon. Cada rechazo dice que garantia se rompio.
fn mostrar_config(archivo: Option<&Path>) -> Result<(), String> {
    let ruta = match archivo {
        Some(path) => Some(path.to_path_buf()),
        None => config::ruta(),
    };
    let config = match archivo {
        Some(path) => match config::leer(path) {
            Ok(config) => config,
            Err(mensaje) => {
                eprintln!("prim-mcp: {mensaje}");
                return Err("la configuracion de la organizacion no se pudo leer".to_string());
            }
        },
        None => match config::cargar() {
            Ok(config) => config,
            Err(mensaje) => {
                eprintln!("prim-mcp: {mensaje}");
                return Err("la configuracion de la organizacion no se pudo leer".to_string());
            }
        },
    };
    let rechazos = config.validar();
    match &ruta {
        Some(path) => println!("archivo: {}", path.display()),
        None => println!("archivo: sin configuracion"),
    }
    println!("organizacion: {}", config.org);
    println!(
        "roles: {} | equipos: {} | proyectos: {} | skills propias: {}",
        config.roles.len(),
        config.teams.len(),
        config.projects.len(),
        config.skills.names.len()
    );
    match config.steering() {
        Some(steering) => println!("steering: {steering}"),
        None => println!("steering: (el del harness)"),
    }
    println!(
        "tema: {}",
        if config.theme.is_some() {
            "empresa"
        } else {
            "canon"
        }
    );
    if rechazos.is_empty() {
        println!("validacion: pass");
        return Ok(());
    }
    println!("validacion: fail");
    for rechazo in &rechazos {
        println!("  - {}", rechazo.mensaje());
    }
    Err(format!(
        "la configuracion contradice {} garantia(s) del canon",
        rechazos.len()
    ))
}

/// Lee las opciones de la línea de comandos.
fn parsear(args: &[String]) -> Result<Opciones, String> {
    let mut modo = "stdio".to_string();
    let mut puerto = PUERTO_POR_DEFECTO;
    let mut contenido: Option<PathBuf> = None;
    let mut instalar_skills: Option<PathBuf> = None;
    let mut mostrar_config = false;
    let mut archivo_config: Option<PathBuf> = None;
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
            "--install-skills" => {
                i += 1;
                let valor = args
                    .get(i)
                    .ok_or_else(|| "falta el directorio de instalacion".to_string())?;
                instalar_skills = Some(PathBuf::from(valor));
            }
            "--config" => mostrar_config = true,
            "--org-config" => {
                i += 1;
                let valor = args
                    .get(i)
                    .ok_or_else(|| "falta el archivo de la organizacion".to_string())?;
                archivo_config = Some(PathBuf::from(valor));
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
        instalar_skills,
        mostrar_config,
        archivo_config,
    })
}
