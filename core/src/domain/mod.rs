//! El dominio de Prim: la base, los esquemas y las reglas.
//!
//! - `store`: la base (SQLite local o Turso) y los helpers del tiempo y del
//!   hash.
//! - `schema`: los esquemas y su aplicación.
//! - `tickets`: la máquina de estados, los permisos y la política.
//! - `ticket_store`: la base de los tickets y el roster.
//! - `conocimiento`: los documentos: la ingesta, la versión, la búsqueda y
//!   el render.
//! - `roster`: las escrituras de la identidad: las personas, los proyectos y
//!   los equipos.
//! - `memoria`: la memoria compartida: el cuaderno del repositorio de la
//!   organizacion, la consulta y el filtro por proyectos.
//! - `requests`: la traza de peticiones.

pub mod conocimiento;
pub mod memoria;
pub mod requests;
pub mod roster;
pub mod schema;
pub mod store;
pub mod ticket_store;
pub mod tickets;
