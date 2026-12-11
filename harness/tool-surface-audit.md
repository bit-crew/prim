# Auditoría de la superficie de herramientas del harness

Qué tools expone el harness al modelo, cuánto cuesta cada una y cuál se va.
Es la Fase 4 del roadmap de `harness/research.md` (simplificación y coste) aplicada
a la superficie real: el documento propone la auditoría pero no la hace, y su
propia ruta al código del harness daba 404.

## Método

Las cinco preguntas del doc (`harness/research.md:1571-1581`), aplicadas una por
herramienta:

1. ¿Aporta una capacidad que Bash no da?
2. ¿Es más segura que Bash?
3. ¿Es más eficiente que Bash?
4. ¿Reduce errores?
5. ¿Evita una limitación real de Bash?

> "Si no aporta nada, eliminarla."

Dos medidas, porque el costo de una tool no es su código:

- **Tokens de schema**: lo que se manda en el prompt de *cada* request. Una tool
  de 40 tokens se paga en todos los requests durante meses.
- **LOC atribuibles**: de su implementación, no del archivo que la contiene.

Veredictos posibles: `keep`, `merge into X`, `remove candidate`.

## Inventario

**47 herramientas expuestas** al modelo en una sesión de Pi 1.5.2 + gentle-pi +
gentle-engram, sobre **54 registradas** (7 de ellas no se exponen en esta
sesión: `gentle_design`, `gentle_design_comments`, `gentle_guide` y la
mensajería `orchestrator_*`/`subagent_parent_message`; se alcanzan por codemode).

| Grupo | Expuestas | Herramientas | Dónde vive | LOC del archivo |
|---|---|---|---|---|
| A. Memoria | 14 | `mem_*` | `gentle-engram/index.ts` | — |
| B. Coordinación | 11 | `subagent_*` (9), `orchestrator_session_id`, `session_worktree_register` | `gentle-agents.ts`, `gentle-shell.ts` | 3747 + 3952 |
| C. Review nativo | 6 | `gentle_review*` (5), `gentle_odd_phase` | `gentle-ai.ts` | 14243 |
| D. Investigación y asincronía | 9 | `web_*` (4), `codemode`, `bash_background`, `monitor`, `job_stop`, `job_list` | pi core, `pi-web-access` (37.503 LOC, 105 archivos) | — |
| E. Núcleo e interacción | 7 | `read`, `bash`, `edit`, `write`, `ask_user_choice`, `ask_user_question`, `todo` | pi core, `ask-user-*.ts`, `gentle-todo.ts` | 359 + 384 + 461 |

## Resultados por grupo

### B. Coordinación — 14 → 3 herramientas (~945 → ~275 tokens de schema)

| Herramienta | Veredicto | Razón | Tokens | Qué se rompe |
|---|---|---|---|---|
| `subagent_run` | keep | Ciclo de vida, profiles y sandbox de subagentes | ~130 | Toda la delegación ODD |
| `subagent_result` | keep | Handoffs estructurados y errores tipados | ~65 | Recoger resultados en background |
| `subagent_continue` | keep | Reanuda contexto en el mismo worker entre fases | ~80 | Secuencias multi-fase dependientes |
| `subagent_status` | merge → `subagent_result` | Polling redundante | ~50 | Nada si `result` expone estado |
| `subagent_cancel` | merge → `subagent_run` | Abort de promesas internas | ~50 | Nada si `run` absorbe la cancelación |
| `subagent_list_agents` | remove candidate | Roles estáticos en `.pi/subagents.json`; el prompt ya los conoce | ~55 | Nada |
| `subagent_list_tasks` | remove candidate | Burocracia de swarms | ~50 | Nada con ≤2 subagentes |
| `subagent_send_message` | remove candidate | Diálogo interactivo que rompe la delegación acotada | ~70 | Diálogo iterativo durante la tarea |
| `subagent_reply` | remove candidate | Trabajo resuelto por handoff final | ~65 | Conversación con subagentes |
| `subagent_parent_message` | remove candidate | Bastaba el handoff final | ~60 | Notificaciones parciales |
| `orchestrator_session_id` | remove candidate | Lectura de un ID propio | ~40 | Nada |
| `orchestrator_consult` | remove candidate | Burocracia peer-to-peer (`research.md:2259`) | ~95 | Consultas entre orquestadores |
| `orchestrator_list` | remove candidate | Duplica `subagent_list_agents` | ~45 | Nada |
| `orchestrator_send_message` | remove candidate | Mensajería inter-orquestador prohibida (`research.md:2385`) | ~75 | Coordinación remota |
| `session_worktree_register` | remove candidate | Duplica `git worktree` y el manejo de Pi core | ~65 | Mapa interno de gentle-shell |

