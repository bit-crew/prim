# harness-pstack — CAG con Entry → Playbooks → Skills, y OAS generalista

Head: el harness tenía el flujo de tickets (`odd/tasks/harness-tickets.md`) pero
no la organización que lo gobierna: CAG no tenía un punto de entrada propio,
los playbooks eran una skill con seis secciones, y OAS y CAG compartían el
mismo prompt sin separación de responsabilidades.

Base: el pedido de reestructuración del dueño (2026-12-17), `task.md` y el
estado actual del harness.

## Specs

- S1 (user, 2026-12-17, verbatim): "Tu responsabilidad es implementar, no limitarte a proponer diseños."
- S2 (user, 2026-12-17, verbatim): "No reproduzcas en otros archivos la definición de `task.md`. Los agentes y componentes deben referenciarla cuando necesiten conocer sus reglas." y "No inventes requisitos ni reemplaces decisiones ya definidas."
- S3 (user, 2026-12-17, verbatim): "Restructura exclusivamente el harness dentro de Prim." y "Prioriza adaptar y reutilizar frente a reemplazar."
- S4 (user, 2026-12-17, verbatim): "OAS es el agente generalista de Prim." / "No debe convertirse en un agente especializado en programación." / "No impongas a OAS la estructura de CAG." / "No reutilices automáticamente la estructura P Stack de CAG para OAS."
- S5 (user, 2026-12-17, verbatim): "CAG es el agente especializado en ingeniería de software." y "Debe utilizar la organización Entry → Playbooks → Skills descrita en la siguiente sección."
- S6 (user, 2026-12-17, verbatim): "Entry es el único punto de entrada permanente de CAG." y "Debe ser pequeño y contener exclusivamente las instrucciones necesarias para:" — reconocer su contrato y sus límites de autoridad; comprender el ticket recibido; clasificar el trabajo; determinar complejidad, incertidumbre y riesgo; decidir qué procedimientos y capacidades necesita; construir un plan proporcional; cargar y coordinar los playbooks necesarios; integrar resultados y evidencia; mantener el progreso global; verificar que el resultado cumple el contrato; coordinar la entrega.
- S7 (user, 2026-12-17, verbatim): "Entry no debe contener procedimientos técnicos extensos ni instrucciones duplicadas de los playbooks." y "Debe aplicar progressive disclosure: cargar únicamente el conocimiento necesario para el trabajo actual."
- S8 (user, 2026-12-17, verbatim): "Implementa los playbooks definidos en `task.md`: `bug-fix`, `feature`, `refactor`, `infra`, `migración`, `investigación`." y "Cada playbook debe ser una unidad autónoma y descubrible que explique cómo abordar su tipo de trabajo, qué decisiones tomar, qué skills utilizar, qué verificaciones realizar y qué resultados devolver a Entry." y "No conviertas los playbooks en simples listas de skills ni en documentación genérica."
- S9 (user, 2026-12-17, verbatim): "Los playbooks se cargan bajo demanda. Entry selecciona uno o varios según la naturaleza del trabajo. No existe una secuencia obligatoria entre ellos." y "Un playbook puede invocar capacidades de otros procedimientos cuando sea necesario, sin duplicar sus instrucciones."
- S10 (user, 2026-12-17, verbatim): "Las skills son capacidades reutilizables que los playbooks pueden invocar." / "Deben estar separadas de los procedimientos específicos de cada tipo de tarea." / "Inspecciona las skills existentes antes de crear nuevas." / "Evita duplicaciones y skills excesivamente específicas que solo encapsulen una instrucción trivial."
- S11 (user, 2026-12-17, verbatim): "Build, Verify, Review y Ship son actividades comunes de ejecución, no playbooks independientes obligatorios. Los playbooks determinan cómo se aplican esas actividades a cada tipo de trabajo. Entry conserva la visión global y coordina su cumplimiento."
- S12 (user, 2026-12-17, verbatim): "Forward Pressure impulsa el avance y evita análisis improductivos." y "Backpressure impide avanzar sobre errores, dependencias no resueltas, contradicciones o verificaciones fallidas." y "Ambos principios aplican tanto al control global de Entry como al trabajo interno de cada playbook."
- S13 (user, 2026-12-17, verbatim): "Incorpora los enfoques que ya definimos: ODD — Gentle AI ... Ponytail — Smallest Complete Change ... Dex Horthy — Forward Pressure / Backpressure ... Philipp Schmid ... Frank Coyle ... Lydia Hallie ... Michelle Chen" y "No conviertas estos principios en capas adicionales de arquitectura ni dupliques sus instrucciones en múltiples archivos. Ubícalos donde realmente gobiernen el comportamiento."
- S14 (user, 2026-12-17, verbatim): "Mantén las instrucciones permanentes pequeñas. Las capacidades especializadas, skills y conocimientos deben cargarse cuando la tarea lo requiera." y "Incorpora las reglas de `task.md` mediante referencias, sin duplicar la especificación."
- S15 (user, 2026-12-17, verbatim): "Grilling de Matt Pocock pertenece a OAS y se utiliza para aclarar requisitos con personas cuando corresponda. No debe trasladarse a CAG."
- S16 (user, 2026-12-17, verbatim): "las memorias, responsabilidades, instrucciones y contextos de OAS y CAG deben permanecer separados." y "Evita duplicación de memoria, crecimiento innecesario del contexto y promoción automática de conocimiento sin evidencia de utilidad."
- S17 (user, 2026-12-17, verbatim): "Prioridades del proyecto: 1. Alcanzar el resultado esperado. 2. Producir código de calidad adaptado al estándar del proyecto. 3. Minimizar el coste. 4. Maximizar la velocidad. 5. Mantener seguridad. 6. Maximizar autonomía. 7. Incorporar aprendizaje cuando aporte valor sin sobrecargar el contexto."
- S18 (user, 2026-12-17, verbatim): "No modifiques código antes de comprender el impacto de los cambios." y "No introduzcas capas, frameworks ni abstracciones innecesarias."
- S19 (user, 2026-12-17, verbatim): "Principio rector: no construir un harness más grande, sino conseguir que el existente alcance el resultado esperado con menos complejidad, menos contexto y menor coste, sin sacrificar calidad ni seguridad."
- S20 (user, 2026-12-17, verbatim): "Utiliza evidencia real. No declares funcionalidades terminadas sin verificarlas." y "La documentación debe reflejar la implementación real, no un diseño idealizado."
- S21 (task.md, verbatim): "CAG carga por demanda: `entry → playbooks → skills` (referencia: P Stack)."
- S22 (task.md, verbatim): "**Playbooks:** procedimientos por **tipo de tarea** (así funcionan los de P Stack): `bug-fix`, `feature`, `refactor`, `infra`, `migración`, `investigación`. Ejemplo: `bug-fix` exige reproducir primero." y "**Skills:** capacidades reutilizables que usan los playbooks: `research`, `design`, `test`, `review` y herramientas específicas."
- S23 (task.md, verbatim): "Cada ejecutor solo recibe tickets `READY` cuyo ejecutor sea él (CAG solo toma los de CAG)." y "Solo OAS cambia el contrato. Ningún ejecutor lo modifica ni lo completa."

