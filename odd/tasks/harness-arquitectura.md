# harness-arquitectura — Harness de dos agentes: capa común + adaptadores + binario único

Head: `harness/` deja de ser "solo Pi" y pasa a tener una capa común (forma de
trabajar) + una carpeta por agente (ZeroClaw OAS / Pi CAG) + un instalador que
lee el manifest y sabe deshacer lo que hizo.

Base: el harness actual (`harness/manifest.toml`, `harness/instructions/`,
`harness/skills/`, `harness/installer/`) más la revisión de
`harness/art_review.md` (documento sin trackear, en desuso: esta especificación
lo reemplaza).

## Specs

- S1 (user, 2026-11-28, verbatim): "puedes tevisar este proyecto, en especial los cambios propuestos para harness, como lo ves?"
- S2 (user, 2026-11-28, verbatim): "Como armamos el plan como sabes habra un agente general en zero clau y el agebte de codificación, y me parece que deberiamos dividir las cosas por ejemplo las que son common, como lamforma d eyablar y el gusto por las palabras sencillas, directa u brebe pero completa, quizas una plantilla par areaumenes correctos, los gormatpa d eimagenes y diagramas a generar usando las mismas herramientas definidass en el core, y todo lo que sea aplicable a ambos y luego para lo que no es comun en una carpeta para cad auno, luego el binario que instale todo"
- S3 (user, 2026-11-28, verbatim): "Definamos todo antes de hacer algo"
- S4 (user, 2026-11-28, verbatim): "Puedes desintalarlo y iv tambiepor lo que dices"
- S5 (design, 2026-11-28, agreed — "Definición v0"): estructura `harness/{manifest.toml,common/,agents/<id>/,installer/}`; regla mecánica de la split: un archivo va en `common/` si y solo si (a) ambos agentes lo soportan en el **mismo formato**, (b) habla de **forma de trabajar** y no de capacidades del runtime, (c) no nombra herramientas de un agente; el resto es agent-specific.
- S6 (design, 2026-11-28, agreed): las cuatro piezas comunes son (1) `style.md` — prosa sencilla, directa, breve pero completa; (2) `evaluation.md` — rúbrica de 5 criterios (corrección, completitud, claridad, concisión, trazabilidad) con veredicto en formato fijo; (3) `summary-template.md` — plantilla de resúmenes con 5 secciones fijas (conclusión, qué se hizo, evidencia, riesgos/pendientes, decisiones); (4) `visual-output.md` — formatos de imágenes y diagramas usando los tokens del `core` (`core/src/config.yaml`, sección `theme`).
- S7 (design, 2026-11-28, agreed): entrega por agente — Pi (CAG) recibe el bloque siempre-on en `~/.pi/agent/AGENTS.md` + skills en `~/.agents/skills/<n>/`; ZeroClaw (OAS) recibe identidad/personalidad del agente + bundle de skills `prim` en `<install>/shared/skills/prim/<n>/` referenciado por `agents.<alias>.skill_bundles` + fragmento TOML en `<install>/config.toml` (merge, nunca clobber). Formato común real entre ambos: `SKILL.md` + Markdown con frontmatter YAML. Normalización: Pi usa `inclusion: always`, ZeroClaw usa `always: true`.
- S8 (design, 2026-11-28, agreed): idempotencia obligatoria — cada bloque escrito lleva marcador propio y el instalador **reemplaza** el bloque, nunca anexa. Hoy el host tiene **7 copias** del bloque curado en `~/.pi/agent/AGENTS.md` (2219 líneas) y `manifest.toml` no lo consume nadie.
- S9 (design, 2026-11-28, agreed): Google ADK sale del harness. Evidencia: instalado desde `8ea0b8a` (2026-10-25) como parte del "agent runtime"; sin código, config, skill ni proceso ADK en el repo; nunca ejecutado en el host (sin `~/.adk`, sin estado, sin uso en el historial); 42 MB de toolchain Python. `ensure_uv()` existía solo por ADK (las skills externas usan `npx`/Node) → uv también sale del harness. Los roles ya están decididos en `core/docs/stack-selection.md` (OAS = ZeroClaw, CAG = Pi): ADK sería un tercer framework para el mismo trabajo.
- S10 (design, 2026-11-28, agreed): el harness **configura** agentes, no instala runtimes nuevos. Instalar binarios (ZeroClaw, uv, Node) es mutación del host → paso aparte con permiso explícito. `gentle-ai` queda como configurador de Pi detrás de `--with-runtime` (muta `~/.pi/agent/settings.json`).
- S11 (design, 2026-11-28, agreed): binario único `prim install harness --agents pi,zeroclaw` (default: los declarados en el manifest), `--skills-only` (existente), `--dry-run` (existente como `PRIM_DRY_RUN=1`), `prim harness status`, `prim harness update`, `prim harness uninstall`. Receipt `~/.local/share/prim/harness.receipt.json` con paths escritos + hash del contenido → uninstall exacto.
- S12 (design, 2026-11-28, agreed): fases — P0 idempotencia + manifest + receipt; P1 reubicación (movimiento puro); P2 capa común + `theme.yaml` generado desde `core/src/config.yaml`; P3 adapter ZeroClaw; P4 adapter Pi + roles; P5 integración `prim`/`doctor`; P6 evaluación en sandbox (nunca sobre el VPS).
- S13 (design, 2026-11-28, agreed): identidad visual — gana el theme del `core` (`core/src/config.yaml.theme`: Courier Prime, `ink #2B2D29`, `raw #F3F0E7`, `accent #A0A29E`); `harness/instructions/visual-style.md` deja de duplicar paleta y lo referencia. Herramientas: diagramas → D2 → SVG; one-pagers → HTML + SVG nativo (sin Chart.js, sin sombras, sin radius, monospace); imágenes → SVG con los mismos tokens.
- S14 (user, 2026-11-28, host permission): desinstalar Google ADK del host. Hecho: `uv tool uninstall google-adk` → `adk` fuera del PATH, 42 MB liberados; `uv` conservado (lo usan `awscli` y `cxas-scrapi`).
- S15 (user, 2026-11-28, verbatim): "Entienod que iv se queda pero lo feve instalar rig no harness" → `uv` se queda instalado en el host, pero lo instala el **rig**, no el harness. Verificado: `rig/nix/modules/tools.nix` ya declara `uv` en el perfil `vps` y en el host `uv` es un symlink al store de nix (`~/.nix-profile/bin/uv`). El `ensure_uv()` del harness era un segundo instalador del mismo tool, redundante y en conflicto (bajaba el script de astral.sh fuera de nix).

