//! El dominio de Prim: la base, los esquemas y las reglas.
//!
//! - `store`: la base (SQLite local o Turso) y los helpers del tiempo y del
//!   hash.
//! - `schema`: los esquemas y su aplicación.
//! - `tickets`: la máquina de estados, los permisos y la política.
//! - `ticket_store`: la base de los tickets y el roster.
//! - `requests`: la traza de peticiones.

pub mod requests;
pub mod schema;
pub mod store;
pub mod ticket_store;
pub mod tickets;
