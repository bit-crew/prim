//! La superficie de Prim: el MCP y sus transportes.
//!
//! El núcleo del protocolo (`mcp`) es puro: una petición entra, una respuesta
//! sale. Los transportes (`stdio`, `http`) son las puertas: el mismo
//! manejador, la misma base y el mismo contenido.

pub mod mcp;
pub mod skills;

// Los transportes nativos: el Worker no tiene sockets ni entrada estándar.
// Su transporte es el `fetch` del runtime, que va por el dominio.
#[cfg(not(target_arch = "wasm32"))]
pub mod http;
#[cfg(not(target_arch = "wasm32"))]
pub mod stdio;
