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
//!
//! `--conexion` no levanta el servidor tampoco: imprime el paquete de
//! conexion —el endpoint, el transporte y el token— en el formato que leen
//! los clientes MCP, comentado para una persona.

// En el Worker este binario no corre: lo que queda sin uso no es un error.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::process::ExitCode;

use prim_core::api::skills;
#[cfg(not(target_arch = "wasm32"))]
use prim_core::api::{http, mcp, stdio};
use prim_core::config;
#[cfg(not(target_arch = "wasm32"))]
use prim_core::domain::store;

/// El puerto por defecto del transporte HTTP.
const PUERTO_POR_DEFECTO: u16 = 8765;

/// La variable que dice la URL del endpoint del Core.
const VARIABLE_URL: &str = "PRIM_MCP_URL";

/// La variable que dice el token de acceso al Core.
const VARIABLE_TOKEN: &str = "PRIM_MCP_TOKEN";

/// El transporte que habla el Core.
const TRANSPORTE: &str = "streamable-http";

/// El marcador del token que todavia no esta.
const MARCADOR_TOKEN: &str = "<PRIM_MCP_TOKEN>";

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
    /// Si hay que imprimir el paquete de conexion.
    mostrar_conexion: bool,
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
     \x20 --conexion      imprime el paquete de conexion para un cliente MCP\n\
     \x20 --config          muestra la configuracion de la organizacion y la valida\n\
     \x20 --org-config <ruta>  el archivo de la organizacion (PRIM_ORG_CONFIG)"
        .to_string()
}

#[cfg(not(target_arch = "wasm32"))]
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

/// El servidor MCP del Worker no es este binario.
///
/// Acá no hay sockets ni entrada estándar: el runtime del Worker atiende el
/// protocolo por el `fetch`, desde el modulo wasm (`core/deploy/worker`).
/// Este binario es del host.
#[cfg(target_arch = "wasm32")]
fn main() {}

/// Levanta el servidor.
#[cfg(not(target_arch = "wasm32"))]
fn ejecutar(args: &[String]) -> Result<(), String> {
    let opciones = parsear(args)?;
    let catalogo = match &opciones.contenido {
        Some(ruta) => skills::Catalogo::de_directorio(ruta)?,
        None => skills::Catalogo::embebido(),
    };
    if let Some(destino) = &opciones.instalar_skills {
        return instalar_skills(&catalogo, destino);
    }
    if opciones.mostrar_conexion {
        return mostrar_conexion();
    }
    if opciones.mostrar_config {
        return mostrar_config(opciones.archivo_config.as_deref());
    }
    let store = prim_core::bloquear(store::open())?;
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

/// Imprime el paquete de conexion al Core.
///
/// El paquete tiene lo que necesita un cliente MCP: el endpoint del Core, el
/// transporte y el token. La URL y el token vienen del ambiente: la URL se
/// puede pasar por argumento, pero el token no viaja por argv.
///
/// Sin token, el paquete sale con el marcador: la persona lo completa.
fn mostrar_conexion() -> Result<(), String> {
    let Some(url) = std::env::var(VARIABLE_URL)
        .ok()
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
    else {
        return Err(format!(
            "falta {VARIABLE_URL}: la URL del endpoint del Core (con el /mcp al final)"
        ));
    };
    let token = std::env::var(VARIABLE_TOKEN)
        .ok()
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty());
    if token.is_none() {
        eprintln!("prim-mcp: {VARIABLE_TOKEN} no esta definido: el token sale como marcador.");
    }
    println!(
        "{}",
        paquete_de_conexion(&url, token.as_deref().unwrap_or(MARCADOR_TOKEN))
    );
    Ok(())
}

/// El paquete de conexion: la configuracion que leen los clientes MCP.
///
/// El bloque del final es el que se pega: JSON valido, con el servidor
/// `prim`. Los comentarios van arriba, para la persona que lo pega: el
/// bloque no lleva comentarios porque JSON no los admite.
fn paquete_de_conexion(url: &str, token: &str) -> String {
    let configuracion = serde_json::json!({
        "mcpServers": {
            "prim": {
                "type": "http",
                "url": url,
                "headers": {
                    "Authorization": format!("Bearer {token}"),
                },
            }
        }
    });
    format!(
        "# El paquete de conexion al Core de Prim.\n\
         #\n\
         # Pegalo en la configuracion MCP de tu cliente (Pi, Claude, Muse, Grok).\n\
         #\n\
         # endpoint:   {url}\n\
         # transporte: {TRANSPORTE}\n\
         # token:      la cabecera Authorization, con el valor de {VARIABLE_TOKEN}\n\
         #\n\
         # El OAS no instala nada: con esta conexion alcanza. Lo que el Core\n\
         # sirve —el canon, las operaciones y la memoria compartida— llega por aca.\n\
         #\n\
         # Algunos clientes escriben el transporte como \"streamable-http\" en vez\n\
         # de \"http\": es lo mismo.\n\
         {configuracion}\n",
        url = url,
        configuracion =
            serde_json::to_string_pretty(&configuracion).unwrap_or_else(|_| "{}".to_string()),
    )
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
    // Los canales: uno por proyecto. El instalador del Core los crea en el
    // servidor de Discord, asi que el CLI los lee de aca y no de otro lado.
    let canales: Vec<&str> = config.projects.iter().map(|p| p.id.as_str()).collect();
    println!("canales: {}", canales.join(", "));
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
    let mut mostrar_conexion = false;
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
            "--conexion" => mostrar_conexion = true,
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
        mostrar_conexion,
        archivo_config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El paquete tiene el endpoint, el transporte y el token.
    #[test]
    fn el_paquete_tiene_el_endpoint_el_transporte_y_el_token() {
        let texto = paquete_de_conexion("https://core.example/mcp", "secreto");
        assert!(texto.contains("https://core.example/mcp"), "{texto}");
        assert!(texto.contains(TRANSPORTE), "{texto}");
        assert!(texto.contains("Bearer secreto"), "{texto}");
    }

    /// El bloque que se pega es JSON valido: los comentarios van aparte.
    #[test]
    fn el_bloque_del_cliente_es_json_valido() {
        let texto = paquete_de_conexion("https://core.example/mcp", "secreto");
        let (_, bloque) = texto.split_once("\n{").expect("el bloque del cliente");
        let valor: serde_json::Value =
            serde_json::from_str(&format!("{{{bloque}")).expect("json valido");
        assert_eq!(
            valor["mcpServers"]["prim"]["url"],
            serde_json::json!("https://core.example/mcp")
        );
        assert_eq!(
            valor["mcpServers"]["prim"]["headers"]["Authorization"],
            serde_json::json!("Bearer secreto")
        );
    }

    /// Sin token, el paquete sale con el marcador: la persona lo completa.
    #[test]
    fn sin_token_sale_el_marcador() {
        let texto = paquete_de_conexion("https://core.example/mcp", MARCADOR_TOKEN);
        assert!(texto.contains(MARCADOR_TOKEN), "{texto}");
    }
}
