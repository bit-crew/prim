---
name: playbooks
description: "El ODD aplicado a cada tipo de tarea: bug-fix, feature, refactor, infra, migracion e investigacion, con Build, Verify, Review y Ship como etapas comunes. Cargar cuando el trabajo ya esta definido y hay que saber por donde empezar."
tags: [playbook, flujo, calidad]
---

# Playbooks

Un playbook es el ODD aplicado a un tipo de tarea. El ODD es la columna
vertebral —autorizar, explorar, resolver, clasificar, implementar, cerrar— y
el playbook dice qué mirar primero en cada tipo de trabajo.

No es una metodología nueva: es el mismo ODD con la primera pregunta
específica.

## Cómo se elige

Por la naturaleza del trabajo, no por el tipo del ticket. Un ticket de código
puede ser un `bug-fix`, una `feature` o un `refactor`: lo dice el contrato
—qué resultado se espera—, no la etiqueta.

## Los playbooks

### bug-fix

1. **Reproducí el fallo primero**, con su comando o su entrada exactos. Sin
   reproducción no hay fix: hay adivinanza.
2. El fallo reproducido es el RED del test.
3. El fix es lo mínimo que hace pasar ese test.
4. El test queda: falla antes del fix, pasa después.
5. No toques lo que el ticket no nombra. El diff se lee contra el contrato.

### feature

1. Los criterios de aceptación del ticket son el RED: uno por uno, con su
   comprobación.
2. El test se escribe contra la interfaz pública, no contra los detalles.
3. Lo mínimo que cumple los criterios, sin abstraer lo que no se repitió tres
   veces.
4. Si un criterio no se puede comprobar, no está hecho: se dice.

### refactor

1. El comportamiento no cambia. Los tests existentes son la red.
2. Si no hay tests, primero los hay: sin red no hay refactor.
3. El diff tiene que poder leerse como un cambio de forma. Si se lee como un
   cambio de comportamiento, es una `feature`.
4. La comprobación es la misma: mismos tests, mismo resultado.

### infra

1. El host no se toca sin permiso. El plan dice qué muta, por qué y cómo se
   revierte.
2. Lo verificable es el resultado del comando, no la intención.
3. Lo que no se puede verificar queda dicho, no deducido.
4. El estado del host antes y después es la evidencia.

### migracion

1. El plan tiene el rollback escrito **antes** de migrar.
2. La fuente y el destino se leen igual: la misma lectura, dos veces, para
   comparar.
3. La migración se prueba con una muestra antes de correr entera.
4. Lo que no se puede recuperar se avisa antes de empezar, no después.

### investigacion

1. La respuesta primero: la conclusión en el primer párrafo, con sus límites.
2. Cada afirmación con su fuente.
3. El resultado aterriza donde corresponde: el RAG si es conocimiento, el repo
   si es código, y un resumen breve en los dos casos.
4. No hay criterios que cumplir: hay una síntesis que entregar.

## Las etapas comunes

Todo proceso pasa por estas cuatro, sin importar el tipo de tarea.

**Build.** Smallest complete change: reutilizar lo existente, sin abstracciones
ni dependencias nuevas, sin ampliar el alcance. Se conservan las
validaciones y el manejo de errores; se respetan los contratos y las
invariantes.

**Verify.** Contra los criterios de aceptación del ticket, uno por uno, con
resultados reales de las herramientas: tests, tipos, linters, pruebas
funcionales, contratos, seguridad, efectos secundarios. Un comando que sale
sin error no prueba el objetivo: el resultado se compara con lo pedido.

**Review.** Que resuelve el problema original y cumple los criterios; que no
cambió el alcance ni trae regresiones conocidas; que es consistente con la
arquitectura y las convenciones; que no suma complejidad injustificada; que
las verificaciones tienen evidencia suficiente. La revisión independiente
aparece solo cuando el riesgo o la complejidad la justifican.

**Ship.** La entrega referencia el ticket **y su versión**, resume los cambios
y las verificaciones ejecutadas, dice las limitaciones y los riesgos
conocidos, y pasa los controles del repo. El ejecutor avisa al OAS con el
enlace y la evidencia.

## Forward y backpressure

Operan en todos los niveles.

**Forward**: pasar a la siguiente acción útil. No investigar sin fin cuando ya
hay evidencia suficiente.

**Backpressure**: no seguir acumulando cambios ni avanzar si hay fallos,
contradicciones, dependencias sin resolver o información insuficiente.

## Las capacidades que usan

Los playbooks se apoyan en las skills: `investigacion` para el estado del
arte, `architect-decisions` para las decisiones de forma, `testing` para las
pruebas, `cierre` y `judgment` para la revisión. Cargar la que el trabajo
necesite, no todas.
