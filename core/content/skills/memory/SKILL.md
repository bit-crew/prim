---
name: memory
description: "El protocolo de memoria: la memoria compartida que sirve el Core y la memoria local del agente de codigo. Consultar antes de explorar y publicar despues lo que es compartido. Cargar al empezar un trabajo y al cerrarlo."
tags: [memoria, engram, turso]
---

# Memoria

La memoria es lo que ya se sabe de antes: las decisiones, las convenciones y
los errores que ya se pagaron. Se consulta antes de explorar y se escribe
despues de trabajar.

## Las dos memorias

| | Quien la usa | Donde vive | Que hay |
|---|---|---|---|
| **La compartida** | los dos agentes | el Core (Turso) | el resumen y el contexto compartido |
| **La local** | el agente de codigo | su maquina (Engram) | su trabajo, su historia, sus decisiones |

**El OAS solo tiene la del Core.** No instala nada: se conecta al Core por
MCP y recibe la memoria compartida.

**El agente de codigo usa las dos.** Engram vive en su maquina —en el VPS— y
es lo que le da continuidad entre sesiones: lo que ya investigated, lo que ya
decidiste, los errores que ya pagaste. Engram es su cuaderno: lo que escribe
ahi se queda ahi, y lo que es de todos lo publica al Core.

## Las operaciones del Core

La memoria compartida es un servicio del Core, en Rust, por MCP. Son cinco
operaciones:

| Operacion | Que hace |
|---|---|
| `memory.remember` | Guarda una memoria y devuelve su id (`M-001`) |
| `memory.recall` | Busca por texto y devuelve lo que matchea |
| `memory.list` | Lista las memorias de un ambito, de la mas nueva a la mas vieja |
| `memory.publish` | Publica una memoria propia en el ambito compartido del proyecto |
| `memory.forget` | Olvida una memoria: la saca de la base |

Cada memoria tiene un tipo —`decision`, `convencion`, `historial` o
`traspaso`—, un titulo, el texto y unas etiquetas.

## Los ambitos

El ambito lo decide el Core, segun quien llama. No es algo que el cliente
pida:

| Ambito | Que es |
|---|---|
| `project:<id>` | lo compartido del proyecto: lo que ven el OAS y el agente de codigo |
| `agent:<id>` | lo privado de un agente: nadie mas lo lee |

**Nadie lee el ambito de otro agente.** Si se pide uno que no es propio, el
Core lo rechaza y dice por que. El `memory.publish` es la unica puerta de
salida: sube una memoria propia al ambito del proyecto, sin copiarla.

## El protocolo

Antes de explorar, consultá la memoria: la local (Engram) para lo tuyo, y la
del Core para lo que es de todos. Despues de un trabajo que dejo algo
aprendido, guardalo.

## Que se publica al Core

Lo local se queda local. Al Core va **lo que es compartido**, y solo eso:

- **La decision**: que se decidio y por que.
- **La convencion aprendida**: la que aplica a todo el proyecto.
- **El bloqueo levantado**: como se resolvio.
- **El traspaso**: lo que el otro agente tiene que saber para seguir.

El resumen es lo que queda consultable: se escribe una vez y despues sale de
la base sin tokens.

## La regla

La memoria **nunca** reemplaza al Core como fuente de verdad de politicas,
contratos y estandares. Si una regla esta en el canon, se lee del canon: la
memoria es contexto, no autoridad.
