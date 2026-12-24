---
name: grilling
description: "El metodo de la entrevista que define un ticket: el arbol de decisiones, la frontera, las rondas numeradas y la respuesta recomendada. Cargar cuando hay que entrevistar a la persona que pide el trabajo."
tags: [ticket, entrevista, definicion, grilling]
---

# Grilling

La entrevista que define un ticket: la persona que pide el trabajo contesta
preguntas hasta que el ticket queda claro y verificable.

El metodo es de Matt Pocock (`grill-me`): **preguntas por rondas, cada una con
su respuesta recomendada**. No es el archivo del marketplace: es el metodo,
escrito para Prim.

## La frontera

La frontera es el limite de lo que el ticket ya sabe. De un lado, lo decidido:
el objetivo, el alcance, los criterios, el ejecutor. Del otro, lo que todavia
no esta decidido.

Una pregunta que esta del lado de lo decidido no se hace: se lee. La frontera
se mueve con cada respuesta, y la entrevista termina cuando la frontera llega
al borde del ticket: no queda nada que el ticket tenga que decidir.

## El arbol de decisiones

El orden de las rondas no es fijo: sale de lo que falta.

| Si falta | Ronda |
|---|---|
| el objetivo: que se resuelve y por que | 1 |
| el resultado esperado: que queda logrado | 2 |
| el alcance: que incluye y que no | 3 |
| los criterios de aceptacion: como se verifica | 4 |
| el ejecutor: quien lo hace y con que permisos | 5 |
| el riesgo y la reversibilidad | 6 |

Si el ticket ya trae el objetivo, la ronda 1 no se hace: se arranca por la
primera que falta. Y si una ronda no aplica, se saltea y se dice por que.

## Las rondas

Cada ronda tiene sus preguntas y su respuesta recomendada. La respuesta
recomendada es la que el OAS propone: la persona la acepta, la corrige o la
rechaza. Nunca se pregunta por lo que ya se sabe.

### Ronda 1 — el objetivo

- **¿Que se resuelve y por que?**
  - Recomendada: el problema observable, con su evidencia, y quien lo tiene.
- **¿Por que ahora?**
  - Recomendada: el evento, la fecha o el costo que dispara el trabajo.
- **¿Como se sabe que esta resuelto?**
  - Recomendada: el estado final que se puede mirar y ver.

### Ronda 2 — el resultado esperado

- **¿Que queda hecho cuando termina?**
  - Recomendada: la lista de entregables, cada uno con su comprobacion.
- **¿Que NO tiene que pasar?**
  - Recomendada: el limite explicito: lo que nadie espera encontrar cambiado.

### Ronda 3 — el alcance

- **¿Que entra?**
  - Recomendada: las partes del sistema que se tocan, nombradas una por una.
- **¿Que queda afuera?**
  - Recomendada: lo que se decide no tocar, con el motivo.

### Ronda 4 — los criterios de aceptacion

- **¿Como se comprueba cada criterio?**
  - Recomendada: un comando, una prueba o una evidencia. Un criterio sin
    comprobacion no es un criterio: es una intención.
- **¿Que no se acepta como prueba?**
  - Recomendada: la pantalla, la palabra y el "ya funciona".

### Ronda 5 — el ejecutor

- **¿Quien lo hace?**
  - Recomendada: segun el tipo y el riesgo, el rol del trabajo: el ejecutor
    solo recibe tickets `READY` cuyo ejecutor sea el.
- **¿Quien aprueba?**
  - Recomendada: el PO del proyecto o el lider del equipo. El codigo y la
    infra los aprueba siempre una persona.

### Ronda 6 — el riesgo

- **¿Que pasa si sale mal?**
  - Recomendada: el nivel de riesgo: bajo, medio o alto.
- **¿Se puede revertir?**
  - Recomendada: si y como se revierte. Lo irreversible se dice antes de
    hacerlo, no despues.

## Las reglas

- Una ronda por vez: no se mezclan las preguntas de dos rondas.
- La respuesta recomendada va primero: la persona decide sobre una propuesta,
  no sobre un vacío.
- Lo que ya se sabe no se pregunta.
- Si la persona no sabe, se anota como decision pendiente y se sigue: el
  ticket lo nombra, y lo resuelve quien puede.
- Si la respuesta contradice el estandar, se dice y se propone el arreglo:
  la garantia de Prim no se afloja en una entrevista.

## La salida

La entrevista termina en un contrato, no en una conversacion: el contrato del
ticket, con la plantilla (`template://ticket`), su version y su huella. El
metodo de la maquina de estados esta en la skill `ticket`.
