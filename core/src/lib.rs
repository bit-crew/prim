//! Prim Core: la lógica de dominio de Prim, sin el harness ni los agentes.
//!
//! Acá vive lo que Prim sabe y puede hacer: la base de datos, los esquemas,
//! los tickets, el roster, el conocimiento —los documentos—, la memoria
//! compartida y la traza de peticiones. Las interfaces —el CLI, y más adelante
//! el MCP y el HTTP— lo invocan: ninguna reimplementa la lógica.
//!
//! El Core no depende del runtime, del protocolo ni de la memoria: se puede
//! usar sin un LLM.
//!
//! `config` es la capa de la empresa: su configuracion (los roles, los
//! equipos, los proyectos y el tema visual), leida y validada contra las
//! garantias del canon.

// La extracción de los documentos (AnyDoc) es parte del dominio: la reexporta
// el Core para que las interfaces no dependan de ella.
pub use anydoc;

pub mod api;
pub mod config;
pub mod domain;