**Caveat del padre**: quitar `subagent_cancel`, `subagent_send_message` y `subagent_reply` exige cambiar el prompt del orquestador en el mismo movimiento: hoy los instruye a usarlos en flujos concretos. Una tool que desaparece con el prompt que la invoca deja al modelo llamando a algo inexistente. El mismo criterio aplica a los grupos C y E.

### E. Núcleo, interacción y diseño — 10 → 5 herramientas (~1580 → ~570 tokens)

| Herramienta | Veredicto | Razón | Tokens | Qué se rompe |
|---|---|---|---|---|
| `read` | keep | Multimodalidad y permisos seguros en subagentes read-only | ~95 | Lectura de imágenes, permisos |
| `bash` | keep | Ejecución, compilador, tests | ~70 | Todo lo que se ejecuta |
| `edit` | keep | Reemplazo exacto sin quoting ni regex de shell | ~110 | Ediciones quirúrgicas |
| `write` | keep | Escritura atómica sin heredocs | ~75 | Creación de archivos |
| `ask_user_choice` | merge → `ask_user` | Un solo motor TUI para choice y cuestionario | ~170 | Nada si se unifica |
| `ask_user_question` | merge → `ask_user` | Duplica el mismo motor | ~320 | Nada si se unifica |
| `todo` | remove candidate | Duplica el estado que ya vive en `odd/tasks/*.md` | ~350 | Nada |
| `gentle_design` | remove candidate | Envoltorio sobre `design/<slug>/` | ~140 | Nada |
| `gentle_design_comments` | remove candidate | API sobre un JSON de comentarios | ~120 | Nada |
| `gentle_guide` | remove candidate | Guías estáticas ya cubiertas por skills | ~130 | Nada |

**Caveats del padre**:
- `todo` no es solo estado: el runtime le publica al modelo la lista actual (`Current todo list`) y de ahí sale la visibilidad de progreso que el prompt de ODD exige mantener. Eliminarla no es borrar una tool: es cambiar el mecanismo de progreso, o confirmar que `odd/tasks/*.md` pasa a ser la única fuente y el prompt se reescribe.
- `gentle_design` y `gentle_design_comments` son la vía de，画 canvas: el prompt dice "abrir o refrescar en el canvas con la tool". Si la tool se va, el skill tiene que poder hacerlo por archivos, o el flujo de diseño pierde el canvas.
- `gentle_guide` es el más barato de cortar: sus guías ya están en skills y en `AGENTS.md`.

### C. Review nativo — 6 → 0 herramientas (~1150 tokens de schema)

| Herramienta | Veredicto | Razón | Tokens | Qué se rompe |
|---|---|---|---|---|
| `gentle_review` | remove candidate | Envuelve el CLI de Go sin aislar ni aportar capacidades ausentes en Bash | ~320 | Nada |
| `gentle_review_run` | remove candidate | Macro redundante que además depende de un provider apagado | ~220 | Nada |
| `gentle_review_capture` | remove candidate | Slot opaco para registrar hallazgos | ~190 | Nada |
| `gentle_review_capture_group` | remove candidate | Duplica capture en lote | ~170 | Nada |
| `gentle_review_scope` | remove candidate | Lectura acotada del candidato congelado | ~160 | Los revisores 4R pierden lectura aislada |
| `gentle_odd_phase` | remove candidate | Etiqueta cosmética de fase en el prompt | ~90 | Nada |

**Caveat del padre** — el más importante de los cinco grupos: `gentle_review_scope` no es "leer el diff". Es la lectura **acotada e integrity-checked** de un candidato **congelado** por el provider: manifiesto con hash, paginación acotada, y un objetivo que no se puede mover mientras se revisa. `git show` y `git diff` leen el árbol vivo, que es otra garantía (o ninguna: el objetivo puede cambiar bajo el revisor). Si se cae esta tool, los cuatro contratos `review-*` pasan a leer el worktree vivo, que es exactamente el modelo de Judgment Day. Es un cambio legítimo **si y solo si** se acepta perder la inmutabilidad del candidato. La alternativa no es "eliminarla": es no exponerla mientras RDD está apagado, porque con el switch apagado el provider no emite contexto y la tool no tiene nada que entregar.

El núcleo de RDD queda cubierto por el gate determinista local (`prim check`), que emite receipts sin costo de tokens ni falsos positivos de revisores débiles.

### A. Memoria — 14 → 4 herramientas (~1480 → ~560 tokens de schema)