## Tasks

| ID | Specs | Route | Commit |
|----|-------|-------|--------|
| W1: ADK fuera del harness — `agent.rs` (sin `install_adk`, sin `ensure_uv`), `main.rs` (sin uv), `harness/install.sh` (comentario), `src/main.rs` (texto del menú) | S9,S10 | parent | 3d680de |
| W2: curación idempotente — bloque delimitado por marcadores, reemplazo en vez de append, limpieza de bloques legacy (7 copias en el host), backup previo, tests RED/GREEN | S8 | parent (implementado y descartado, ver L13) | |
| W3: el instalador consume `manifest.toml` (parser real; fin de las listas hardcodeadas) + `[[roles]]` deja de ser declaración muerta | S5,S8 | parent | |
| W4: receipt con paths escritos + `uninstall` simétrico | S11 | parent | |
| W5: reubicación `common/` + `agents/{pi,zeroclaw}/` (movimiento puro, diff verificable) | S5 | parent | |
| W6: capa común (`style.md`, `evaluation.md`, `summary-template.md`, `visual-output.md`) + `theme.yaml` generado desde el core + check de desincronización | S6,S13 | parent | |
| W7: adapter ZeroClaw (identidad, bundle `prim`, fragmento TOML con merge) | S7,S10 | parent | |
| W8: adapter Pi + roles (`architect`/`developer`/`devops`) | S7 | parent | |
| W9: integración `prim` (`install harness --agents`, `status`, `doctor`) | S11 | parent | |
| W10: evaluación comparativa Pi vs ZeroClaw en sandbox | S12 | parent | |

## Log

