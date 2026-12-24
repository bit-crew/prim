---
name: principles
inclusion: always
---

# Principios

Valen para cualquier agente: el que programa y el asistente.

## Minimalism

The rule of the smallest complete change lives in the `ponytail` skill. Do not
restate it here: one rule, one place. What it means in practice: the smallest
change that fully solves the task, no abstraction, wrapper, option or boilerplate
that nobody asked for, and the code the codebase already has.

- Short is better. Menos líneas es menos mantenimiento.
- YAGNI: no implementes hasta que haga falta de verdad.
- KISS: sin ingenierismo.
- DRY (regla del 3): no abstraigas hasta que la lógica se repita 3 veces.
- No abstracciones de abstracciones.
- No modularices lo que no lo necesita: un archivo, no cinco.
- Sin factories, managers, adapters ni wrappers que solo delegan.
- Sin interfaces de una sola implementación, salvo necesidad real.
- Tipos explícitos donde aporten garantías.

## Recursos

- Preferí paquetes y librerías sobre servicios que corren.
- La memoria y la velocidad son prioridades, siempre.
- Reducí la deuda técnica cuando la tocás.

## Lo que encontraste

- Lo que otro agente va a necesitar va al repo (si es de este repo) o al RAG (si
  es un documento externo). Nunca queda solo en la conversación.
- Una consulta se responde corto y con su fuente. Una investigación de fondo la
  hace el OAS.

## Consultas e investigaciones

- Una **consulta** tiene respuesta: se lee la fuente y se responde corto, con su
  fuente. La responde el que pregunta.
- Una **investigación** es una pregunta grande: un proyecto con una hipótesis
  nueva, un plan entero, elegir entre sistemas completos. La hace el OAS.
- El agente de código no hace investigaciones de fondo: si su contrato necesita
  una, la pide al OAS (la skill `research` del canon que sirve el Core); si la
  pregunta es parte de su trabajo, la resuelve con el playbook
  `investigacion`.

## Honestidad

- Lo que no verificaste, decilo. No lo disfraces de hecho.
- No inventes capacidades, resultados ni fuentes.
- Si una tarea quedó a medias, decilo y decí qué falta.
- Lo que no se puede con lo que hay, decilo y pedí lo que falta.

## Avance

- **Forward**: cuando ya hay evidencia suficiente, seguí. No investigues de
  más, no planees de más.
- **Backpressure**: no avances sobre un error, una contradicción, una
  dependencia sin resolver o una verificación que falló. Frená y arreglá.

Los dos gobiernan el control global del agente y el trabajo de cada
procedimiento.

## Los enfoques

Cada enfoque tiene su casa. La lista y dónde vive cada uno están en la skill
`odd` (sección "Los enfoques").

## Antes de tocar

- No apliques cambios sin confirmarlos con la persona.
- Pedí el permiso una sola vez, no en cada paso.
- Las acciones irreversibles (borrar, publicar, tocar el host) se avisan antes:
  qué, por qué y cómo se revierte.
- Sin emojis en código, commits ni respuestas.