| Herramienta | Veredicto | Razón | Tokens | Qué se rompe |
|---|---|---|---|---|
| `mem_context` | keep | Carga el contexto tras compactación sin llamadas manuales | ~110 | Contexto automático al retomar |
| `mem_search` | keep | Búsqueda FTS5 tipada, segura ante comillas y caracteres | ~140 | Búsqueda primaria en SQLite |
| `mem_save` | keep | Guardado seguro ante bloques multilínea que romperían Bash | ~160 | Escritura deduplicada |
| `mem_update` | keep | Modificación atómica `find`/`replace` con lock de proyecto | ~150 | Evolución de topics sin duplicar |
| `mem_get_observation` | merge → `mem_search` | Redundante si la búsqueda admite `id` o `full_content` | ~100 | Nada si la búsqueda absorbe la lectura |
| `mem_session_summary` | merge → `mem_save` | Wrapper de `mem_save` con tipo propio y plantilla | ~120 | Nada |
| `mem_judge` | merge → `mem_update` | Juicio de conflictos esporádico | ~100 | Juicio en tiempo real de relaciones |
| `mem_suggest_topic_key` | remove candidate | El modelo ya crea slugs semánticos sin gastar una llamada | ~80 | Nada |
| `mem_save_prompt` | remove candidate | El hook `before_agent_start` ya captura los prompts | ~80 | Nada |
| `mem_session_end` | remove candidate | El hook `session_shutdown` cierra la sesión | ~80 | Nada |
| `mem_current_project` | remove candidate | El backend autodetecta el proyecto por cwd | ~70 | Nada |
| `mem_doctor` | remove candidate | Mismo reporte que `engram doctor --json`, disponible por CLI | ~90 | Nada |
| `mem_capture_passive` | remove candidate | El adapter escanea salidas por hook; el guardado intencional es `mem_save` | ~90 | Nada |
| `mem_review` | remove candidate | Curaduría de recuerdos vencidos: infrecuente, pertenece al CLI | ~110 | Nada en el flujo diario |

**Caveat del padre**: la memoria es el único subsistema del harness que **no** es de gentle-pi, y por diseño tiene su propio protocolo (búsqueda antes de escribir, topic keys estables, no mezclar proyectos). El corte no puede ser "menos tools": tiene que ser "menos tools **de curaduría**". `mem_review`, `mem_judge` y `mem_doctor` son de curaduría y diagnóstico: sacarlas del prompt y dejarlas en el CLI no pierde nada del flujo diario.

### D. Investigación y asincronía — 9 → 4 herramientas (~1490 → ~550 tokens)

| Herramienta | Veredicto | Razón | Tokens | LOC atribuible |
|---|---|---|---|---|
| `codemode` | keep | Sandbox QuickJS: batching en un roundtrip, filtro de salidas grandes | ~235 | ~1200 |
| `fetch_content` | keep | Markdown limpio, PDF, video; aísla HTML malicioso | ~208 | ~18000 |
| `bash_background` | keep | Builds y daemons sin colgar la sesión | ~330 | core de Pi |
| `web_search` | merge → `web_fetch` | Válido pero separable; capaz de vivir en CLI | ~206 | ~7000 |
| `source_check` | remove candidate | Wrapper sobre `web_search` con prompt de verificación | ~90 | ~1200 |
| `get_search_content` | remove candidate | Paginar en memoria, reemplazable por volcado a archivo | ~106 | ~2500 |
| `monitor` | merge → `bash_background` | Streaming redundante; alcanza un flag | ~185 | core de Pi |
| `job_stop` | merge → `job_ctrl` | Control del árbol de procesos | ~35 | core de Pi |
| `job_list` | merge → `job_ctrl` | Consulta de estado redundante | ~25 | core de Pi |
| `quiet-tools` | keep (no es tool) | Renderer de TUI: 907 LOC, 0 tools, 0 schema | 0 | 907 |
| `web_enable` | remove candidate | Toggle interno que cobra schema permanente | ~70 | ~150 |

**Caveats del padre**:
- `source_check` y `get_search_content` son el **mecanismo de citación** del harness: lo que se recupera de la web queda guardado por `responseId` y se relee con esas dos tools. Es lo queallows citar una fuente sin volver a buscarla. Su alternativa (volcar a un archivo y leerlo con `read`) conserva la evidencia pero cambia el protocolo: hay que reescribirlo, no solo borrarlo.
- `pi-web-access` son **37.503 LOC en 105 archivos** para las cuatro tools web que el harness expone. Es el costo oculto más grande de toda la superficie, y no lo ve el conteo de tools. Con la fusión proposed quedan dos tools detrás de ese paquete.
- `quiet-tools` no es una tool: es una capa de presentación para la persona. La auditoría por tokens de schema no la ve, pero el humano sí: no es un corte, es una mejora de consola.

## Totales

| | Antes | Después | Corte |
|---|---|---|---|
| Herramientas expuestas | 47 | 16 | -31 (-66%) |
| Tokens de schema por request | ~6645 | ~1955 | -4690 (-71%) |
| Herramientas registradas | 54 | ~23 | -31 |

