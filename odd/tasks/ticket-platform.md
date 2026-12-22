# ticket-platform — Qué tiene que cumplir la plataforma de tickets

Head: `task.md` §10 dejó la plataforma sin decidir, a propósito: depende de cada
empresa que use prim. Este documento define **qué tiene que cumplir** la
plataforma para que el flujo de tickets funcione, y con qué criterio se elige
una u otra. Los requisitos no dependen de ningún producto.

Base: el flujo de `task.md` (secciones 2 a 9), el contrato implementado en
`harness/tools/docs/src/tickets.rs` y la regla de `TODO.md` que lo único
autoalojado es la base de datos.

## Specs

- R1 (user, 2026-12-17, verbatim): "plataformas independientes de tickets qeu fueran independientes de repo de git y se pueda usar trasnversalemtne sin qu importe loq eu elija el cliente, empresa"
- R2 (user, 2026-12-17, verbatim): "1. definamso que exactamente necesita incluir la plataforma para cumplir con el objetivo 2. cual es mpas liviana 3. Cual tiene menos ruido visual y opciones extra innecesarias?"
- R3 (task.md, §3): los nueve estados — `DRAFT`, `NEEDS_INFO`, `APPROVED`, `READY`, `IN_PROGRESS`, `BLOCKED`, `IN_REVIEW`, `DONE`, `CANCELLED`.
- R4 (task.md, §7): "**Bloqueo parcial.** Si solo afecta a una parte, el ticket **sigue `IN_PROGRESS`**, la parte afectada se anota en \"Bloqueos activos\"".
- R5 (task.md, §9): "| CAG | Leer tickets, comentar, documentar bloqueos, vincular PR | Modificar el contrato |" y "guardar cada versión como instantánea con su huella (hash) y que CAG compare contra ella antes de ejecutar y antes de entregar."
- R6 (task.md, §2): "Criterios de aceptación | Condiciones verificables, cada una con su comprobación (comando, prueba o evidencia)".
- R7 (TODO.md, verbatim): "Self-host principle: the ONLY self-hosted piece is the database (Turso)." y "Decided: do **not** adopt a prefab tickets/tasks/calendar platform (Vikunja, Taskwarrior, CalDAV servers, etc.). Every such product brings its **own DB + own server** → a second source of truth and a service to operate."
- R8 (user, 2026-12-17, verbatim): "una herramienta muy minimalista que sea independiente"

## Los requisitos de la plataforma

La plataforma es donde la gente **mira y comenta** el ticket. El contrato que
ejecuta el CAG vive en el store del harness, que es la fuente de verdad.

| # | Requisito | De dónde sale |
|---|---|---|
| R1 | Tareas que no son de un repositorio: el trabajo de una empresa no es un repo | R1 |
| R2 | Crear, leer y actualizar un ticket con título y cuerpo en Markdown | R6 |
| R3 | Estados custom que cubran el flujo de nueve estados | R3 |
| R4 | Un responsable (el ejecutor) y registrar quién aprobó | R4 |
| R5 | Comentarios: la gente habla con el ticket ahí | R4, R5 |
| R6 | Historial de quién cambió qué y cuándo | R5 |
| R7 | API estable y documentada para una tool: crear, leer, cambiar estado, comentar, listar | R8 |
| R8 | Auth simple para una tool en un VPS (token o key) | R8 |
| R9 | Un comentario no puede alterar el cuerpo del ticket | R5 |
| R10 | Opcional desde el punto de vista del harness: su store propio es la fuente de verdad | R5 |

**No se necesita**: sprints, épicas, roadmaps, dependencias entre tickets,
custom fields, automatizaciones, dashboards, gantt, control de horas,
presupuestos, informes.

## Los criterios de elección

Son criterios, no requisitos: el dueño los separó de los requisitos (L4).

0. **SaaS, no autoalojado** (decisión del dueño, L6): ninguna empresa tiene en el
   core un tracker autoalojado. La plataforma que se Soporta es un SaaS.
1. **Ligereza**: el peso del SaaS para el que mira los tickets. Cuánto cuesta
   por usuario, qué alcanza el plan gratis y qué límite de API tiene. Y la
   **estabilidad de la API a futuro**: si la versiona, si deprecia, cada cuánto
   cambia. Un API que se mueve es una tarea diaria.
