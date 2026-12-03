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

Preguntate: **¿lo va a necesitar otro agente, en otra máquina?**

| Pregunta | Dónde va | Cómo |
|---|---|---|
| ¿Es de este repo? | **el repo** | un commit; el otro agente lo lee por git |
| ¿Es un documento externo o de la empresa? | **el RAG** | el OAS lo ingiere: `docs ingest <archivo> --summary "..." --source <canal> --source-ref <id> --title "..."` |
| ¿Es solo de esta tarea? | **la sesión** | no se guarda |

Un hallazgo que vive solo en la conversación está perdido.

## La plantilla

Copiá `assets/template.md` y llenalo. La primera línea es la respuesta.
