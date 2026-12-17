# harness-tickets — El ticket: el contrato entre OAS, CAG y personas

Head: `task.md` (la guía del dueno) define un flujo de tickets: el ticket es el
contrato entre el OAS que define y el CAG que ejecuta. El harness no tiene
ninguna de esas piezas: hoy enruta pedidos, delega y ejecuta, pero no deja un
contrato verificable ni una traza.

Base: `task.md` (guía del dueno, sin trackear) y las respuestas de la sesión del
2026-12-17 sobre la plataforma, el almacén y el alcance de la entrega.

## Specs

- S1 (user, task.md, verbatim): "El ticket es el **único disparador** de trabajo y el **único contrato** entre OAS, CAG y personas."
- S2 (user, task.md, verbatim): "OAS habla con humanos y define. CAG ejecuta: no pregunta, escala."
- S3 (user, task.md, verbatim): "Solo se crea ticket si hay traspaso a otro actor o trabajo que debe quedar registrado."
- S4 (user, task.md, verbatim): "**El contrato es inmutable durante la ejecución.** Quien ejecuta trabaja contra una versión concreta."
- S5 (user, task.md, verbatim, escalera de decisión): "1. ¿Se resuelve ahora en el chat? → responder, sin ticket." / "2. ¿Ya existe un ticket o borrador igual? → completarlo con lo nuevo." / "3. ¿Es un paso simple para una persona (ej. agregar un rol IAM)? → mensaje de chat." / "4. ¿Requiere traspaso o debe persistir? → crear borrador."
- S6 (user, task.md, verbatim, obligatorios): "Título", "Problema / necesidad", "Resultado esperado", "Alcance", "Fuera de alcance", "Criterios de aceptación" — "Condiciones verificables, cada una con su comprobación (comando, prueba o evidencia)".
- S7 (user, task.md, verbatim, metadatos): "Tipo" ("código, infra, investigación, gestión, persona"), "Ejecutor" ("persona, OAS o CAG (lo fija OAS al definir)"), "Estado", "Versión", "Riesgo" ("bajo, medio, alto, e indicar si es reversible"), "Origen", "Vínculos", "Bloqueos activos".
- S8 (user, task.md, verbatim): "**Versiones:** la versión vigente va **arriba** del ticket. El historial de cambios va **al final**."
- S9 (user, task.md, verbatim, estados y transiciones): `DRAFT` → `NEEDS_INFO` (OAS, falta información) · `NEEDS_INFO` → estado del que venía (OAS) · `DRAFT` → `APPROVED` (persona, o política automática) · `APPROVED` → `READY` (OAS, no automático) · `READY` → `IN_PROGRESS` (ejecutor, toma una versión concreta) · `IN_PROGRESS` → `BLOCKED` (ejecutor) · `BLOCKED` → `IN_PROGRESS` (OAS) · `IN_PROGRESS` → `IN_REVIEW` (ejecutor, PR abierto) · `IN_REVIEW` → `IN_PROGRESS` (revisor) · `IN_REVIEW` → `DONE` (automático, PR integrado) · cualquiera → `CANCELLED` (OAS o persona).
- S10 (user, task.md, verbatim): "Cada ejecutor solo recibe tickets `READY` cuyo ejecutor sea él (CAG solo toma los de CAG)."
- S11 (user, task.md, verbatim): "Solo OAS cambia el contrato. Ningún ejecutor lo modifica ni lo completa."
- S12 (user, task.md, verbatim): "**Política de aprobación automática.** La define una persona en un archivo de configuración versionado (tipos de ticket y nivel de riesgo permitidos). OAS no puede ampliarla. Por defecto: solo gestión de bajo riesgo. Los tickets de **código, infra o host siempre los aprueba una persona**: nacen de fuentes no confiables (logs, reuniones, texto externo) y CAG ejecuta con permisos de código."
- S13 (user, task.md, verbatim): "`READY` exige: sin decisiones pendientes, criterios verificables, ejecutor asignado y permisos compatibles."
- S14 (user, task.md, verbatim): "CAG carga por demanda: `entry → playbooks → skills` (referencia: P Stack)."
- S15 (user, task.md, verbatim, entry del CAG): "**Plan proporcional** (prueba de reanudación de ODD): si el trabajo se retoma solo con el ticket y el `git diff`, ejecuta sin plan. Si no, escribe un plan corto (tareas, dependencias, verificaciones) como comentario del ticket."
- S16 (user, task.md, verbatim, playbooks): "**Playbooks:** procedimientos por **tipo de tarea** (así funcionan los de P Stack): `bug-fix`, `feature`, `refactor`, `infra`, `migración`, `investigación`. Ejemplo: `bug-fix` exige reproducir primero." y "**Skills:** capacidades reutilizables que usan los playbooks: `research`, `design`, `test`, `review` y herramientas específicas." y "Build, Verify, Review y Ship (6.3 a 6.6) son **etapas comunes de todo el proceso**, no playbooks."
- S17 (user, task.md, verbatim): "**Forward y backpressure (Dex Horthy) operan en todos los niveles:**" — "Forward: pasar a la siguiente acción útil; no investigar sin fin cuando ya hay evidencia suficiente." / "Backpressure: no seguir acumulando cambios ni avanzar si hay fallos, contradicciones, dependencias sin resolver o información insuficiente."
- S18 (user, task.md, verbatim, build y verify): "- Smallest complete change (Ponytail): reutilizar lo existente, sin abstracciones ni dependencias nuevas, sin ampliar el alcance." y "- Contra los criterios de aceptación del ticket." y "- Usar resultados reales de las herramientas para detectar y corregir errores (Lydia Hallie)."
- S19 (user, task.md, verbatim, bloqueo): "**Bloqueo parcial.** Si solo afecta a una parte, el ticket **sigue `IN_PROGRESS`**, la parte afectada se anota en \"Bloqueos activos\" y el ejecutor continúa con el resto." y "**Bloqueo total.** Si no se puede avanzar en nada, el ticket pasa a `BLOCKED`." y "**Qué hace el ejecutor.** Documenta el bloqueo **en el ticket** (tipo, qué intentó, qué necesita, quién puede decidir). El chat solo avisa. No modifica ni completa el ticket por su cuenta."
- S20 (user, task.md, verbatim, versiones): "- El ejecutor trabaja contra una versión **inmutable**." y "- Si OAS cambia alcance, criterios o restricciones, publica una **nueva versión**. La autorización anterior no cubre el cambio." y "- Al haber una nueva versión, el ejecutor se detiene en un punto seguro. OAS evalúa el impacto y decide: continuar, rehacer o cancelar."
- S21 (user, task.md, verbatim, permisos): "| OAS | Crear, editar, versionar, aprobar (según política) y asignar tickets | Aprobar tickets de código, infra o host sin una persona |" y "| CAG | Leer tickets, comentar, documentar bloqueos, vincular PR | Modificar el contrato |" y "guardar cada versión como instantánea con su huella (hash) y que CAG compare contra ella antes de ejecutar y antes de entregar."
- S22 (user, task.md, verbatim, pendiente): "- Plataforma de tickets (los estados serían etiquetas si se usa GitHub Issues)." y "- Permisos efectivos de cada actor en esa plataforma."
- S23 (user, 2026-12-17, sesión, verbatim): "Ya te dije claramnte en el archivo qeu est apendiente y no lo vasd a definir vos, como sabes eso depende de cad aempresa que use prim, entonces puedes ser cualquiera, lo qeu import as el flujo la herramienta particular no" → la plataforma no se decide acá: el flujo es lo que hay que dejar bien.
- S24 (user, 2026-12-17, sesión, verbatim): "Como qeu almacen local recuerda que uno de lso principios de prim es SoT" → el almacén local es la fuente de verdad.
- S25 (user, 2026-12-17, sesión, verbatim): "Creo qeu un tieecket es escesivo par aun cambio pequeño que s epeude hacer al instante; mientras no sea codigo; sin embargosi se´ria bueno qeu queda alguan traza, no un logo qeu me propones qeu es mejor, podria ser ponerlo en R2, cuando este listo o quizas un archivo qeu me permita ver las peticiones más frecuentes apr aver si se crea uan optimizaicón y se evita el sobreusode tokens" → el cambio chico que no es código no lleva ticket; queda una traza; la traza sirve para ver las peticiones más frecuentes.
- S26 (user, 2026-12-17, sesión, verbatim): "Flujo completo" → la entrega de esta pasada es el flujo entero, no solo el documento.