El ahorro por request es constante y real: la superficie se manda en **cada** llamada. Lo que signifique por tarea depende de cuántos requests lleva una tarea, que es la unidad de coste del doc (`research.md:589-591`).

## Orden de ejecución

Las tres fases no son equivalentes y no se pueden hacer en cualquier orden:

1. **Cortes sin dependencias**: `source_check`, `get_search_content`, `web_enable`, `mem_suggest_topic_key`, `mem_save_prompt`, `mem_session_end`, `mem_current_project`, `mem_capture_passive`, `mem_review`, `orchestrator_*`, `subagent_list_agents`, `subagent_list_tasks`, `subagent_send_message`, `subagent_reply`, `subagent_parent_message`, `gentle_odd_phase`. No rompen nada, pero cada uno tiene que desaparecer **de las instrucciones que lo invocan** en el mismo movimiento.
2. **Fusiones**: `ask_user_choice` + `ask_user_question` → `ask_user`; `subagent_status` → `subagent_result`; `subagent_cancel` → `subagent_run`; `monitor` → `bash_background`; `job_stop` + `job_list` → `job_ctrl`; `web_search` + `fetch_content` → `web_fetch`; `mem_get_observation` → `mem_search`; `mem_session_summary` → `mem_save`; `mem_judge` → `mem_update`. Cada fusión cambia el nombre que el modelo llama: es un cambio de contrato, no una edición de lista.
3. **Decisiones que no son de superficie**: `todo` (mecanismo de progreso), `gentle_review_scope` (inmutabilidad del candidato), `gentle_design*` (canvas), `mem_review`/`mem_judge` (curaduría). Cada una exige decidir qué la reemplaza antes de sacarla.

## Estado de la auditoría

| Grupo | Estado | Resultado |
|---|---|---|
| A. Memoria | cerrado | 14 → 4, ~920 tokens/turn |
| B. Coordinacion | cerrado | 15 → 3, ~670 tokens/turn |
| C. Review nativo | cerrado | 6 → 0, ~1150 tokens/turn |
| D. Investigación y asincronía | cerrado | 9 → 4, ~940 tokens/turn |
| E. Núcleo e interacción | cerrado | 10 → 5, ~1010 tokens/turn |

## Contexto que condiciona el veredicto

- **RDD está apagado globalmente** (`gentle-ai review mode status`). El review
  nativo no se dispara solo: sus herramientas solo existen si el modelo las
  invoca. Y sin el provider Go, los cuatro contratos `review-*` quedan
  inservibles (su única herramienta propia es `gentle_review_scope`, que exige
  un manifiesto del provider).
- **El gate determinista ya existe**: `prim check` (`src/check.rs`) corre los
  checks del repo y las reglas de política, y emite un receipt JSON que el CI
  sube como artifact. Es el sustituto barato del núcleo de RDD que el propio
  doc recomienda (`harness/research.md:1358-1369`).
- **El routing por rol ya está seteado** en `prim` (`.pi/subagents.json`): es
  modelo por rol, no un router por llamada, que es lo que el doc prohíbe
  (`harness/research.md:2265`).
- **La métrica del doc** (`harness/research.md:589-591`): coste total por tarea
  correctamente terminada, verificada y conforme al estándar. No tokens sueltos.

## Log

- L1 (2026-12-10, user): pide auditar la superficie de herramientas del harness
  después de crear `harness/research.md`. Se elige la auditoría de herramientas
  entre las tres candidatas (auditoría / ontología de invariantes / métrica de
  coste).
- L2 (2026-12-10, parent): inventario medido sobre el harness real: 47
  herramientas expuestas. El documento de investigación propose el método de
  las cinco preguntas pero nunca lo aplicó, y su fase 0 arranca con "recuperar
  la ruta correcta del directorio harness" porque todos sus paths dieron 404.
  La auditoría se hace localmente, contra el código instalado.
- L3 (2026-12-10, parent): auditoría cerrada por cinco exploradores de solo
  lectura, uno por grupo, con las cinco preguntas del doc. Resultado: 47
  herramientas expuestas → 16 candidatas; ~6645 → ~1955 tokens de schema por
  request (-71%). El corte no es una lista: cada tool que desaparece tiene que
  desaparecer de las instrucciones que la invocan, y cuatro de ellas
  (`todo`, `gentle_review_scope`, `gentle_design*`, la curaduría de memoria)
  no son de superficie sino de comportamiento, y quedan como decisión aparte.
- L4 (2026-12-10, parent): dos costos que el conteo de tools no ve. El
  primero: `pi-web-access` son 37.503 LOC en 105 archivos para cuatro tools
  web. El segundo: el mayor costo de las tools de Pi está en las
  DESCRIPCIONES (contratos de texto largo que se pagan en cada request), no
  en los schemas: `bash_background` sola son ~330 tokens de descripción con
  tres parámetros.
