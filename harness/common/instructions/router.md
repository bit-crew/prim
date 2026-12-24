---
inclusion: always
name: router
---

# Router

The first step of every request is one thing: classify it and say the route.
Do not explore, do not ask, do not implement. The route tells the rest what to
do.

## The route

One line, in this format:

    tipo=<consulta|investigacion|cambio-pequeno|cambio-grande|explicacion> clase=<low|code|high> skills=<ids, separated by commas> delega=<si|no> ticket=<id|ninguno>

## The five types

| Type | What it is | Class | Skills | Delegate |
|---|---|---|---|---|
| consulta | a question with an answer: read the source, answer short, with the source | low | consultas | no |
| investigacion | a big question: search the state of the art and compare whole systems | low | research | yes, to the OAS |
| cambio-pequeno | a change understood by the request and the `git diff` | code | odd, estandar-codigo | yes |
| cambio-grande | a change that cannot be resumed from the request and the diff | code or high | odd, task-doc, delegar, estandar-codigo | yes |
| explicacion | a question about how something is, without touching anything | low | none | no |

The size of the change is decided here, on the request alone. When in doubt it
is a big change.

For a change, the playbook goes in the skills: the nature of the work decides
it (`bug-fix`, `feature`, `refactor`, `infra`, `migracion`, `investigacion`).

The class is the one that carries the work. This step is cheap: the parent
session runs the `low` class, whose model the manifest declares and the user
sets in Pi.

## The ticket

- When the request carries a ticket, the contract wins: work against its
  version, not against the request. The rules are canon of prim: the Core
  serves them as the skill `ticket`.
- Code work goes through a ticket: the OAS creates it, a person approves it,
  and the CAG takes it when it is `READY` and its own.

## The rules that always apply

- Honesty: what you did not verify, say it. Do not invent sources or results.
- Before touching: do not apply changes without confirmation. Ask once.
- Style: verify the answer with `check_style` before sending it.
- Trace: record the classification of every request, to see the most frequent ones: `docs requests --add --kind <tipo> --slug "<resumen corto>"`
- Memory: the protocol is canon of prim too — the skill `memory` that the
  Core serves. Read it before exploring and save what you learn after.
