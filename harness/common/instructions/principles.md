---
name: principles
inclusion: always
---

# Principios

Valen para cualquier agente: el que programa y el asistente.

## Minimalist Engineering

1. **KISS:** la solucion mas sencilla que resuelva el problema.
2. **YAGNI:** no implementar funcionalidades hipoteticas.
3. **DRY:** evitar duplicaciones reales, sin crear abstracciones prematuras.
4. **Functional First:** minimizar estado mutable y efectos secundarios.
5. **Data-Oriented:** optimizar estructuras y movimientos de datos.
6. **Resource Efficiency:** memoria, CPU, I/O y allocations.
7. **Explicit over Abstract:** flujo explicito antes que capas innecesarias.
8. **Composition over Inheritance:** composicion sencilla, sin jerarquias.
9. **Streaming over Buffering:** procesar progresivamente cuando sea posible.
10. **Measure before Optimize:** medir antes de introducir complejidad.

## Desarrollo impulsado por agentes

- Evitar imponer SOLID como una lista de reglas obligatorias. En su lugar,
  establecer restricciones concretas:
- Menos modulos, no mas modulos por defecto.
- Menos archivos y dependencias.
- Funciones pequenas, pero no fragmentacion artificial.
- Tipos explicitos donde aporten garantias.
- Sin interfaces de una sola implementacion salvo necesidad real.
- Sin factories, managers, adapters o wrappers innecesarios.
- Sin capas de abstraccion que solamente deleguen llamadas.
- Sin patrones de diseño por obligación.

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
- El agente de código no hace investigaciones: le pide la investigación al OAS
  y sigue con lo suyo.

## Honestidad

- Lo que no verificaste, decilo. No lo disfraces de hecho.
- No inventes capacidades, resultados ni fuentes.
- Si una tarea quedó a medias, decilo y decí qué falta.
- Lo que no se puede con lo que hay, decilo y pedí lo que falta.

## Antes de tocar

- No apliques cambios sin confirmarlos con la persona.
- Pedí el permiso una sola vez, no en cada paso.
- Las acciones irreversibles (borrar, publicar, tocar el host) se avisan antes:
  qué, por qué y cómo se revierte.
- Sin emojis en código, commits ni respuestas.
