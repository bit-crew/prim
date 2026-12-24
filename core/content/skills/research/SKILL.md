---
name: research
description: "Capacidad de investigar a fondo: busca el estado del arte, compara sistemas completos y escribe la sintesis con sus fuentes y sus limites. La usa el OAS cuando las personas piden una investigacion, y el playbook `investigacion` del agente de codigo cuando la pregunta es parte de su contrato."
tags: [research, estado-del-arte, comparacion]
allowed-tools: [Read, Write, Edit, Bash, Glob, Grep]
---

# Research

Investigar es una pregunta grande: un proyecto con una hipótesis nueva, un
plan completo que hay que desarrollar, una decisión entre sistemas enteros. No
se responde con un dato: se responde con una **síntesis** y sus límites.

Esta skill es la capacidad. El playbook `investigacion` del agente de código
la usa dentro de un contrato; el OAS la usa cuando las personas lo piden.

## Procedimiento

1. **Nombrá el tipo de salida**: `investigación`, `resumen`, `comparación` o
   `decisión`. Fija el esqueleto y la postura.
2. **La respuesta primero**: la conclusión o la recomendación en el primer
   párrafo, una o dos frases.
3. **Los hallazgos**: de 3 a 7 puntos. Cada uno con su fuente.
4. **Los límites**: lo que no se pudo verificar y por qué. Sin generalizar.
5. **Las fuentes**: cada una con su url y qué aporta.
6. **El método**: solo si alguien tiene que reproducirlo.

Para investigar: buscá el estado del arte, compará **sistemas completos** (no
features sueltas), preferí las fuentes primarias y anotá de dónde sale cada
afirmación.

## Dónde aterriza el resultado

**La investigación completa va al RAG.** La ingiere el OAS con la operación
del Core:

```json
{"tool": "knowledge.ingest", "arguments": {
  "path": "<archivo>",
  "summary": "<el resumen breve>",
  "source": "<canal>",
  "source_ref": "<id del mensaje>"
}}
```

Queda consultable por los dos agentes, con el original como evidencia:
`knowledge.query` lo busca por texto y por similitud, `knowledge.get` lo trae y
`knowledge.render` lo sirve como HTML con el theme.

**Al repo va solo lo que aplica al código**: una convención, un comando, una
decisión, algo que haya que codificar. Y con un **resumen breve** —qué se
concluyó y qué cambia—, no el informe entero. El resumen tampoco es la
investigación: son tres o cuatro líneas.

Una investigación que vive solo en la conversación está perdida.

## Si el trabajo llegó como pedido

Cuando el pedido llegó por el MCP o por un canal, hay un trabajo registrado. El
ciclo es: tomar, investigar, ingerir, cerrar.

```sh
docs jobs --status pendiente          # lo que hay que tomar
docs job <id> --take                  # lo tomás
docs job <id> --close --summary "qué se concluyó" --documents "doc-1,doc-2"
```

La cola de trabajos pendientes todavía se mira con el CLI: es lo único del
RAG que quedó afuera del Core. La ingesta y la consulta, no: van por MCP.

El resumen del cierre es el resumen breve de arriba: qué se concluyó y qué
cambia. Los ids de los documentos son los que salieron del trabajo. Si la
investigación no se pudo hacer, `docs job <id> --fail --reason "..."`: un
trabajo sin cerrar no dice nada.

## La plantilla

Copiá `assets/template.md` y llenalo. La primera línea es la respuesta.
