# Auditoría de la superficie de herramientas del harness

Registro de una decisión, no un doc que mantener. La方法 está en
`harness/research.md` (líneas 1571-1581): cinco preguntas por herramienta.

## El método

1. ¿Aporta una capacidad que Bash no da?
2. ¿Es más segura que Bash?
3. ¿Es más eficiente que Bash?
4. ¿Reduce errores?
5. ¿Evita una limitación real de Bash?

Si no aporta nada, cae. El costo que se mide es el de **schema**: los
tokens que se mandan en cada request, porque una tool de 40 tokens se paga
en todos los requests durante meses.

## Resultado

47 herramientas expuestas → 16 candidatas. ~6.645 → ~1.955 tokens de schema
por request (-71%).

| Grupo | Hoy | Candidatas a conservar | Tokens |
|---|---|---|---|
| A. Memoria | 14 | `mem_context`, `mem_search`, `mem_save`, `mem_update` | ~1.480 → ~560 |
| B. Coordinación | 15 | `subagent_run`, `subagent_result`, `subagent_continue` | ~945 → ~275 |
| C. Review nativo | 6 | ninguna (RDD apagado) | ~1.150 → 0 |
| D. Investigación y asincronía | 9 | `web_fetch`, `codemode`, `bash_background`, `job_ctrl` | ~1.490 → ~550 |
| E. Núcleo e interacción | 10 | `read`, `bash`, `edit`, `write`, `ask_user` | ~1.580 → ~570 |

## Lo que ya se decidió y se implementó

- El ruteo por rol vive en el frontmatter de los contratos
  (`harness/roles/*.md`), no en un store de perfiles: cambiar de modelo es
  una línea y el prompt no se mueve.
- La delegación es un proceso hijo (`harness/scripts/delegate.sh`), con el
  cuerpo del contrato adelante del pedido.
- La superficie real ya está medida: `harness/inventory.md` (borrado) y el
  inventario de esta tabla.

## Decisiones

- **El RAG se queda** (`docs` + `embed`, con ONNX Runtime y SQLite): son la mitad de las tools y lo que impide el build ARM, pero son una decision de producto, no una limpieza. Si alguna vez hay que revisarlo, se revisa el build ARM, no las tools.
- **Las skills orientadas a Python se quedan** (`project-setup`, `migration`, `logging`, `testing`). Que este repo sea Rust no dice nada: el harness es agnostico del lenguaje y sirve a cualquier agente en cualquier proyecto. Podar las skills por el lenguaje del repo seria podar el harness por el repo.

## Lo que queda abierto

- Los 34 comandos `/gentle:*` no cuestan tokens (el modelo no los ve), así
  que caerse o no la UI es una decisión de gusto, no de coste.
- Las tools de recherche web: `pi-web-access` son 37.503 líneas para 4
  tools; la fusión propuesta las deja en 1-2.

## Log

- L1 (2026-12-10, parent): auditoría de las 47 tools con las cinco
  preguntas del doc de investigación.
- L2 (2026-12-10, parent): el inventario de lo instalado se reductions a
  esta tabla; el archivo aparte se borró porque era una foto de un sistema
  que ya cambió.