2. **Ruido**: cuántos conceptos hay que aprender para ver un ticket y
   comentar. Cuántos paneles se ven al abrirlo. Si se puede usar sin
   configuración previa.
3. **API**: que las cinco operaciones que el espejo necesita sean estables y
   documentadas.

## La deuda que esta decisión hereda

**Autoalojable en un host chico, o SaaS barato con límites que alcancen** no es
un requisito: es una deuda técnica adquirida, y no la tiene que pagar esta
decisión.

Viene del axioma del producto (`TODO.md`): "the ONLY self-hosted piece is the
database", con el harness monoproceso sobre un VPS chico. Ese axioma restringe
lo que prim **opera**. No restringe la plataforma que elige la empresa, porque
esa infraestructura no es de prim: el tracker corre en el server del cliente, o
es un SaaS que el cliente paga.

Consecuencia práctica: si la opción con menos ruido o la más liviana para el
usuario fuera pesada o cara, **no se descarta**. Se nombra la deuda —que el
axioma del producto choca con ella— y la decide el dueño. El caso de uso de
prim (un VPS chico que administra) y el de una empresa (que elige su tracker)
no son el mismo, y esta decisión es del segundo.

## Tasks

| ID | Spec | Route | Commit |
|----|------|-------|--------|
| W1 | R1,R2 | Parent: este documento — los requisitos, sin producto adentro | `bd537a2` |
| W2 | R2,R3 | Research: la evaluación de las plataformas contra los requisitos, con peso y ruido medidos | `8eba080` (encargo) |
| W3 | R3 | Parent: la decisión, con su motivo, y el plan del driver si se aprueba | commit |

## Lo que dijo la evaluacion

De 26 candidatos SaaS, solo cuatro cumplen R1 a R10 sin ruido corporativo: **Linear**, **Shortcut**, **Trello** y **Notion**. Jira Cloud los cumple, con ruido extremo.

| Plataforma | API | Estabilidad | Ruido | Los 9 estados | Coste |
|---|---|---|---|---|---|
| Linear | GraphQL, un endpoint | Alta: schema evolutivo, deprecaciones marcadas | 3 conceptos, un modal, sin configuracion previa | Nativos (`stateId`), agrupados por tipo | Gratis hasta 250 tickets; 1440 req/h |
| Shortcut | REST v3, versionado en la ruta | Muy alta: v3 congelada y changelog | 4 conceptos, un modal | Nativos (`workflow_state_id`) | Gratis hasta 10 usuarios; 200 req/min |
| Trello | REST v1 | Inmutable: la v1 lleva diez anos sin roturas | 3 conceptos, un modal | Por columnas: el estado es la lista | Gratis hasta 10 tableros; 300 req/10s |
| Notion | REST con version por cabecera | Muy alta | Medio-alto: hay que modelar la base antes del primer ticket | propiedad `status` | Gratis con limites; 3 req/s |

**El trade-off**: menos ruido lo gana Linear. La API más estable y simple de
programar, la gana Trello (pero su estado es la lista, no un campo). La que
cumple las dos cosas, Shortcut: REST versionado en la ruta y los nueve estados
nativos, con un poco más de ruido que Linear.

**Lo que la evaluacion dejó claro**: el soporte de plataformas no va dentro
del harness (L6). El harness publica el ticket en formatos estables y cada
empresa sincroniza con un script suyo. Entonces la plataforma que el dueno
elige es la que su empresa ya paga.

## Log

