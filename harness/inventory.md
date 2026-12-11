# Inventario del harness (2026-12-10)

Qué hay instalado hoy, sin criterio de corte. Es la línea base para depurar:
todo lo que sigue se decide contra esta lista.

## 1. Piezas instaladas

| Pieza | Qué es | Tamaño |
|---|---|---|
| **Pi core 1.5.2** | Runtime, TUI, SDK, herramientas base | release empaquetada en `dist/` |
| **npm:gentle-pi** | El harness: extensiones, librería, prompts, skills, assets, contratos, runtime, herdr, scripts, web | ~179.000 líneas sin tests (249.000 con tests) |
| **npm:gentle-engram** | Memoria persistente: 14 tools + servidor Go | 2,1 MB |
| **npm:pi-web-access** | Herramientas web: 4 tools | 105 archivos, **37.503 líneas**, 11 MB |
| **npm:pi-btw** | Side-conversations | — |
| **-builtin:codemode** | Orquestación en sandbox QuickJS | — |
| **MCP context7** | Documentación de librerías, vía `npx` | — |
| **gentle-ai 5.1.0** (Go) | Provider: review nativo 4R, `sync` de assets, `codegraph`, `skill-registry`, `telemetry` | binario `/home/debian/.local/bin/gentle-ai` |

## 2. gentle-pi, por área

| Área | Archivos | Líneas | Qué hay |
|---|---|---|---|
| `extensions/` | 40 | 34.185 | 34 comandos `/gentle:*` + las tools del modelo |
| `lib/` | 318 | 84.488 | Resolución de ruteo, contratos, policies, runtime |
| `scripts/` | 37 | 14.258 | Instaladores, sync, migraciones |
| `runtime/` | 26 | 13.691 | Shell, herdr, desktop |
| `herdr/` | 43 | 13.014 | Gestor de sesiones y UI |
| `assets/` | 56 | 9.930 | Contratos de agente, chains, docs de soporte |
| `web/` | 76 | 4.660 | Servidor web del shell |
| `bin/` | 2 | 2.984 | Wrappers |
| `skills/` | 29 | 2.025 | 16 skills del harness |
| `contracts/` | 3 | 194 | Contrato de review (2) y de telemetría |
| `prompts/` | 1 | 11 | `skill-creation.md` |
| `tests/` | 694 | 249.122 | — |

## 3. Comandos `/gentle:*` (34)

`agents`, `animations`, `background-subagents`, `banner`, `banner-color`, `changes`,
`commands`, `customize`, `design`, `dev-binary`, `doctor`, `double-esc-cancel`,
`guide`, `images`, `jobs`, `music`, `panel`, `persona`, `profiles`, `rdd`,
`review-mode`, `review-session-permission`, `scratch`, `stats`, `status`,
`status-timing`, `telemetry`, `toggle-rose`, `toggle-text-logo`, `tower`,
`usage`, `vim`.

## 4. Contratos de agente gestionados (10)

Assets de gentle-ai, con hash SHA-256 por archivo en
`~/.pi/agent/gentle-ai/managed-assets.json`:

- ODD: `gentle-ai-explore`, `gentle-ai-worker`, `gentle-ai-verify`
- Judgment Day: `jd-judge-a`, `jd-judge-b`, `jd-fix-agent`
- Review 4R: `review-risk`, `review-resilience`, `review-readability`, `review-reliability`

## 5. Skills del harness (16)

`branch-pr`, `chained-pr`, `cognitive-doc-design`, `comment-writer`, `design`,
`gentle-ai`, `gentle-ui-design`, `issue-creation`, `judgment-day`,
`provider-defect-report`, `rdd-defect-workflow`, `skill-creator`,
`skill-improver`, `skill-registry`, `tui-design`, `work-unit-commits`.

## 6. Config home `~/.pi/gentle-ai/`

`managed-assets.json` (manifiesto de assets), `background-subagents.json`,
`persona.json`, `runtime-guardrails.json`, `star-prompt.json`,
`agent-status/`, `scratch/`. **No existe `profiles.json`**: el store de perfiles
de ruteo está vacío.

## 7. Lo que expone el harness al modelo

47 tools expuestas, 54 registradas. Inventario y veredicto en
`harness/tool-surface-audit.md`.

## 8. `harness/` del repo prim

| Ruta | Archivos | Líneas | Qué es |
|---|---|---|---|
| `manifest.toml` | 1 | 188 | Roles (`architect`, `developer`, `devops`) con verbos canónicos, skills con scope, e instrucciones |
| `tools/` | 32 | 5.110 | 5 crates: `check_skill`, `check_style`, `docs`, `embed`, `visual` |
| `installer/` | 5 | 1.794 | Instalador del componente harness |
| `skills/` | 26 | 1.135 | Skills del componente |
| `agents/` | 3 | 286 | Adaptadores `cag` y `oas` |
| `common/` | 4 | 201 | Instrucciones comunes |
| `instructions/` | 0 | 0 | **Vacío** |
| `theme/` | 3 | 0 | — |
| `research.md` | 1 | 6.229 | Investigación del usuario |
| `tool-surface-audit.md` | 1 | 213 | Auditoría de superficie |
| `art_review.md` | 1 | 763 | — |

## 9. Estado de las piezas

| Pieza | Estado |
|---|---|
| RDD / review nativo | **Apagado** global (`review mode status`) |
| Store de perfiles de ruteo | **No existe**; el ruteo vivo de `prim` está en `.pi/subagents.json` |
| `gentle-ai sync` | No se ha corrido en esta sesión: los assets gestionados no se refrescan |
| `prim check` | Implementado y verificado, sin commitear |
| `todo` / `odd/tasks/*.md` | Ambos presentes; el doc del repo es la fuente, la tool publica el estado |

## Log

- L1 (2026-12-10, parent): inventario pedido por el usuario como paso previo a
  depurar. Hechos únicamente, sin veredicto de corte: el corte lo decide la
  persona, sobre esta lista.
