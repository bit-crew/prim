---
name: refactor
description: "Playbook de refactor: cómo cambiar la forma sin cambiar el comportamiento, con los tests existentes como red y el diff legible como cambio de forma. Cargar cuando el trabajo es el mismo comportamiento, otra forma."
tags: [playbook, refactor]
---

# Refactor

Un refactor cambia la forma y deja el comportamiento igual. Por eso la red no
se arma: se usa la que ya existe. Los tests son el contrato del
comportamiento, y el refactor no los mueve: si hace falta tocar sus
expectativas, cambió el comportamiento.

## Antes de tocar

- Leé el contrato: qué se reorganiza y qué se declara que no cambia.
- Corré la suite **antes** de tocar nada. La red tiene que estar verde: una
  suite roja antes no es un refactor, es un bug-fix.
- Si no hay tests que cubran lo que vas a reorganizar, primero los hay: un test
  que fija el comportamiento actual.
- Leé el código que se va a mover, entero. Un refactor a ciegas rompe cosas.
- Anotá qué no se toca: la API pública, los formatos, los contratos.

## El procedimiento

1. **Red de tests verde**: la suite pasa antes del cambio. Esa es la línea de
   partida.
2. **Elegir la forma**: qué queda dónde, qué nombre lleva, qué se fusiona o se
   separa. La forma más simple que cumple.
3. **Cambio de forma, mínimo**: mover, renombrar, reorganizar. Sin cambios de
   comportamiento escondidos.
4. **La misma comprobación**: los mismos tests, el mismo resultado. Si un test
   necesitó cambiar su expectativa, se lee como cambio de comportamiento: es
   una feature, y vuelve a Entry.
5. **Sin features coladas**: si al reorganizar aparece una mejora de
   comportamiento, se anota y se deja para otro trabajo.
6. **El mapa**: si la forma cambió, `groma` se actualiza en el mismo cambio.
7. **Revisar**: el diff tiene que poder leerse como un cambio de forma. Si se
   lee como un cambio de comportamiento, es una feature.

## Las decisiones

Las decide el agente:

- La forma concreta: qué archivo, qué nombre, qué orden.
- Si algo se mueve, se renombra o se fusiona.
- Qué tests nuevos hacen falta para cubrir lo que no estaba cubierto.

Las pregunta a la persona, porque cambian el resultado:

- La forma, cuando hay más de una respuesta válida y el equipo tiene que
  elegir una.
- Si el cambio toca la API pública, el contrato o los datos: eso ya no es
  refactor.
- Ampliar el alcance.

## Las skills

- `testing`: los tests que fijan el comportamiento, antes de reorganizar.
- `estandar-codigo`: el estándar de código, que el refactor tampoco se saltea.
- `code-navigation`: para medir el radio de impacto del movimiento.
- `groma`: el mapa vivo de arquitectura, si la forma cambió.
- `architect-decisions`: cuando la forma tiene más de una respuesta válida.
- `runtime-verification`: la ejecución real, con su recibo.
- `fix-forward`: el bucle delegate → gate → corrección, si el gate falla.
- `review` o `judgment`: el diff de un refactor se lee bien en revisión.
- `task-doc`: si el refactor es grande, el documento con el orden.

## Las verificaciones

- [ ] La suite pasaba antes del cambio.
- [ ] La misma suite pasa después, sin cambiar expectativas.
- [ ] Si faltaba cobertura, hay tests nuevos que fijan el comportamiento
  actual.
- [ ] La API pública, los contratos y los formatos no cambiaron.
- [ ] El mapa de arquitectura está actualizado, si la forma cambió.
- [ ] El diff se lee como un cambio de forma.
- [ ] Ningún archivo ajeno se modificó.

## Lo que vuelve a Entry

- La **forma** antes y después: qué se movió, se renombró o se fusionó.
- Los **archivos** tocados, uno por línea.
- La **evidencia**: la misma suite, antes y después, con su resultado.
- Los **tests** nuevos, si los hubo, y qué fijan.
- Las **decisiones** tomadas y las **pendientes**, con la pregunta abierta.