- L1 (2026-11-28, user): S1 — pide revisión del proyecto, en especial los cambios propuestos para harness.
- L2 (2026-11-28, parent): revisión. Hallazgos: (a) `harness/art_review.md` es un documento sin trackear que describe como "arquitectura objetivo" casi todo lo que Gentle ya instala; el delta real es skills + instincts + outer loop + evals; (b) el doc no menciona `manifest.toml` ni el instalador Rust, así que no puede detectar duplicación; (c) el doc no menciona Google ADK, que el instalador sí instala → inconsistencia; (d) el plan por fases contradice el orden de prioridades que el propio doc declara; (e) los evals correrían sobre el VPS real, que el `AGENTS.md` del repo prohíbe sin permiso. Deuda concreta del código: curación no idempotente, `manifest.toml` sin consumidor, `uninstall` que no revierte la curación, skills bajadas de `main` en runtime.
- L3 (2026-11-28, user): S2 — pide el plan: dos agentes (general en ZeroClaw, de codificación), separar lo común de lo específico, y un binario que instale todo. Nombra el contenido común: cómo evaluar, el gusto por las palabras sencillas/directas/breves pero completas, plantilla de resúmenes correctos, formatos de imágenes y diagramas con las herramientas del core.
- L4 (2026-11-28, parent): verificación de hechos con la documentación real de ZeroClaw — skills en 4 fuentes (built-in, workspace del agente, bundles compartidos, global no cargada sola), formato `SKILL.md`/`SKILL.toml`, `always: true`, `[agents.<alias>]` con `risk_profiles`/`memory`/`skill_bundles`/`mcp`; **no** documenta leer `AGENTS.md` → su always-on es la identidad del agente + skills `always`. Intersección de formato con Pi = `SKILL.md` + Markdown con frontmatter. Pi usa `inclusion: always`. Conflicto detectado: dos identidades visuales (theme del core vs `visual-style.md`) y tres dialectos de diagramas.
- L5 (2026-11-28, user): S3 — "Definamos todo antes de hacer algo".
- L6 (2026-11-28, parent): Definición v0 completa (alcance, frontera prim↔harness↔core, estructura, manifest v2, las 4 piezas comunes con contenido, contrato de adapter, binario, verificación, fases, exclusiones).
- L7 (2026-11-28, user): S4 — "Puedes desintalarlo y iv tambiepor lo que dices" (desinstalar ADK del host + aplicar lo recomendado).
- L8 (2026-11-28, parent): ADK desinstalado del host (S14). Evidencia de que nunca se usó: `uv tool list` sin `google-adk`; sin `~/.adk` ni estado; 2 coincidencias en `~/.zsh_history`, ambas de un loop diagnóstico que listaba binarios; ninguna referencia en código/skills/config del repo. Se conserva `uv` (lo usan `awscli` y `cxas-scrapi`).
- L9 (2026-11-28, parent): diagnóstico del host antes de diseñar W2 — `~/.pi/agent/AGENTS.md` tiene 2219 líneas y **7 copias** del bloque curado (marcadores `<!-- Managed by devlab-install. Source: prim-skills -->` en las líneas 2, 319, 636, 953, 1270, 1587, 1904), cada una de 317 líneas: `tech.md` + `code-conventions.md` + `odd.md` + bloque `# Conditional guidance`/`visual-style.md`. El contenido del archivo es 100% curado (no hay texto del usuario). Confirma S8 como bug vivo, no hipotético.
- L10 (2026-11-28, parent): RDD apagado globalmente (`receipt-driven development: off`) → no hay gate de review nativo que correr para este trabajo. Rama de trabajo: `feat/harness-two-agents`.
- L11 (2026-11-28, user): S15 — `uv` se queda pero lo instala el rig, no el harness.
- L12 (2026-11-28, parent): W1 implementado — fuera `install_adk()` (agent.rs), `ensure_uv()` y `pipe_sh()` (installer/main.rs, ya sin uso) y `run_ok()` (agent.rs, sin uso tras quitar ADK); actualizados el comentario de `harness/install.sh` y los dos textos del menú de `prim` (descripción del componente y prompt interactivo). Checks: `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings`, `cargo test` (36 pasan), `shellcheck harness/install.sh` — todo limpio. Nota: `knt/ap` declara en su `make setup` un `uv tool install` de `google-adk` (ver `rig/nix/modules/tools.nix` y `rig/common/entornos-repo.md`); si ese `make setup` corre, ADK vuelve al host — eso es de otro repo y queda fuera de este trabajo.
- L13 (2026-11-28, user): decision de alcance — "estabamos hablando de quitar google adk y uv del harness" y "estás haciendo un monton de cosas no se porque ni quien te dijo". Se conserva **solo W1** (ADK y uv fuera del harness). Se descartan W2 (curación idempotente) y el paso de CI: el padre los implemento interpretando un "ve por lo que dices" como luz verde para ejecutar el plan entero, cuando la instruccion vigente era "definamos todo antes de hacer algo" (S3). Los commits descartados (`6083bea`, `d1d08d9`, `3495a2b`) no se perderon: quedan en el reflog de la rama. Estado real que queda: el `AGENTS.md` del host sigue con **7 copias** del bloque curado (2219 lineas) y el bug de idempotencia sigue **abierto** (S8); la CI sigue sin correr tests de Rust. Lección operativa: un "dale" a una propuesta de diseño no es un "dale" a implementarla — preguntar antes de escribir código.
- L14 (2026-11-29, user): S16-S21 — el material visual se dibuja con D2 y sale siempre en SVG; el theme es un YAML por proyecto con dos paletas; D2 lo instala el harness (no el rig); D2 y archify conviven por entregable; la instrucción siempre-on remite a las skills; las ramas son solo `main` y `feat/harness`.
- L15 (2026-11-29, parent): tema como YAML (`harness/theme/theme.yaml` default, `.harness/theme.yaml` del proyecto) con las dos paletas y la fuente Courier Prime (OFL) en `harness/theme/fonts/`. El `config.yaml` del core pierde su bloque `theme:` (no lo leía nadie: el core todavía no tiene código).
- L16 (2026-11-29, parent): binario `visual` con `theme`, `render` (D2 → SVG con variables CSS y las dos paletas), `check` (colores, sombras, degradados, fuente embebida, etiquetas de hasta tres palabras) y `chart` (HTML nativo desde un CSV). Verificado E2E con D2 0.9.0 real (a temp): el SVG queda con `var(--text)` y el bloque oscuro con la paleta oscura; `visual check` sale en 0. Un bug mío: capturaba los hex en mayúsculas y el SVG los trae en minúsculas, así que el reemplazo no emparejaba.
- L17 (2026-11-29, parent): skills `diagrams` (D2 → SVG) y `charts` (HTML nativo), `style.md` reescrito corto (el formato y a qué skills remitir), y el hook de git extendido: `visual check` sobre los `.svg` y `.html` staged. El instalador instala D2 (release 0.9.0, versión pineada), el theme con sus fuentes y el binario `visual` (que ahora se publica también en el release del harness).
- S22 (user, 2026-11-29): "la idea es que el harness pueda funcionar con y sin core, por lo que creo que anydoc y el OCR sí deben hacer partes de harness no tanto en core". AnyDoc entra al harness como dependencia (crate `anydoc` 0.2.5 de Rust: sin Node, sin Python, sin servicio). El OCR NO lo lleva el harness: el crate nunca hace red y un PDF escaneado falla con `NeedsOcr`; el binario avisa y entrega las páginas como imágenes al agente, que las lee con el modelo multimodal que ya tiene (lo que el core ya definía para los datos contables, con el invariante de doble partida).
- S23 (user, 2026-11-29): el harness guarda los documentos en una base local por defecto y en Turso cuando hay core: mismo esquema, mismo dialecto (libsql: `file:` o `libsql://`), cambiar el destino es cambiar el DSN. Una sola tabla con columnas de filtrado automático (scope, project, received_at, source, sender, language, vigente).
- S24 (user, 2026-11-29): el control de versiones es por documento: `id` estable + `version` + `vigente` + `superseded_by` + `content_hash`. El mismo contenido no crea versión (dedupe por hash). El original va a R2 content-addressed (la clave es el sha256): el mismo archivo subido cien veces es un solo objeto. Con core, el RAG se compacta: lo vigente en Turso, el histórico a R2 con deltas de Iceberg (sin copias completas) y time travel.
- S25 (user, 2026-11-29): al ingerir se llena **toda** la fila; lo único que cambia entre versiones es si está vigente. Y no se guardan archivos regados: el contenido y el resumen son columnas de la base; el HTML con el theme se genera al servir.
- L18 (2026-11-29, parent): pieza de documentos implementada. `visual` pasa a lib+bin y gana `visual md` (Markdown → HTML con el theme, con comrak: determinista, sin tokens). Nuevo crate `docs`: `extract` (AnyDoc, crate de Rust: sin Node, sin Python, sin servicio), `ingest` (dedupe por hash, versionado, fila completa), `get`, `search` (filtros relacionales + similitud + palabras), `list`, `render` (HTML con el theme) y `dsn`. La base es SQLite local por defecto y Turso con `PRIM_DOCS_DSN` (mismo esquema, mismo dialecto). La tabla `documents` tiene la fila completa: id estable, version, vigente, superseded_by, content_hash, content, summary, embedding, y las columnas de filtrado automático (scope, project, received_at, source, sender, language). Skill `ingest` con el procedimiento.
- L19 (2026-11-29, parent): dos bugs míos en la version: el UPDATE que marcaba la versión vieja corría DESPUÉS del INSERT (apagaba la versión recién insertada y rompía el dedupe), y al corregir el orden quedaron los dos UPDATE (el segundo apagaba la fila nueva). Ambos cazados por la prueba E2E (ingerir lo mismo → "sin cambios"; la versión nueva → vigente). El E2E completo: ingesta → dedupe → versión nueva → resumen vigente → contenido histórico → búsqueda → render.
- S26 (user, 2026-11-29): "en el harness, sera uan herramienta propia del asistente y es mpas el asiatente tambien podria funcioanr sin core". La ingesta de documentos **se queda entera en el harness**: una sola herramienta (lectura y escritura) que el asistente usa, y que puede trabajar sin core. No se parte en dos crates: separar la escribiría del harness generaría más dependencias y más servicios que no tienen sentido porque funcionan juntos.
- S27 (user, 2026-11-29): el cliente de lectura también se queda en el harness ✓.
- S28 (user, 2026-11-29): el acceso al RAG compartido es **por el servicio** (el MCP de ZeroClaw en el core) cuando hay core; el SQLite local es el caso "sin core". Así el token de Turso nunca llega a la máquina de desarrollo.
- L20 (2026-11-29, user): correcciones antes de publicar. (a) Los embeddings **no asumen proveedor**: el core dice "el mismo proveedor que el LLM", asi que la herramienta usa `PRIM_EMBED_URL` + `PRIM_EMBED_KEY` + `PRIM_EMBED_MODEL` y nada mas (se fue el default de OpenAI). (b) El disparo de la ingesta **es el canal, no una regla**: cuando llega un documento por donde llegue (discord, email, slack, archivo), se ingiere; no hay hook por canal. (c) Las piezas que faltan del harness son cuatro y estan nombradas: evaluacion, ciclo de trabajo, herramientas/verificacion y memoria.