## Diagnóstico: del estado actual a la arquitectura objetivo

| Pieza actual | Veredicto | Destino |
|---|---|---|
| `common/instructions/principles.md` | se conserva | base común; suma el marcador de memoria y el par forward/backpressure |
| `common/instructions/style.md` | se conserva | base común |
| `common/instructions/communication.md` | se conserva | base común |
| `common/instructions/commits.md` | se conserva | base común |
| `common/instructions/router.md` | se adapta | el vocabulario de la ruta y el marcador de memoria; las duties van a Entry y a OAS |
| `agents/cag/instructions/estandar.md` | se reorganiza | se disuelve en Entry (el puntero a `estandar-codigo` y el resto de las reglas) |
| `agents/oas/instructions/oas.md` | se reorganiza | se achica: la escalera y el contrato quedan referidos a la skill `ticket`, la investigación a `research` |
| `skills/odd/` | se conserva | el método; pasa a ser la referencia que Entry carga |
| `skills/playbooks/` | se elimina | era una skill con seis secciones: no servía ni de playbook ni de discovery |
| `skills/investigacion/` | se reorganiza | pasa a `research` (capacidad, scope común) para liberar el id `investigacion` |
| `skills/migration/` | se reorganiza | pasa a `migracion` y se convierte en el playbook de migraciones |
| `skills/knowledge-base/` | se elimina | mock del RAG en Python que nada llama (`harness/audit-superficie.md`, F9 y C9); el RAG es el tool `docs` |
| `skills/delegar/` + `skills/odd/` | se adaptan | los disparadores de la delegación estaban duplicados literalmente: quedan en `delegar`, y ODD apunta |
| `skills/estandar-codigo/`, `testing/`, `review/`, `judgment/`, `cierre/`, `fix-forward/`, `runtime-verification/`, `code-navigation/`, `task-doc/`, `crear-tool/`, `groma/`, `logging/`, `architect-decisions/`, `project-setup/`, `ci-cd/`, `charts/`, `diagrams/`, `skill-design/`, `ingest/`, `consultas/`, `ticket/`, `research/` | se conservan | son capacidades: no se tocan, los playbooks las invocan |
| `manifest.toml` | se adapta | registra el Entry, los seis playbooks y los ids nuevos |
| `tools/docs` | se conserva | el almacén de los tickets y de la traza (del feature anterior) |

