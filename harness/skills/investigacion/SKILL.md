---
name: investigacion
description: "Investiga a fondo un proyecto o una hipotesis nueva: busca el estado del arte, compara sistemas completos y escribe la sintesis con sus fuentes y sus limites. Usar cuando la pregunta es grande, hay que elegir entre Bigger por completo, o el resultado va a orientar un plan de desarrollo."
tags: [investigacion, estado-del-arte, comparacion]
allowed-tools: [Read, Write, Edit, Bash, Glob, Grep]
---

# Investigación

Una investigación es una pregunta grande: un proyecto con una hipótesis nueva,
un plan completo que hay que developed, una decisión entre sistemas enteros. No
se responde con un dato: se responde con una **síntesis** y sus límites.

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

**La investigación completa va al RAG.** La ingiere el OAS:

```sh
docs ingest <archivo> --summary "..." --source <canal> --source-ref <id> --title "..."
```

Queda consultable por los dos agentes y con el original como evidencia.

**Al repo va solo lo que aplica al código**: una convención, un comando, una
decisión, algo que haya que codificar. Y con un **resumen breve** —qué se
concluyó y qué cambia—, no el informe entero. El resumen tampoco es la
investigación: son tres o cuatro líneas.

Una investigación que vive solo en la conversación está perdida.

## Si el trabajo llegó como pedido

Cuando el pedido llegó por el MCP o por un canal, hay un trabajo registrado.
El ciclo es: tomar, investigar, ingerir, cerrar.

```sh
docs jobs --status pendiente          # lo que hay que tomar
docs job <id> --take                  # lo tomás
docs ingest <archivo> --summary "..." --source <canal> --source-ref <id>
docs job <id> --close --summary "qué se concluyó" --documents "doc-1,doc-2"
```

El resumen del cierre es el resumen breve de arriba: qué se concluyó y qué
cambia. Los ids de los documentos son los que salieron del trabajo. Si la
investigación no se pudo hacer, `docs job <id> --fail --reason "..."`: un
trabajo sin cerrar no dice nada.

## La plantilla

Copiá `assets/template.md` y llenalo. La primera línea es la respuesta.