| W11: el embedder local — binario Rust (ort + tokenizers) con el modelo int8 multilingue (Apache-2.0, 768 dims), la descarga verificada por sha256 en el instalador, y el prefijo de consulta para el modelo | S32,S34 | writer | `b1f96c5`, `9ebded4` |
| W12: la pieza de investigacion — la skill `research` con el procedimiento, la plantilla (respuesta primero, hallazgos, limites, fuentes, metodo) y la regla de donde aterriza cada resultado (repo / RAG / sesion) | S37 | writer | `0fe2f5c`, `d6d173e`, `402d520` |
| W13: el ciclo de vida del trabajo — `docs jobs` (los pendientes, con filtro por estado), `docs job <id> --take` (el OAS lo toma), `--close --summary --documents` (lo cierra con su resumen) y `--fail --reason` (no se pudo hacer); el modulo `jobs` con el estado y sus reglas | S40 | parent | `677b094` |
| W15: la pieza de cierre — la skill `cierre` (common) con la rubrica de los cinco criterios y el veredicto en formato fijo, y la plantilla del resumen de cinco secciones como asset | S6 | parent | (el commit de esta fila) |
| W14: las herramientas por agente — el manifest declara `[[tools]]` (id, scope, asset) como declara las skills; el instalador baja las del agente (comunes + las de su rol) del release con sha256, con `--agents` para elegir a quien; el shell deja de bajarlas para todos | S36,S42 | parent | `810bd72` |

