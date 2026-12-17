---
name: ticket
description: "El contrato entre el OAS que define y el CAG que ejecuta: los estados, quién puede hacer cada transición, la versión con su hash y los comandos exactos. Cargar cuando aparece un ticket, hay que crear uno, o hay que moverlo."
tags: [ticket, contrato, flujo]
---

# Ticket

Un ticket es el **contrato** entre el OAS, que define, y el CAG, que ejecuta.
Quien ejecuta trabaja contra una versión concreta: el contrato no se toca
mientras corre.

El ticket es el único disparador del trabajo entre actores. Lo que se resuelve
en el chat no lleva ticket.

## El contrato

**Obligatorios.** Título (qué se hace, concreto), problema o necesidad,
resultado esperado, alcance, fuera de alcance y criterios de aceptación. Cada
criterio con su comprobación: un comando, una prueba o una evidencia. Un
criterio sin comprobación no es un criterio.

**Opcionales.** Contexto y evidencia, restricciones, dependencias, decisiones
pendientes, información técnica y referencias.

**Metadatos.** Tipo (`codigo`, `infra`, `investigacion`, `gestion`,
`persona`), ejecutor (`persona`, `oas`, `cag`), estado, versión, riesgo
(`bajo`, `medio`, `alto`, con si es reversible), origen, vínculos y bloqueos
activos.

La plantilla está en `assets/plantilla.md`. La versión vigente va arriba; el
historial de cambios, al final.

## La escalera del intake

Un ticket se crea solo cuando hay traspaso o cuando el trabajo tiene que
quedar registrado. La escalera viene de `task.md` (sección 1) y se para en el
primer "sí":

1. ¿Se resuelve ahora en el chat? → responder, sin ticket.
2. ¿Ya existe un ticket o borrador igual? → completarlo con lo nuevo.
3. ¿Es un paso simple para una persona (ej. agregar un rol IAM)? → mensaje de
   chat.
4. ¿Requiere traspaso o debe persistir? → crear el borrador.

## Los estados

| De | A | Quién | Condición |
|---|---|---|---|
| `DRAFT` | `NEEDS_INFO` | OAS | Falta información |
| `NEEDS_INFO` | estado del que venía (`DRAFT`) | OAS | Recogió la información y actualizó el ticket |
| `DRAFT` | `APPROVED` | persona | Es necesario y no está duplicado |
| `APPROVED` | `READY` | OAS | Definición completa y ejecutor asignado |
| `READY` | `IN_PROGRESS` | ejecutor | Toma una versión concreta |
| `IN_PROGRESS` | `BLOCKED` | ejecutor | Bloqueo total |
| `BLOCKED` | `IN_PROGRESS` | OAS | Resuelto y autorizado |
| `IN_PROGRESS` | `IN_REVIEW` | ejecutor | Entrega presentada |
| `IN_REVIEW` | `IN_PROGRESS` | OAS o persona | Pide cambios |
| `IN_REVIEW` | `DONE` | automático | La entrega se integró |
| cualquiera | `CANCELLED` | OAS o persona | Ya no se hará |

`READY` exige: sin decisiones pendientes, criterios verificables, ejecutor
asignado y permisos compatibles.

Cada ejecutor solo recibe tickets `READY` cuyo ejecutor sea él: el CAG solo
toma los de CAG.

## Los permisos

- **OAS**: crear, editar, versionar, aprobar (según la política) y asignar.
- **CAG**: leer, comentar, documentar bloqueos y vincular la entrega. No
  modifica el contrato.
- **Personas**: aprueban según la política.

La **política de aprobación automática** la define una persona en un archivo
de configuración versionado (`PRIM_TICKET_POLICY`, o
`~/.local/share/prim/harness/ticket-policy.json`):

```json
{ "auto_approve": [{ "kind": "gestion", "risk": "bajo" }] }
```

Por defecto solo se aprueba solo la gestión de bajo riesgo. Los tickets de
código, infra o host los aprueba siempre una persona: nacen de fuentes no
confiables y el CAG ejecuta con permisos de código. El OAS no puede ampliar
la política.

## La versión y el hash

Cada versión del contrato es una instantánea con su hash (sha256 del texto).
El ejecutor compara el hash **antes de empezar** y **antes de entregar**: si
no coincide, el contrato cambió y hay que releerlo.

Si el OAS cambia alcance, criterios o restricciones, publica una **versión
nueva**: la autorización anterior no cubre el cambio. El ejecutor se detiene
en un punto seguro y el OAS decide si continúa, rehace o cancela.

## Los bloqueos

- **Parcial**: solo afecta a una parte. El ticket sigue `IN_PROGRESS`, la
  parte afectada queda en "Bloqueos activos" y el ejecutor sigue con el resto.
- **Total**: no se puede avanzar en nada. El ticket pasa a `BLOCKED`.

El bloqueo se documenta en el ticket: tipo, qué se intentó, qué falta y quién
puede decidir. El chat solo avisa. Un bloqueo total lo saca el OAS.

## Los comandos

```sh
docs ticket create --file <ruta> --title "..." --kind <tipo> \
  --executor <oas|cag|persona> [--risk bajo|medio|alto] [--origin <origen>] \
  [--reversible si|no]
docs tickets [--state <estado>] [--executor <e>] [--limit n]
docs ticket <id>
docs ticket <id> --field contract|state|hash|version|blockers|events
docs ticket <id> --transition <estado> --actor <oas|cag|persona|auto> [--note "..."]
docs ticket <id> --version --file <ruta> --actor oas [--note "..."]
docs ticket <id> --comment --actor <a> --note "..."
docs ticket <id> --block --actor <a> --note "..." [--total]
docs ticket <id> --resolve-block <n> --actor <a>
docs ticket <id> --verify [--hash <h>]
```

El `--file -` lee el contrato de la entrada estándar.

## Dónde vive

En el almacén local del harness (la base del tool `docs`): el contrato, sus
versiones y la traza. Es la fuente de verdad: el archivo es la forma en que
se escribe, la base es donde queda.

La plataforma externa de tickets —GitHub, Jira u otra— **no está decidida**:
depende de cada empresa que use prim. El flujo no depende de ella.
