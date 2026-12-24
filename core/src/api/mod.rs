//! La superficie de Prim: el MCP y sus transportes.
//!
//! El núcleo del protocolo (`mcp`) es puro: una petición entra, una respuesta
//! sale. Los transportes (`stdio`, `http`) son las puertas: el mismo
//! manejador, la misma base y el mismo contenido.

pub mod http;
pub mod mcp;
pub mod skills;
pub mod stdio;