## Tasks

| ID | Spec | Route | Commit |
|----|------|-------|--------|
| T1 | S26 | Parent: `task.md` entra al repo — es la fuente de la especificación y sin ella el trabajo no se puede revisar | `0d5ae0c` |
| T2 | S9,S10,S11,S12,S21 | Parent: `harness/tools/docs/src/tickets.rs` y `src/ticket_store.rs` — la máquina de estados: los nueve estados, las transiciones con quién puede hacer cada una, la política de aprobación, el hash de versión, el schema (`tickets`, `ticket_versions`, `ticket_events`, `ticket_blockers`) y los comandos (`create`, `tickets`, `ticket`, `--transition`, `--version`, `--comment`, `--block`, `--resolve-block`, `--verify`) + tests | `b7f447a` |
| T3 | S6,S7,S8,S21 | Parent: la skill `ticket` (scope common) — el contrato, los estados y quién hace qué, con la plantilla del ticket en `assets/plantilla.md`; el manifest la registra, `docs` pasa a scope common y un test falla si la skill y el código se desincronizan | `8e45c80` |
| T4 | S9,S19,S20 | Parent: el test de integración por binario — el flujo completo contra el binario real, con su contrato de salida | `b8938d4` |
| T5 | S25 | Parent: la traza de peticiones — tabla `requests`, `docs requests --add` y `--top`, y la línea del router que la escribe | `bcc7afc` |
| T6 | S1,S2,S3,S5,S10,S11,S13 | Parent: las instrucciones — `oas.md` (la escalera y la definición), `estandar.md` (el CAG contra el contrato) y `router.md` (la ruta con ticket) | `314a7b2`, `69c628e` |
| T7 | S14,S16,S17,S18 | Parent: la skill `playbooks` (scope common) — el ODD aplicado a cada tipo de tarea, con Build/Verify/Review/Ship como etapas comunes | `8e45c80` |
| T8 | S22,S23,S24 | Parent: el cierre — el README del tool y del harness, y la verificación completa | `2946367`, `cd6913d` |

