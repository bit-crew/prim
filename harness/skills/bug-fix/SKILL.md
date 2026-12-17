---
name: bug-fix
description: "Playbook de bug-fix: cómo encarar un fallo, con la reproducción primero, la decisión mínima y las verificaciones. Cargar cuando el trabajo es arreglar un fallo."
tags: [playbook, bug-fix]
---

# Bug-fix

Arreglar un fallo es una secuencia con orden fijo: primero el fallo
reproducido, después el test que lo fija, después el cambio mínimo. El fallo
reproducido no se negocia: sin él, cualquier cambio es una suposición.

## Antes de tocar

- Leé el contrato y sus criterios: el fallo tiene que estar nombrado ahí.
- Localizá el fallo exacto: el comando, la entrada o la secuencia que lo
  dispara, con su salida real.
- Reproducí el fallo **antes de cambiar nada**. Guardá esa salida.
- Identificá la garantía rota: qué promesa del código o del contrato no se
  cumple.
- Leé el código alrededor del fallo, no todo el repo.
- No toques nada hasta tener el fallo reproducido y anotado.

## El procedimiento

1. **Reproducir**: el fallo con su comando o su entrada exactos, y la salida
   real. Si no se puede reproducir, el trabajo no es un bug-fix: falta
   información, y eso vuelve a Entry como bloqueo.
2. **Fijar el fallo en un test**: el fallo reproducido es el RED. Escribí el
   test mínimo que falla con ese error exacto, contra la interfaz pública.
3. **Causa mínima**: la línea o la condición que rompe la garantía. Sin causa
   identificada no hay fix: hay una hipótesis, y se prueba.
4. **Fix mínimo**: el cambio más chico que hace pasar ese test. Sin refactors,
   sin renombres, sin features coladas.
5. **Verde**: el test que fallaba ahora pasa. No avances sobre un test rojo.
6. **Cerrar el alcance**: no toques lo que el contrato no nombra. Si el fix
   revela un segundo defecto, se anota y vuelve a Entry; no se arregla de paso.
7. **Preservar**: el resto de los tests siguen en verde. Lo que sí cambió de
   comportamiento, se anota.
8. **Revisar**: el diff se lee como un fix, una causa y su corrección. Si se
   lee como un rediseño, es otro tipo de trabajo.

## Las decisiones

Las decide el agente:

- Cuál es la causa raíz, y por lo tanto dónde va el fix.
- El alcance exacto del cambio: qué archivo, qué función, qué línea.
- Si el test va en la suite existente o en un archivo nuevo.

Las pregunta a la persona, porque cambian el resultado:

- El comportamiento esperado, cuando el contrato no lo dice y hay más de una
  respuesta válida.
- Si el fix necesita tocar el contrato o ampliar el alcance.
- Si el defecto no se puede reproducir y hay que juntar evidencia antes.

## Las skills

- `code-navigation`: para llegar al fallo sin leer todo.
- `estandar-codigo`: el estándar de código, antes de escribir.
- `testing`: el patrón del test que fija el fallo.
- `runtime-verification`: la ejecución que prueba el fix, con su recibo.
- `fix-forward`: el bucle delegate → gate → corrección, si el gate falla.
- `review` o `judgment`: cuando el riesgo o el radio de impacto lo justifican.
- `consultas`: para leer la fuente de un error que no conocés.
- `logging`: si el fix necesita traza del fallo.

## Las verificaciones

- [ ] El fallo se reprodujo antes de cambiar nada, con su salida.
- [ ] Hay un test que fallaba con ese error exacto y ahora pasa.
- [ ] El test queda en el repo.
- [ ] La suite completa pasa.
- [ ] El comando que reproducía el fallo ahora sale bien.
- [ ] El diff no toca lo que el contrato no nombra.
- [ ] Ningún archivo ajeno se modificó.

## Lo que vuelve a Entry

- La **reproducción**: comando o entrada, y la salida antes y después.
- La **causa raíz**, en una frase.
- El **cambio**: qué se hizo, archivo por archivo.
- El **test** que queda: dónde está y qué falla si el fallo vuelve.
- Las **decisiones** tomadas y las **pendientes**, con la pregunta abierta.
