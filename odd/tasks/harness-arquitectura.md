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
| W1: ADK fuera del harness — `agent.rs` (sin `install_adk`, sin `ensure_uv`), `main.rs` (sin uv), `harness/install.sh` (comentario), `src/main.rs` (texto del menú) | S9,S10 | parent | |
| W2: curación idempotente — bloque delimitado por marcadores, reemplazo en vez de append, limpieza de bloques legacy (7 copias en el host), backup previo, tests RED/GREEN | S8 | parent | |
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