Lo que faltaba: el Entry, los playbooks como unidades, y la separación de las
instrucciones permanentes de OAS y CAG.

## Tasks

| ID | Spec | Route | Commit |
|----|------|-------|--------|
| W1 | S5,S6,S7,S11,S12,S13,S14 | Parent: `harness/agents/cag/instructions/entry.md` — el Entry permanente de CAG; `estandar.md` se disuelve en él | `b230497` |
| W2 | S8,S9,S10,S11,S12 | Writer: los seis playbooks (`bug-fix`, `feature`, `refactor`, `infra`, `migracion`, `investigacion`), cada uno una skill autónoma con procedimiento, decisiones, skills, verificaciones y qué devuelve a Entry | `743baca` |
| W3 | S4,S14,S15 | Parent: `harness/agents/oas/instructions/oas.md` — la instrucción del OAS, chica, con las capacidades por demanda | `4a1fa8f` |
| W4 | S10,S13 | Parent: `skills/research` (antes `investigacion`), `skills/migracion` (antes `migration`), borrado de `skills/playbooks` y de `skills/knowledge-base`, y los disparadores de la delegación en un solo lugar | `b230497`, `4a1fa8f` |
| W5 | S2,S16 | Parent: `manifest.toml` y `router.md` — el registro de lo nuevo, los scopes y el marcador de memoria | `b230497` |
| W6 | S17,S20 | Verificación: el verificador independiente y el gate del repo | commit |
| W7 | S19,S20 | Parent: la entrega — la arquitectura como quedó, con la evidencia | commit |

