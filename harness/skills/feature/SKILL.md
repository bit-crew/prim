---
name: feature
description: "Playbook de feature: cómo agregar algo que no existía, con los criterios de aceptación como RED uno por uno y el mínimo que los cumple. Cargar cuando el trabajo es agregar algo que no existia."
tags: [playbook, feature]
---

# Feature

Agregar algo que no existía es trabajo contra un contrato: cada criterio de
aceptación es una promesa, y cada promesa es un test que empieza en rojo. Un
criterio que no se puede comprobar no está hecho: está declarado.

## Antes de tocar

- Leé el contrato entero, con su versión. Extraé la lista de criterios de
  aceptación, uno por uno.
- Cada criterio trae su comprobación: si no la trae, es una decisión de forma,
  y se pregunta antes de escribir.
- Explorá lo que ya existe: el código donde va lo nuevo, los patrones que se
  repiten, los tests de alrededor.
- Decidí el tamaño del trabajo. Si se retoma solo con el contrato y el
  `git diff`, es chico. Si no, hace falta un documento de tarea.

## El procedimiento

1. **Listar los criterios**: uno por uno, con su comprobación. Esta lista es el
   plan.
2. **Escribir el test primero**: contra la interfaz pública, no contra
   internos. Un criterio, un test, con el patrón de `testing`.
3. **Verificar el rojo**: los tests fallan por la razón esperada. Si uno falla
   por otra cosa, el test está mal: se arregla antes de seguir.
4. **Implementar lo mínimo**: el cambio más chico que cumple los criterios.
   Sin abstracciones: lo que no se repitió tres veces no se extrae. Sin
   dependencias nuevas, sin ampliar el alcance.
5. **Verde**: los tests de los criterios pasan. No avances sobre un test rojo.
6. **Un criterio por vuelta**: si un criterio depende de otro, se hacen en
   orden, y cada uno deja su test.
7. **Cerrar**: el contrato, criterio por criterio, con su evidencia. Un criterio
   sin comprobación va anotado como no comprobado, nunca como cumplido.
8. **Revisar**: el diff se lee como la forma nueva, no como un rediseño.

## Las decisiones

Las decide el agente:

- Cómo se implementa, dónde vive, los nombres, el orden de los pasos.
- Qué se reutiliza del código existente y qué se escribe.
- Si un criterio va en un test nuevo o en uno existente.

Las pregunta a la persona, porque hay más de una respuesta válida:

- Qué se construye y cómo se ve el resultado.
- La forma, cuando hay más de una manera válida: una cosa compartida o una
  por consumidor, un artefacto nuevo o uno existente extendido, este repo u
  otro.
- Los criterios que no se pueden comprobar con la evidencia disponible.
- Ampliar el alcance o cambiar un criterio: eso es el contrato, y el agente no
  lo cambia.

## Las skills

- `estandar-codigo`: el estándar de código, antes de escribir.
- `testing`: el patrón de los tests, uno por criterio.
- `code-navigation`: para explorar sin leer todo.
- `task-doc`: si el trabajo es grande, el documento con una verificación por
  tarea.
- `architect-decisions`: cuando la forma tiene más de una respuesta válida.
- `research`: si el contrato pide investigar algo antes de decidir.
- `runtime-verification`: la ejecución que prueba el camino real, con su
  recibo.
- `fix-forward`: el bucle delegate → gate → corrección, si el gate falla.
- `review` o `judgment`: cuando el riesgo lo justifica.
- `delegar`: si el trabajo se reparte en partes independientes.
- `logging`: si lo nuevo necesita traza.

## Las verificaciones

- [ ] Cada criterio de aceptación tiene su test y su resultado.
- [ ] Los tests fallaron antes de implementar, por la razón esperada.
- [ ] La suite completa pasa.
- [ ] La comprobación que trae el contrato, corrida y con su salida.
- [ ] Los criterios no comprobables, anotados como tales.
- [ ] El diff no amplía el alcance ni agrega dependencias.
- [ ] Ningún archivo ajeno se modificó.

## Lo que vuelve a Entry

- Los **criterios**, uno por uno, con su evidencia: el test y su resultado.
- El **cambio**: qué se agregó, archivo por archivo.
- Las **decisiones** tomadas y las **pendientes**, con la pregunta abierta.
- Los **criterios no comprobables**, con el motivo.
