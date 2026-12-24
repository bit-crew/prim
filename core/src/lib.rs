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
#[cfg(not(target_arch = "wasm32"))]
pub use anydoc;

// En el Worker no hay sistema de archivos: no hay documento que extraer. El
// dominio llama a `anydoc::to_markdown` siempre, asi que el modulo existe con
// la misma forma y dice, en vez de dejar al llamador con una surprise.
#[cfg(target_arch = "wasm32")]
pub mod anydoc {
    /// El error de la extracción en el Worker: no hay archivos.
    #[derive(Debug)]
    pub struct Error;

    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("en el Worker no hay archivos: la extracción de documentos no aplica")
        }
    }

    impl std::error::Error for Error {}

    /// La extracción de un documento: en el Worker no hay de donde.
    pub fn to_markdown(_path: impl AsRef<std::path::Path>) -> Result<String, Error> {
        Err(Error)
    }
}

pub mod api;
pub mod config;
pub mod domain;