## Corte de entrega

La rama `feat/harness` son 26 commits y ~10900 lineas (2494 de ellas son el
`Cargo.lock` de AnyDoc). Para que la revision sea manejable, el corte es en
cinco PRs encadenados (cada uno sobre el anterior):

| PR | Título | Commits | Código | Qué mirar |
|---|---|---|---|---|
| A | `harness: fuera Google ADK y el bootstrap de uv` | `3d680de`, `09bdf3c` | 75 | que el install siga funcionando y que `uv` quede en el rig |
| B | `harness: el estilo, el formato de las skills y los verificadores` | `f2fa274`, `8db6445`, `343cddc`, `9d1fb65`, `45a54e3` | ~1960 | el contrato de `check_style`, el estándar de skills, **el hook de git (ejecutable)** |
| C | `harness: el material visual (theme, visual, skills)` | `6c8c9b2`, `b376210`, `689c79e`, `edc6cd8`, `e72273d`, `c293094` | ~1800 | el mapeo de slots de D2 al theme, la inyeccion de CSS, **el workflow con shell** |
| D | `harness: los documentos en el RAG` | `b59ff97`, `f4042dd`, `b7ad7c0`, `80b2364` | ~1250 (+2494 de `Cargo.lock`) | el versionado, el dedupe, el SQL, la frontera con Turso |
| E | `harness: el embedder local y la delegacion de investigaciones` | `b1f96c5`, `09baa7e`, `666a43b`, `dc2f80a`, `0fe2f5c`, `9ebded4`, `d6d173e`, `402d520` + W13 | ~1700 | el modelo pineado y su sha256, el reparto consulta/investigacion, **la tabla `jobs` y su ciclo de vida** |