## Log
- L1 (2026-12-17, user): request — "Pero no hiciste ni pierda de lo qeu queria, priemro qeu todo te pedi separar todo para qeu este separado OAS de CAG a no se rqeu sea algo comun, priemro qeu todo te pedi separar todo para qeu este separado OAS de CAG a no se rqeu sea algo comun" y el texto completo de la "# Reestructuración del harness de Prim".
- L2 (2026-12-17, parent): alcance — el trabajo anterior (el flujo de tickets) es la base y se conserva; esta unidad es la organización que lo gobierna. El contrato del ticket no se duplica en ningún archivo: las instrucciones lo referencian (`ticket`).
- L3 (2026-12-17, parent): decisiones de estructura — (a) el router sigue siendo común: es el vocabulario compartido de la ruta, no una duty; las duties van en Entry (CAG) y en OAS. (b) El marcador `<!-- ODD_MEMORY -->` viaja en un archivo común siempre-cargado: si el router fuera solo de OAS, el agente de código perdería el protocolo de memoria. (c) `principles.md` es la casa común: recibe el marcador y la definición de forward/backpressure, que gobiernan en todo el harness.
- L4 (2026-12-17, parent): ids — la skill de investigación pasa a llamarse `research` (capacidad, scope común) para que el playbook `investigacion` tenga el id libre; la skill `migration` pasa a `migracion` y se convierte en el playbook de migraciones, así que no hay dos cosas parecidas con nombres parecidos.
- L5 (2026-12-17, parent): desviación de proceso — se escribieron `entry.md` y `oas.md` antes de este documento. El impacto estaba comprendido (el Entry reemplaza `estandar.md` y el OAS se achica); el documento se escribe ahora para no perder la trazabilidad.
- L6 (2026-12-17, parent): inventario — el explorador leyó las 31 skills y las 7 instrucciones. Salieron tres solapamientos concretos: `knowledge-base` contra `ingest` (el primero es un mock en Python que nada llama, el segundo usa el tool `docs`), `delegar` contra ODD (los disparadores estaban copiados literalmente) y `migration` contra el skill `playbooks` (resuelto al convertir la primera en el playbook `migracion`).
- L7 (2026-12-17, parent): cortes — `knowledge-base` se elimina (F9 y C9 de `harness/audit-superficie.md`, que el dueño había dejado sin decidir; ahora el RAG es `docs ingest` + `docs search`) y los disparadores de la delegación quedan solo en `delegar`. `architect-decisions` y `skill-design` se conservan: la primera es la capacidad "Design" y la segunda es la referencia del formato de skills en runtime.
- L8 (2026-12-17, parent): contexto — el bloque siempre-cargado del agente de código queda en las instrucciones comunes más el Entry; el del OAS, en las comunes más su instrucción. El detector de solapamiento entre `review`, `judgment` y `cierre` queda anotado: `review` mira el diff, `judgment` lo hacen dos jueces ciegos y `cierre` evalúa la entrega. No se tocan porque los roles son distintos; los playbooks nombran cuál usar.
- L9 (2026-12-17, parent): la escalera del intake vive en la skill `ticket` (con el puntero a `task.md` §1) y no en la instrucción del OAS: una sola copia y las instrucciones permanentes quedan chicas.
- L10 (2026-12-17, parent): contexto — el bloque siempre-cargado del agente de código pasó de 1778 a 2044 palabras y el del OAS de unos 1850 a 2034. Crece porque el Entry carga las duties del rol (que `estandar.md` no tenía) y porque los enfoques de la casa, que se pagaban en cada prompt, pasaron a la skill `odd`. Las instrucciones del OAS se achicaron de 589 a 452 palabras y las del agente de código de 265 a 462: el Entry es más grande porque tiene más duties, no porque repita a los playbooks.
- L11 (2026-12-17, parent): los playbooks salieron de dos writers, con la plantilla y el contexto común. Cada uno nombra las capacidades que invoca y no repite su contenido: `infra` llama a `runtime-verification` y `ci-cd` sin reescribirlos, `investigacion` llama a `research` y `consultas`, `bug-fix` a `testing` y `fix-forward`.
- L12 (2026-12-17, parent): W2 (`743baca`) — los seis playbooks, 573 lineas en total: `bug-fix` 85, `feature` 91, `refactor` 86, `infra` 100, `migracion` 120, `investigacion` 91. `migracion` es el playbook que era la skill `migration`: el renombre evita dos cosas parecidas con nombres parecidos.
- L13 (2026-12-17, verificador independiente): 22 de las 23 specs cumplen. Cuatro hallazgos: (1) S15 incumplido: el instalador instala `grilling` para Pi (el agente de codigo) y la skill `odd` (común) mandaba a usarla en la fase Clarify; (2) el playbook `infra` citaba `ci-cd`, que es scope del OAS y el agente de codigo no la tiene; (3) `harness/skills/README.md` nombraba la ruta vieja `harness/instructions/`; (4) una variable sin usar en el test de integracion de los tickets.
- L14 (2026-12-17, parent): las cuatro correcciones — `grilling` sale de la instalacion de Pi (el instalador la limpia igual al desinstalar, con una lista aparte), la fase Clarify de `odd` dice que la entrevista es del OAS y que el agente de codigo pregunta o escala por el ticket, el playbook `infra` aclara que el gate es `prim check --strict`, el README de las skills nombra las rutas reales y el test deja de tener la variable suelta.
- L15 (2026-12-17, parent): pendiente que el verificador dejo explicitado — el OAS todavia no tiene un camino de instalacion propio para las skills externas (`grilling`): el instalador de este repo solo instala para Pi. Queda anotado para cuando exista el adapter de ZeroClaw.
- L16 (2026-12-17, parent): la inconsistencia de la entrevista — el upstream define dos skills: `grill-me` (la entrada que dispara la persona, con `disable-model-invocation`) y `grilling` (el procedimiento que esa entrada llama). El harness instalaba solo `grilling` y no nombraba la entrada. Ahora instala la pareja, y las instrucciones nombran las dos: la persona dispara `grill-me`, el OAS usa `grilling` para el procedimiento (rondas, frontera, respuesta recomendada).