## Log

- L1 (2026-12-17, user): request — "Revisa el harness de este proycto y ayudame a aplicar los cambios qeu tenemos en el archivo task.md".
- L2 (2026-12-17, user): la plataforma de tickets **no** se decide acá: está pendiente en task.md y depende de cada empresa que use prim. "lo que importa es el flujo, la herramienta particular no". El alcance de la entrega: "Flujo completo".
- L3 (2026-12-17, user): el almacén es el local: "recuerda que uno de los principios de prim es SoT". El cambio chico que no es código no lleva ticket, pero queda una traza; la traza tiene que permitir ver las peticiones más frecuentes.
- L4 (2026-12-17, parent): diseño — el almacén local del harness (la base del tool `docs`) es el **adaptador de referencia**, no la plataforma. El flujo —estados, roles, versión con hash— queda en un contrato que no depende del almacén, así otra plataforma entra por otro adaptador (L22, S22, S23).
- L5 (2026-12-17, parent): diseño — el contrato vive en la base, no en un archivo: una sola fuente de verdad, versionada con hash y con el historial al final, como pide task.md (S8). El archivo es la forma en que se escribe; la base es donde queda.
- L6 (2026-12-17, parent): diseño — el estado vive en el código (`tickets.rs`) y la skill lo documenta. Un test lee la skill y falla si falta un estado: el guard de desincronización que el harness ya usa para el theme.
- L7 (2026-12-17, parent): diseño — la traza de peticiones va a la misma base, en una tabla `requests` con tipo y un resumen corto: no es un log, son filas consultables. Cuando exista R2, la misma fila se empuja; la lectura no cambia.
- L8 (2026-12-17, parent): diseño — los playbooks no son una metodología nueva: son el ODD aplicado a un tipo de tarea. El ODD sigue siendo la columna vertebral; el playbook specialization (por ejemplo, `bug-fix` reproduce primero).
- L9 (2026-12-17, parent): frontera — el ODD de este repo (`odd/tasks/*.md`) sigue siendo el plan local del trabajo grande; el ticket es el contrato entre actores. Los dos se complementan: el plan se escribe en el repo, el contrato en la base.
- L10 (2026-12-17, parent): riesgo — el diff toca `router.md` (siempre cargado para los dos agentes) y el manifest (lo que se instala). Verificación: `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, `prim check --strict`, y el test de desincronización entre la skill y el código.
- L11 (2026-12-17, parent): T1 y T2 — la guía al repo (`0d5ae0c`) y la máquina de estados con sus comandos (`b7f447a`). Los comandos del ticket salieron con la máquina de estados: el binario y el contrato van juntos, así que T4 queda con el README y el test de integración.
- L12 (2026-12-17, parent): T3 — la skill `ticket` y su plantilla; el manifest la registra y `docs` pasa a scope common (el CAG también lee tickets, comenta y documenta bloqueos). El guard de desincronización vive en el crate del tool: lee la skill y falla si falta un estado o una transición.
- L13 (2026-12-17, parent): convención — las skills nuevas del harness nacen en `harness/inbox/` y se promueven a mano (`harness/skills/README.md`). Las dos de este trabajo entran directo: son estándar de la casa y las pidió el dueño como parte de este cambio; la revisión del diff es la promoción.
- L14 (2026-12-17, parent): T7 — la skill `playbooks` (`8e45c80`): los playbooks no son una metodología nueva, son el ODD aplicado a un tipo de tarea.
- L15 (2026-12-17, parent): T4 y T6 — el test de integración por binario (`b8938d4`) y las instrucciones del OAS y del CAG (`314a7b2`). El `router.md` queda para T6, con la traza de T5.
- L16 (2026-12-17, parent): T5 — la traza salió de un writer (TDD: 4 tests en rojo, 9 en verde). Dos decisiones que quedaron abiertas y se resolvieron acá: un `--kind` o `--actor` inválido sale con **código 2** (error de uso, como el resto del crate: `tipo desconocido`, `campo desconocido`) y no con código 1; y `add()` valida el actor, no solo la capa de comando, para que un llamador directo no guarde un actor fuera de la lista.
- L17 (2026-12-17, parent): T6 — el router ahora lleva `ticket=<id|ninguno>` en la línea de ruta y dice que, si el pedido viene con un ticket, el contrato manda. La ruta no la parsea nadie más en el repo (verificado por el verificador independiente).
- L18 (2026-12-17, parent): T8 — cierre verificado: `cargo fmt --all --check` limpio, `cargo clippy --workspace -- -D warnings` limpio, `cargo test --workspace` en verde (13+31+58+4+7+46+40+29) y `prim check --strict` con veredicto `pass` (7 checks).
- L19 (2026-12-17, parent): frontera de la entrega — la rama `feat/harness` ya venía con más de 9000 líneas contra `origin/main` antes de este trabajo; este agrega unas 2400 en 8 commits. La forma de publicar (PR encadenado o una sola entrega) es del dueño: la rama ya excede el corte de 400 líneas por trabajo y este cambio no la empeora pero tampoco la arregla.
