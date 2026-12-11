---
name: cierre
description: "Cierra un trabajo: lo evalua con cinco criterios y lo entrega con un resumen de cinco secciones. Usar antes de dar un trabajo por terminado, o al revisar el trabajo de otro agente."
tags: [cierre, evaluacion, revision, calidad]
allowed-tools: [Read, Write, Edit, Bash, Glob, Grep]
---

# Cierre

Cerrar un trabajo es dos cosas: **evaluarlo** contra lo que se pidió y
**entregarlo** con un resumen. Los cinco criterios, uno por línea, y un
veredicto. Después, el resumen con cinco secciones.

## Los cinco criterios

| Criterio | La pregunta |
|---|---|
| Corrección | ¿Es verdad? ¿Los datos, comandos y salidas están verificados, no supuestos? |
| Completitud | ¿Está todo lo que se pidió? ¿Falta alguna parte? |
| Claridad | ¿Se entiende sin contexto extra? ¿Cada palabra significa una cosa? |
| Concisión | ¿Dice lo mismo con menos? ¿Sobra relleno o repetición? |
| Trazabilidad | ¿Cada afirmación dice de dónde sale? |

## El veredicto (formato fijo)

Una línea por criterio. `sí` o `no`, y cuando es `no`, el motivo en la misma
línea: el motivo **es** la corrección que hay que hacer.

```
Corrección: sí
Completitud: no — falta el paso de verificación
Claridad: sí
Concisión: sí
Trazabilidad: no — la cifra de costos no dice de dónde salió
Veredicto: rechazado
```

Los valores del veredicto son tres:

- `aprobado`: los cinco criterios en `sí`.
- `aprobado con reparos`: la corrección y la trazabilidad en `sí`, y algún
  otro en `no`.
- `rechazado`: la corrección o la trazabilidad en `no`.

Un `no` sin motivo no cuenta: el motivo es la corrección. Sin motivo no se
puede arreglar.

## Las reglas

- Evalúa el pedido original, no una versión imagined de él.
- Lo que no se pidió no se evalúa.
- Si no se verificó algo, es `no` en corrección: no verificado no es correcto.
- El veredicto va al final, después de los cinco criterios.
- Sin adjetivos. "Un poco confuso" no es un motivo: "el párrafo 3 dice dos
  cosas distintas" sí.

## Cuándo

- Antes de dar por terminado un trabajo propio: evalúalo, corrige lo que
  falle y entrégalo con el resumen.
- Al revisar el trabajo de otro agente: el veredicto va con los motivos, para
  que el otro sepa qué corregir.

## La entrega

El resumen tiene cinco secciones y la primera dice qué se concluyó. Copiá
`assets/plantilla.md` y llenalo. La plantilla es el formato; no lo reescribas
de memoria.