## La arquitectura implementada

**El agente de código (Pi)** carga siempre: las instrucciones comunes (`principles`, `router`, `style`, `communication`, `commits`) y `entry`, su punto de entrada. El Entry clasifica el trabajo, elige el playbook y coordina el ciclo; los playbooks son seis skills que se cargan bajo demanda; las capacidades (`estandar-codigo`, `testing`, `review`, `runtime-verification`, `fix-forward`, `code-navigation`, `groma`, `delegar`, `task-doc`, `research`, `consultas`, `ticket`, `odd`) se cargan cuando el trabajo las pide.

**El asistente (ZeroClaw)** carga siempre: las mismas instrucciones comunes y `oas`. No tiene playbooks: sus capacidades son `ticket`, `research`, `ingest`, `consultas`, `charts` y `diagrams`, el tool `docs` (el RAG: `docs ingest` y `docs search`) y el `grilling` externo para aclarar requisitos.

**El contexto siempre-cargado** (palabras): el agente de código 2044, el asistente 2034. Antes: 1778 y unos 1850. Crece por el Entry (que tiene las duties del rol) y porque los enfoques de la casa pasaron de `principles` a la skill `odd`.

**Lo que se cortó**: `skills/playbooks` (seis secciones en una skill), `skills/knowledge-base` (mock del RAG en Python que nada llama), `agents/cag/instructions/estandar.md` (disuelto en el Entry) y los disparadores de la delegación duplicados (quedan en `delegar`).

**Lo que quedó pendiente**: la plataforma externa de tickets (no se decide acá), el recorte de `communication.md` y `principles.md` (C3 y C6 del `harness/audit-superficie.md`, que el dueño no aprobó) y los recortes C10 a C12 de la misma auditoría (`architect-decisions`, `skill-design` y declarar `check_skill`).
- L12 (2026-12-17, parent): cierre de la unidad. Verificacion independiente: 22 de 23 specs cumplen, los 4 hallazgos corregidos. El gate del repo pasa (7 checks) y el hook de pre-push lo corre antes de cada publicacion. La rama quedo con 64 commits contra `origin/main`; la forma de publicar (un PR o una cadena por unidad de trabajo) es del dueno, porque el repo no tiene `gh` ni token en el entorno para abrirlo desde aca.