- L1 (2026-12-17, user): el dueno corrige el punto de partida — "partimos mal de principio". Primero los requisitos, después la comparación. Y los tres criterios: qué necesita la plataforma, cuál es la más liviana, cuál tiene menos ruido visual.
- L2 (2026-12-17, parent): los requisitos salen del flujo de `task.md` y del contrato implementado, no de ningún producto. La plataforma es el espejo; el store del harness es la fuente de verdad (R12). La prohibición de `TODO.md` (R7) habla del producto de prim —los tickets de las personas, que son filas `events` en Turso— y no del harness, que es otro caso: por eso la investigación lo separa explícitamente.
- L3 (2026-12-17, parent): observación — el flujo de nueve estados es secuencial, así que mapea a las columnas de un tablero kanban. Un tablero mínimo con nueve columnas cubre el flujo entero sin máquina de estados ni workflow.
- L4 (2026-12-17, user): "Esto no es un requisito: Autoalojable en un host chico, o SaaS barato con límites que alcancen" — el autoalojamiento y el coste no son requisitos de la plataforma: son criterios de elección, y el autoalojamiento es decisión de la empresa, no del host de prim. La lista de requisitos queda solo con lo funcional (R1 a R9); los tres criterios del dueno (qué necesita, qué es más liviana, cuál tiene menos ruido) quedan separados.
- L5 (2026-12-17, user): "de hecho es una deuda tecnica adquirida" — el dueno precisa: esa restricción no es solo un criterio, es una deuda que prim arrastra. Queda registrada como tal (sección "La deuda que esta decisión hereda") y no se aplica a esta decisión: si la opción con menos ruido o la más liviana para el usuario fuera pesada o cara, no se descarta; se nombra la deuda y la decide el dueño.
- L6 (2026-12-17, user): "Que no quiero que sea autoalojado. No autoalojado, ese no es el core de ninguna empresa" — la plataforma es SaaS. Fuera la familia open source autoalojable (Vikunja, Kanboard, Planka, Redmine, Taiga, Plane, OpenProject). Y una pregunta que reencuadra el diseño: "cómo va a convertir soportar una plataforma de tickets en una tarea diaria" — sostener APIs de terceros dentro del harness es mantenimiento perpetuo, y eso es exactamente lo que el harness quiere evitar. La opción que sale de ahí: el harness **publica** el ticket (Markdown y JSON estables) y el espejo lo escribe cada empresa con un script suyo; el harness no depende de la API de nadie. Queda como decisión a tomar (L7).
- L7 (2026-12-17, user): "Pregunta porque descartaste o no evaluaste plataformas super simples como Trello" — Trello sí estaba evaluado (en la tabla de ruido: 2 conceptos, 1 modal, pero con ruido de marketing de Power-Ups y el estado como la lista). Lo que faltó fue evaluar la familia SaaS simple (Trello, Notion, Taskade, Basecamp, Wrike, Zenkit, Height, Airtable, NocoDB) después de que el dueno sacara el autoalojamiento. La investigación se reencarga con esa familia y con el criterio nuevo de estabilidad del API.
- L8 (2026-12-17, verificado por API): **la relación tipada entre tickets**. Linear la tiene nativa y consultable: `issueRelationCreate` con los tipos `blocks`, `duplicate` y `related`; se leen con `relations` (lo que bloquea este) e `inverseRelations` (lo que bloquea a este), y hay un booleano `hasBlockedByRelations`. Trello **no tiene nada estructurado**: no existe la acción `createLinkedCard`, y vincular dos tarjetas es un adjunto con la URL o texto libre. Consultar "qué bloquea a esta" en Trello exige parsear texto, adjuntos o un Power-Up.
- L9 (2026-12-17, verificado por API): **Trello y el flujo de estados**. Las listas se leen (`GET /1/boards/{id}/lists`), mover la tarjeta es `PUT /1/cards/{id}` con `idList`, y **no hay campo de estado**: el estado es la lista, y lo único adicional son los booleanos `closed` y `dueComplete`. El historial de cambios de estado sí es consultable (`GET /1/cards/{id}/actions?filter=updateCard:idList`, con `listBefore` y `listAfter`). El auth acepta query string **o** header (`Authorization: OAuth ...` o `Bearer`), así que el secreto puede viajar en un header y cumplir las reglas de prim.
- L10 (2026-12-17, parent): del flujo propuesto por el dueno (métricas por tickets resueltos con calidad y peso, y backlog tirado) salen tres huecos en el modelo del ticket, todos en el store y ninguno en la plataforma: (1) la **relación** entre tickets (bloquea / bloqueado); (2) el **veredicto de calidad** de la entrega, que la skill `cierre` ya produce con sus cinco criterios; (3) la **identidad de la persona** en los eventos, porque hoy el store registra el rol (`oas`, `cag`, `persona`) y no quién lo hizo: sin eso, el peso por persona no es computable.
- L11 (2026-12-17, parent): el principio de prim, leido en `core/`, y dice exactamente lo mismo del tracker que del chat. `core/docs/CONCEPT.md:28`: "**Front (browser plane): DECIDED — Discord.** Zero-Ops, mature interactive buttons→webhook, project structure. Self-hosted chat rejected (debt for no gain; data lives in R2/Turso/Git). Thin, swappable adapter." `core/docs/CONCEPT.md:45`: el front lleva "Communication + calendar + **tickets** + video". `core/docs/stack-selection.md:260`: "self-hosting a chat only to 'own conversations' is technical debt for no gain — business data already lives in R2/Turso/Git. The chat is a thin, swappable adapter." `core/src/config.yaml:35`: "Carries conversations only; business data stays in R2/Turso/Git." Y `TODO.md:308`: los tickets del producto son filas `events` (`ticket_opened`/`ticket_assigned`/`ticket_closed`) con el responsable en `feature_json`, y la vista de una persona es la consulta de sus tickets abiertos, **vista en Discord**.
- L12 (2026-12-17, parent): la consecuencia para esta decision, por simetria con el front. Si el chat es un adaptador fino y los datos viven en Turso, el tracker tambien: el tracker es un adaptador, y el contrato del ticket vive en la base (la del harness, que puede ser la misma de Turso). Entonces `TODO.md` ya decidio el caso de uso de prim (los tickets de las personas son `events`, vistos en Discord, sin plataforma prefabricada) y esta decision es la del harness y de las empresas que ya pagan un tracker: ahi la plataforma entra como espejo, con la misma regla que el front.
- L13 (2026-12-17, verificado): **Discord con Trello y con Linear**. Linear tiene integracion oficial (publicada por Linear, en el plan gratis): el bot trae `/linear issue`, `/linear search` y `/linear wrap`, y cada usuario liga su cuenta de Discord con la de Linear. Pero **no vuelve**: Linear no postea actividad en Discord (documentado como no disponible). Trello **no tiene** integracion oficial con Discord: solo Power-Ups de terceros, y Butler en el plan gratis da 250 ejecuciones por mes. Los dos tienen webhooks nativos para recibir cambios (Trello: `POST /1/tokens/{token}/webhooks/`, con un `HEAD` previo; Linear: `webhookCreate`).
- L14 (2026-12-17, parent): que implica en el modelo de prim. La conversacion vive en Discord y los datos en Turso, asi que el hilo de comentarios de un ticket **esta en Discord** y no hace falta que el tracker lo reciba. La integracion oficial de Linear no resuelve eso: resuelve la creacion de tickets desde un comando. Y el estado lo postea el harness (que es dueno del estado), no el tracker. Conclusion: el flujo del dueno no necesita ningun tracker; Discord mas la base del harness lo cubren, con el backlog tirado desde el store. Si una empresa ya paga un tracker, el espejo se publica por webhook y ahi Linear es el que menos infrastructure pide; Trello obliga a un puente propio, que es un servicio mas que operar.
- L15 (2026-12-17, user): **no habra plataforma externa de tickets.** La pregunta queda cerrada: no hay tracker externo. El tracker es el modelo del core (los eventos en Turso) y la vista es el espacio de Discord del proyecto. Una empresa que ya paga Trello, Jira o Linear no recibe una segunda copia del ticket ahi: lo que esas herramientas responden lo responde el modelo, y el frente es una vista.
- L16 (2026-12-17, parent): que queda de esta unidad. La evaluacion de los 26 candidatos y los requisitos R1-R10 quedan como el registro de por que se descarto cada familia (un tracker prefabricado agrega una segunda fuente de verdad y un servicio mas que operar, que es exactamente lo que prim rechaza en su axioma del front). Los tres criterios que pidio el dueno (que necesita la plataforma, cual es mas liviana, cual tiene menos ruido) quedan respondidos en las tablas de arriba, aunque la conclusion sea que la plataforma no hace falta. Y la deuda que el dueno introdujo (autoalojar en un host chico o SaaS barato con limites que alcancen) queda sin aplicar: no hay nada que elegir.
- L17 (2026-12-17, parent): consecuencia en el harness. La skill `ticket` y `core/docs/TICKETS.md` ya no habla de un tracker externo: el store es la fuente de verdad y la vista es el espacio de Discord. No hay codigo que cambiar: el harness nunca tuvo integracion con ninguna plataforma.