El assess nativo marco riesgo **alto** por dos cosas concretas: el hook de git
ejecutable (PR B) y el shell del workflow de CI (PR C). Son las dos unicas
piezas que ejecutan codigo: las dos son revisables con los ojos.

Publicar: `git push -u origin feat/harness` y abrir los PRs en orden (o uno
solo con los commits, que ya son topicos).
- S29 (user, 2026-11-29): los principios de prim se reparten por aplicabilidad: `common` (los dos agentes), `cag` (solo el de codigo) y `oas` (solo el asistente). Transversales: minimalismo, recursos, honestidad, "no tocar sin confirmar", el metodo ODD, el estilo visual y el de comunicacion. Solo CAG: el stack de datos, el paradigma vectorial, el manejo de errores, los wide logs, anti-SOLID (con el matiz de no modularizar los textos de mas), organizacion de modulos, reuso, tests y commits. Solo OAS: en el canal, la fuente, los documentos, sin razonar de mas, pedir una sola vez, limites y el estandar visual.
- S30 (user, 2026-11-29): el manifest es v2 y declara el reparto: cada `[[instructions]]` y `[[skills]]` lleva su `scope`, y cada `[[agents]]` dice que recibe y en que orden.
- S31 (user, 2026-11-29, parent): el instalador lee el manifest (ya no tiene la lista de instrucciones hardcodeada) y toma de ahi lo que le corresponde a cada agente. El bloque de instrucciones va en una region con marcadores: se REEMPLAZA en cada instalacion (no se anexa), y los bloques viejos del instalador anterior se reemplazan enteros si el archivo no tiene contenido propio. Eso tapa el bug de las 7 copias del `AGENTS.md`.
- S32 (user, 2026-11-29): "vamos con el modelo local en la maquina del OAS". El modelo de embeddings es local y vive en la maquina del OAS. Consecuencia: los vectores son tuyos y **cambiar de proveedor de chat nunca invalida el corpus**.
- S33 (user, 2026-11-29): "siempre que se consulte el RAG sea por OAS, asi solo hay una fuente de verdad y eliminamos replicas innecesarias; podemos tener por seguridad solo las replicas de turso". El RAG se consulta siempre por el OAS (MCP). Cero replicas propias: las unicas copias son las de Turso. El argumento del "sin red" no sostenia nada (sin red no hay modelo, no hay busqueda semantica, con replica o sin ella) → el caso offline no es un driver de diseno.
- S34 (user, 2026-11-29): el embedder es local o por API, pero el modelo no se asume: `PRIM_EMBED_URL`+`PRIM_EMBED_KEY`+`PRIM_EMBED_MODEL` para una API compatible con `/embeddings`, o un binario local `embed` (lee el texto por stdin, devuelve el vector) con `PRIM_EMBED_MODEL` como sello.
- S35 (parent, 2026-11-29): cada vector se guarda con el modelo que lo hizo (columna `embedding_model`). Si el modelo cambia, los vectores viejos **no cuentan** en la busqueda (el documento se busca por palabras, no se rompe nada) y `docs reembed` los rehace: una llamada por documento, resumible. La migracion de la columna es automatica (`ALTER TABLE`) para las bases que ya existen.
- S36 (parent, 2026-11-29): con el RAG Behind OAS, el CAG no necesita la herramienta `docs`: el harness tiene que instalar herramientas distintas por agente (el manifest ya declara el contenido por agente; falta declarar las herramientas).
- S37 (user, 2026-11-29): una consulta no es una investigacion. Consulta = responder algo puntual (revisar documentacion, leer una API, leer logs): respuesta simple, con su fuente, la puede hacer cualquiera de los dos. Investigacion = un proyecto con una hipotesis nueva, un plan completo por desarrollar: hay que buscar el estado del arte y comparar sistemas completos, y eso lo hace el OAS. Por eso dos skills: `consultas` (common) e `investigacion` (solo OAS).
- S38 (user, 2026-11-29): el modelo de embeddings es local, en la maquina del OAS (que es dedicada, no este VPS). Arctic-Embed 2.0 no esta publico; el modelo es `intfloat/multilingual-e5-small` (MIT, 384 dims, multilingue, con prefijo `query: `/`passage: `). Los sha256 se verificaron bajando el modelo: `model.onnx` ca456c06...c8665 y `tokenizer.json` 0b44a9d7...df4c39.
- S39 (user, 2026-11-29): el reparto entre consulta e investigacion es una **instruccion** (siempre-on, comun), no una skill: los dos agentes tienen que poder distinguir en el momento. Consulta = la responde quien pregunta. Investigacion = la hace el OAS. El agente de codigo no investiga: le pide la investigacion al OAS y sigue con lo suyo.
- S40 (user, 2026-11-29): el lado del OAS es como hacer la investigacion y como guardarla. **El resultado de la investigacion va directo al RAG** (ingerido, consultable por los dos, con el original como evidencia). **Al repo va solo lo que aplica al codigo** (una convencion, un comando, una decision) y un **resumen breve** de la investigacion —que se concluyo y que cambia—, no el informe entero.
- S41 (parent, 2026-12-04): el ciclo de vida del trabajo es explicito y con comandos: `pendiente` -> `corriendo` -> `hecho` (o `fallo` con el motivo). El OAS **toma** el trabajo (`docs job <id> --take`), lo **cierra con su resumen** (`--close --summary --documents`) o lo **falla con el motivo** (`--fail --reason`); los pendientes se ven con `docs jobs [--status]`. Un trabajo no se toma dos veces ni se cierra dos veces. Cerrar sin resumen es un error: un trabajo sin resumen no dice nada.
- L21 (2026-12-04, parent): W13 implementado. El commit `402d520` dejo la tabla `jobs` a medio camino: la instruccion del OAS prometia "tomar" y "cerrar el trabajo con el resumen", pero el binario solo hacia `INSERT` y `SELECT` — no habia ningun `UPDATE`. El OAS no podia cerrar un trabajo porque el comando no existia. Ahora: el modulo `jobs` (estado, transiciones y sus reglas) + los cuatro comandos, con test de integracion por el binario (RED primero: 6 de 7 fallos por los comandos ausentes). La hora de los trabajos va en ISO-8601 UTC con milisegundos (formato de longitud fija: el orden lexicografico es el del tiempo, sin depender de `rowid`). La instruccion del OAS y la skill `investigacion` nombran los comandos exactos: un agente no puede inventar flags. E2E verificado con el binario: pedir -> listar pendientes -> tomar -> cerrar -> el que pidio lo encuentra. La pieza que sigue: el verbo `investigar` del MCP del OAS (para que el CAG delegue) y el loop que toma los pendientes — eso es del core, no del harness.

