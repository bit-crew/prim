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
decidiste, los errores que ya pagaste.

## El protocolo

Antes de explorar, consultá la memoria: la local (Engram) para lo tuyo, y la
del Core para lo que es de todos. Después de un trabajo que dejó algo
aprendido, guardalo.

## Qué se publica al Core

Lo local se queda local. Al Core va **lo que es compartido**, y solo eso:

- **La decisión**: qué se decidió y por qué.
- **La convención aprendida**: la que aplica a todo el proyecto.
- **El bloqueo levantado**: cómo se resolvió.
- **El traspaso**: lo que el otro agente tiene que saber para seguir.

El resumen es lo que queda consultable: se escribe una vez y después sale de
la base sin tokens.

## La regla

La memoria **nunca** reemplaza al Core como fuente de verdad de políticas,
contratos y estándares. Si una regla está en el canon, se lee del canon: la
memoria es contexto, no autoridad.
