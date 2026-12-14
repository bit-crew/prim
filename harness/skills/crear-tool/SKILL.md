---
name: crear-tool
description: >-
  Como se hace una tool del harness: el esqueleto de un binario, como se
  registra, como se prueba y como se publica. Usar cuando hay que crear una
  tool nueva, o cambiar una que ya existe.
tags: [tools, binarios, harness, rust]
allowed-tools: [Read, Write, Edit, Glob, Grep, Bash]
---

# Crear una tool

Una tool del harness es **un binario chico que hace una cosa**. No es una
libreria, no es un servicio, no es un plugin: es un `main.rs` que sale con
codigo 0 cuando todo esta bien y con codigo distinto de 0 cuando algo
falla, escribiendo el motivo en `stderr`.

## Antes de escribir: la forma

Una tool se hace **una sola vez y la consumen todos los que la necesitan**.
Si dos agentes la necesitan, es la misma tool: no se hace una por agente.

Antes de crear una, respondé estas tres. Si alguna tiene varias respuestas
razonables, **preguntale a la persona** en vez de elegir:

1. **¿Una tool o varias?** Si varios agentes la usan, es una. Solo se
   separan cuando el trabajo es distinto, no cuando el consumidor es distinto.
2. **¿Que la consume el harness o el repo?** Las tools del harness viven en
   `harness/tools/` y se publican en el release. Las de un repo viven en el
   repo. No son lo mismo.
3. **¿Que hace que no exista todavia?** Si la respuesta es "que el otro no
   la tiene", no hay tool: hay que compartir la que ya existe.

La forma es decision de la persona cuando tiene dos respuestas validas.
Asumirla es el error que mas caro sale.

## El esqueleto

Una tool son tres archivos y nada mas:

```
harness/tools/<nombre>/
├── Cargo.toml
├── lists.json      (solo si el verificador necesita listas)
└── src/main.rs
```

El `Cargo.toml` es el de cualquier tool del harness:

```toml
[package]
name = "mi_tool"
version = "0.1.0"
edition = "2021"
description = "Que hace, en una linea"
license = "MIT"

[[bin]]
name = "mi_tool"
path = "src/main.rs"

[dependencies]
```

## El `main.rs`

Tres reglas, y son las que hacen que la tool sea una tool:

1. **Un archivo, plano.** Sin modulos, sin `lib.rs`, sin capas. Si el
   `main.rs` pasa de unas 400 lineas, la tool hace demasiado: partida en dos.
2. **El codigo de salida es el contrato.** `0` es exito. Cualquier otro es
   fallo, y el motivo va a `stderr`, una linea por error. La stdout es para
   el resultado que el agente lee.
3. **Sin estado.** La tool lee sus argumentos y su entorno, y escribe su
   resultado. Si necesita recordar algo entre llamadas, ese algo es un
   archivo o una base, no memoria del proceso.

```rust
//! mi_tool — que hace, en una linea.

use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// El trabajo: lo que puede fallar vuelve como error.
fn run() -> Result<(), String> {
    // ...
    Ok(())
}
```

## Registrarla

Una tool que no esta en el manifest no se instala. En
`harness/manifest.toml`:

```toml
[[tools]]
id = "mi_tool"
scope = "common"
asset = "mi_tool"
```

El `scope` decide quien la recibe: `common` va a todos, `cag` solo al
agente de codigo, `oas` solo al asistente. El `asset` es el nombre del
binario en el release.

La skill que la usa se declara aparte, en `[[skills]]`, con su `scope`.

## Probarla

Los tests van en el mismo `main.rs`, en un modulo `#[cfg(test)]`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_que_se_prueba() {
        assert_eq!(algo("entrada"), "salida");
    }
}
```

La regla: **test primero**. El test falla porque la funcion todavia no
existe, recien despues la escribis. Un test que verifica el efecto, no la
forma.

Lo que hay que probar es lo que el usuario ve: el codigo de salida, la
salida exacta y el error exacto. Un test que solo mira que no se rompa no
prueba nada.

## Verificarla antes de entregarla

```sh
cargo fmt --all
cargo clippy --workspace -- -D warnings
cargo test --workspace
./target/debug/check_skill harness/skills/<la-skill-que-la-usa>
```

El `check_skill` es para las skills, no para las tools: una tool no tiene
frontmatter. Lo que la tool tiene que pasar es el gate del repo
(`cargo run -- check --strict`).

## Publicarla

La tool se publica en el release, como binario por plataforma, con su
`.sha256` al lado. El manifiesto del release tiene que llevar el set
completo para esa plataforma: una tool faltante es un release roto, y el
instalador falla cuando falta.

## Lo que NO hace una tool

- **No es un servicio.** No escucha en un puerto, no tiene daemon.
- **No muta el host.** Una tool lee y escribe lo suyo; si necesita tocar el
  host, eso lo decide la persona.
- **No es un framework.** No trae plugin, ni registro, ni configuracion.
- **No duplica lo que ya existe.** Antes de escribir, mira
  `harness/tools/`: hay cinco, y cubren estilo, formato de skills, PDFs,
  embeddings y busqueda.