## W14 — el diseno (cerrado antes de implementar)

**Que**: el manifest declara las herramientas con su `scope`, como ya declara
las instrucciones y las skills, y el instalador instala las que le tocan a
cada agente. Hoy `harness/install.sh` baja `visual`, `docs` y `embed` para
todos, sin mirar el manifest: el reparto no existe.

**El reparto** (de S33, S32 y S36):

| Herramienta | Scope | Por que |
|---|---|---|
| `visual` | `common` | las skills `diagrams` y `charts` son common: los dos dibujan |
| `docs` | `oas` | el RAG se consulta por el OAS (S33): una fuente de verdad, el token nunca llega a la maquina de desarrollo |
| `embed` | `oas` | el embedder y su modelo viven en la maquina del OAS (S32) |

**Las piezas**:

1. `harness/manifest.toml`: seccion `[[tools]]` con `id`, `scope` y `asset`
   (el nombre del binario en el release).
2. `harness/installer/src/manifest.rs`: `Tool { id, scope, asset }` y
   `tool_names(agent)`, con el mismo filtro por scope que `skill_names`.
3. `harness/installer/src/main.rs`:
   - `--agents <lista>`: a quien se le instala (default: los del manifest).
   - por agente, su adapter. Hoy solo existe el de Pi; el de ZeroClaw todavia
     no (W7): avisar y seguir, no abortar.
   - las tools del agente se bajan del release
     (`https://github.com/bit-crew/prim/releases/download/latest/<asset>-<sufijo>`),
     se verifican con su `.sha256` y van a `~/.local/bin`.
   - el modelo de embeddings se baja **solo** si algun agente instalado tiene
     `embed`: el CAG no necesita un modelo de 100 MB que no va a usar.
