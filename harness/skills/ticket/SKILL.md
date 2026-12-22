---
name: ticket
description: "El contrato entre el OAS que define y el agente de codigo que ejecuta: los estados, quien puede hacer cada transicion, la version con su huella y los comandos exactos. Cargar cuando aparece un ticket, hay que crear uno, o hay que moverlo."
tags: [ticket, contrato, flujo]
---

# Ticket

Un ticket es el **contrato** entre el OAS, que define, y el agente de código,
que ejecuta. Quien ejecuta trabaja contra una versión concreta: el contrato no
se toca mientras corre.

El **modelo** (entidades, eventos, catálogo, permisos) vive en el core:
`core/docs/TICKETS.md`. Esta skill es cómo se usa; el modelo, dónde está.
Los tickets del harness se guardan en el modelo del core: una entidad y una
cadena de eventos, con el contrato como documento versionado.

## Los estados

| De | A | Quién | Condición |
|---|---|---|---|
| `DRAFT` | `NEEDS_INFO` | OAS | Falta información |
| `NEEDS_INFO` | `DRAFT` | OAS | Recogió la información y volvió al estado del que venía (`DRAFT`) |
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
asignado y permisos compatibles. Cada ejecutor solo recibe tickets `READY` cuyo
ejecutor sea él. Solo el OAS cambia el contrato.

## Los permisos, en runtime

No dependen de la buena voluntad del agente: la base los aplica.

- El OAS ve todos los tickets. El agente de código, los de su ejecutor.
- Una persona ve los tickets de los proyectos donde está agregada y, dentro de
  ellos, los de su rol. El PO del proyecto y el líder de su equipo ven además
  todos los tickets de su proyecto o de su equipo, incluidos los que todavía
  no tiene nadie: sin eso no pueden repartirlos.
- Tomar un ticket exige que esté `READY` y que el rol de quien lo tome sea el
  rol del ticket. El que lo tomó queda en el evento.
- El OAS abre, define, versiona, desbloquea y cancela. Aprueba solo lo que
  permite la política: por defecto, gestión de bajo riesgo. El código, la
  infra y el host los aprueba siempre una persona.

## La identidad

Una persona es su **id de Discord** (el username cambia; el id no). El rol va
aparte: el rol manda en las reglas de la máquina de estados, la identidad
cuenta en la traza y en el peso del trabajo.

## El proyecto y el rol

El ticket vive en un proyecto (su casa) y es para un rol (a quién se le ofrece
del backlog). El equipo no se escribe: se deriva del rol.

## La versión y el hash

Cada versión del contrato es un documento con su huella (sha256). El ejecutor
compara el hash **antes de empezar** y **antes de entregar**: si no coincide,
el contrato cambió y hay que releerlo.

Si el OAS cambia alcance, criterios o restricciones, publica una **versión
nueva**: la autorización anterior no cubre el cambio. El ejecutor se detiene en
un punto seguro y el OAS decide si sigue, rehace o cancela.

## Los bloqueos

- **Parcial**: solo afecta a una parte. El ticket sigue `IN_PROGRESS`, la
  parte afectada queda anotada y el ejecutor sigue con el resto.
- **Total**: no se puede avanzar en nada. El ticket pasa a `BLOCKED`.

El bloqueo se documenta en el ticket: qué se intentó, qué falta y quién puede
decidir. El chat solo avisa. Un bloqueo total lo saca el OAS.

Un bloqueo puede ser **otro ticket**: el OAS lo abre y lo liga. Resuelto ese,
se levanta el bloqueo.

## Los comandos

```sh
docs ticket create --file <ruta> --title "..." --kind <tipo> \
  --executor <oas|cag|persona> --project <proyecto> --role <rol> \
  [--risk bajo|medio|alto] [--origin <origen>] [--as <discord_id>] [--blocks <T-001>]
docs tickets [--state <estado>] [--executor <e>] [--project <p>] [--role <r>]
              [--assignee <discord_id>] [--limit n]
docs ticket <id> [--actor <rol>] [--as <discord_id>]
docs ticket <id> --field contract|state|hash|blockers|blocks|events|assignee|project|role|verdict
docs ticket <id> --transition <estado> --actor <oas|cag|persona|auto> [--as <discord_id>] [--note "..."]
docs ticket <id> --version --file <ruta> --actor oas [--note "..."]
docs ticket <id> --comment --actor <a> [--as <discord_id>] --note "..."
docs ticket <id> --block --actor <a> [--as <discord_id>] --note "..." [--total]
docs ticket <id> --resolve-block <id-evento> --actor <a>
docs ticket <id> --blocked-by <T-009> [--actor <rol>] [--note "..."]
docs ticket <id> --unblocks <T-009> --actor oas [--note "..."]
docs ticket <id> --verdict <aprobado|aprobado con reparos|rechazado> --actor <rol> [--note "..."]
docs ticket <id> --merge --into <T-002> --actor oas [--note "..."]
docs ticket <id> --verify [--hash <h>]
```

El roster se escribe aparte, y solo el OAS (o el PO y el líder de su grupo):

```sh
docs person add --id <discord_id> --name <nombre> --role <rol> [--team <equipo>]
docs project add --id <proyecto> --name <nombre> [--po <discord_id>] [--channel <discord_id>]
docs project member --project <p> --person <discord_id> [--remove]
docs team add --id <equipo> --name <nombre> [--lead <discord_id>]
docs team member --team <t> --person <discord_id> [--remove]
```

El `--file -` lee el contrato de la entrada estándar.

**El bloqueo es un ticket.** El OAS abre el ticket que destraba a otro y lo
liga: el que queda bloqueado escribe `ticket_blocked` con el `block_id` del
que lo bloquea, y el que bloquea escribe `ticket_linked` con la lista de a
quién bloquea. El bloqueo activo se ve desde los dos lados
(`--field blockers` y `--field blocks`).

## Dónde vive

En la base del harness, con el modelo del core: el ticket es una entidad y una
cadena de eventos, y el contrato es un documento versionado. El store es la
fuente de verdad.

**No hay plataforma externa de tickets.** El tracker es el modelo del core, y
la vista es el espacio de Discord del proyecto. El modelo está en
`core/docs/TICKETS.md`.
