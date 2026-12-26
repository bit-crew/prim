---
name: memory
description: "El protocolo de memoria: el cuaderno compartido en el repositorio de la organizacion (memoria.jsonl) y el cuaderno local del agente de codigo (Engram). Consultar antes de explorar y publicar despues lo que es compartido. Cargar al empezar un trabajo y al cerrarlo."
tags: [memoria, engram, jsonl]
---

# Memoria

La memoria es lo que ya se sabe de antes: las decisiones, las convenciones y
los errores que ya se pagaron. Se consulta antes de explorar y se escribe
despues de trabajar.

## Las dos memorias

| | Quien la usa | Donde vive | Que hay |
|---|---|---|---|
| **La compartida** | los dos agentes | el repositorio de la organizacion (`memoria.jsonl`, en git) | lo que es de todos |
| **La local** | el agente de codigo | su maquina (Engram) | su trabajo, su historia, sus decisiones |

**El OAS solo tiene la compartida.** No instala nada: se conecta al Core por
MCP y consulta el cuaderno.

**El agente de codigo usa las dos.** Engram vive en su maquina —en el VPS— y
es lo que le da continuidad entre sesiones: lo que ya investigaste, lo que ya
decidiste, los errores que ya pagaste. Engram es su cuaderno: lo que escribe
ahi se queda ahi, y lo que es de todos lo publica al cuaderno del repo.

## El cuaderno compartido

El cuaderno es un archivo: `memoria.jsonl`, en el repositorio de la
organizacion, en git. Es append-only: una linea JSON por memoria y las lineas
no se reescriben.

```json
{"project": "<id del proyecto>", "kind": "decision|convencion|historial|traspaso", "title": "...", "content": "...", "tags": "...", "author": "<identidad>", "at": "<ISO8601>"}
```

No hay esquema y no hay migraciones: lo que no esta, no esta. El tipo es un
vocabulario cerrado: `decision`, `convencion`, `historial`, `traspaso`.

## Quien escribe y quien lee

| | Que hace | Como |
|---|---|---|
| **El agente de codigo** | escribe | hace append de la linea en su repo y commitea |
| **El OAS** | lee y escribe | consulta el cuaderno por el Core (`memory.query`) y publica con `memory.write` |

El agente de codigo escribe **en su maquina**, con las credenciales que ya
tiene del repo: no hay credenciales nuevas.

El Core **lee y escribe**: baja el archivo por la API de la plataforma
—github, gitlab o codeberg—, filtra por los proyectos de quien llama y busca
por texto. La respuesta dice de donde salio: el repo y la rama. El token lo
declara la organizacion (`gop.token`), con permisos 0600.

## La escritura

`memory.write` publica una memoria en el cuaderno. El Core hace append de la
linea y commitea por la misma API: baja el archivo con su sha, appendea la
linea y manda el archivo entero, en base64, en un commit.

El tipo es del vocabulario cerrado —`decision`, `convencion`, `historial`,
`traspaso`— y un tipo fuera de ese vocabulario se rechaza antes de escribir.

En GitHub y Codeberg el commit es un PUT sobre el archivo, con el sha del
anterior; en GitLab es un POST con el contenido crudo, en una accion del
commit. El cuaderno es append-only: lo que hay no se reescribe.

## La consulta

Una tool de consulta: `memory.query`. Devuelve las memorias que matchean con
el texto, con el repo y la rama de donde salieron.

El filtro lo aplica el Core, no el cliente: un agente ve el cuaderno entero
—pertenece a la organizacion— y una persona ve solo los proyectos donde
esta. Es la misma regla de los tickets.

## El protocolo

Antes de explorar, consultá la memoria: la local (Engram) para lo tuyo, y el
cuaderno compartido para lo que es de todos. Despues de un trabajo que dejo
algo aprendido, guardalo.

## Que se publica al cuaderno

Lo local se queda local. Al cuaderno va **lo que es compartido**, y solo eso:

- **La decision**: que se decidio y por que.
- **La convencion aprendida**: la que aplica a todo el proyecto.
- **El bloqueo levantado**: como se resolvio.
- **El traspaso**: lo que el otro agente tiene que saber para seguir.

El resumen es lo que queda consultable: se escribe una vez y despues sale del
cuaderno sin tokens.

## La regla

La memoria **nunca** reemplaza al Core como fuente de verdad de politicas,
contratos y estandares. Si una regla esta en el canon, se lee del canon: la
memoria es contexto, no autoridad.