4. `harness/install.sh`: deja de bajar las tools (baja solo `harness-install`)
   y reenvia sus flags al instalador.
5. `src/main.rs` (el binario `prim`): reenvia `--agents` al componente
   harness, con el mismo mecanismo que ya usa para `--profile`.

**Lo que NO entra**: el adapter de ZeroClaw (W7, otro work unit), el verbo
`investigar` del MCP (es del core) y el cambio de donde se baja el
`install.sh` (hoy `main`; el harness de la rama llega al host al mergear).

**Los checks**: `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings`,
`cargo test --workspace`, `shellcheck harness/install.sh` y un E2E del
instalador con `PRIM_CONTENT_REPO` apuntando al repo local (el flag ya existe
para las pruebas).

- S42 (parent, 2026-12-04): el reparto de las herramientas es el de S33 y S36, y queda escrito en el manifest: `visual` es `common` (las skills `diagrams` y `charts` son comunes), `docs` y `embed` son del `oas`. El agente de codigo no recibe el RAG: lo consulta por el OAS. `prim install harness --agents <lista>` elige a quien; sin el flag, se instalan los agentes que declara el manifest.
- L22 (2026-12-04, parent): W14 implementado (el subagente que lo tomo fallo por `rate_limit` del provider y se resolvio inline). El manifest declara `[[tools]]` y el instalador reparte: `tool_names(agent)` filtra por scope como `skill_names`. El instalador Rust baja los binarios del release (`releases/download/latest/<asset>-<sufijo>`), verifica el `.sha256` y los deja ejecutables en `~/.local/bin`; si el checksum no coincide, el archivo se borra y no se instala. El modelo de embeddings se baja **solo** si alguna tool instalada lo necesita (100 MB que el agente de codigo no usa). El adapter de ZeroClaw todavia no existe: cuando se pide, se avisa y se sigue, no se aborta. `harness/install.sh` deja de bajar las tools y solo lanza el instalador; `prim` reenvia `--agents` con el mismo mecanismo que usa para `--profile`.
  - **Hallazgo**: el `install.sh` de `main` esta roto hoy: baja `visual`, `docs` y `embed` del release y el release **no los tiene** (solo publica `harness-install` y `prim`; las tools se publican al mergear la rama). Con `|| exit 1` el harness no se instalaba. W14 lo arregla: el instalador Rust avisa y sigue cuando un asset no esta.
  - El E2E de la descarga se corre a mano (`cargo test -p harness-install -- --ignored`): necesita red y el release. El del reparto avisa y salta mientras el release no publique las tools.

- L23 (2026-12-04, parent): W15 implementado. La skill `cierre` (scope `common`) junta las dos piezas que S6 pedia separadas: la rubrica de los cinco criterios con el veredicto en formato fijo y la plantilla del resumen de cinco secciones. Se juntaban porque cerrar un trabajo es un flujo: evaluar (con la rubrica), corregir lo que falle y entregar (con la plantilla). La rubrica se copio del diseno de S6 tal cual: correccion, completitud, claridad, concision y trazabilidad, con `aprobado`, `aprobado con reparos` o `rechazado`; un `no` sin motivo no cuenta, porque el motivo es la correccion. La plantilla (conclusion, que se hizo, evidencia, riesgos o pendientes, decisiones) es un asset de la skill, no un archivo suelto. La descripcion de la skill se acorto a proposito: `check_style` marca de error las frases de mas de 20 palabras y la descripcion es una sola linea (la skill `investigacion` ya venia con ese error desde antes).
