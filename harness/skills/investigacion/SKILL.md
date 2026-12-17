---
name: investigacion
description: "Playbook de investigacion: cómo encarar una pregunta grande antes de decidir, con la conclusion primero, las fuentes primarias y la decision fundamentada. Cargar cuando el trabajo es resolver una pregunta que condiciona lo demas."
tags: [playbook, investigacion]
---

# Investigación

Una investigación es una pregunta grande: hay que elegir entre sistemas
enteros, con una hipótesis nueva y un plan que desarrollar. Entra cuando la
respuesta condiciona el trabajo que viene.

La diferencia con el OAS: el OAS investiga para las personas y aterriza el
resultado en el RAG. El agente de código investiga dentro de su contrato y
aterriza la decisión en el repo, con la evidencia que la justifica.

## Antes de tocar

- Escribí la pregunta y la decisión que depende de ella. Sin decisión, esto
  es una consulta.
- Delimitá el alcance: qué sistemas completos se comparan y qué queda afuera.
- Mirá el estado actual en el repo antes de la teoría: la decisión tiene que
  servir para este código, este host y estas restricciones.
- Si la respuesta cabe en leer una fuente, es `consultas`: leé y seguí.

## El procedimiento

1. **Delimitar**: la pregunta, la decisión que depende de ella y el alcance.
2. **Cargar `research`**: es la capacidad. Seguí su procedimiento y su
   plantilla; acá no se reescribe.
3. **Recolectar**: fuentes primarias primero (documentación oficial, código,
   changelogs, mediciones propias). Las de apoyo, después.
4. **Comparar sistemas completos**, no features sueltas. Un sistema contra
   otro, con lo que cuesta cada uno.
5. **Sintetizar**: conclusión en el primer párrafo, hallazgos, límites y
   fuentes.
6. **Contrastar con el repo**: cada candidato tiene que servir aquí, con las
   restricciones del contrato.
7. **Fundamentar la decisión**: por qué esta opción y no la otra, y con qué
   criterio se desempata.
8. **Aterrizar**: la decisión y su fundamento van al repo, con su resumen
   breve. Al ticket va el resumen. Nada se queda solo en la conversación.

## Las decisiones

Las decide el agente, y se anotan con su motivo:

- Qué fuente es primaria y cuál es de apoyo.
- Qué sistemas se comparan y qué queda afuera, con el porqué.
- Cuándo la evidencia alcanza para decidir y cuándo falta.
- Qué registro del repo guarda la decisión: documento, ADR o ticket.

Las pregunta a la persona, porque el criterio es suyo y hay más de una
respuesta válida:

- Qué pesa más: costo, riesgo, plazo o reversibilidad.
- Qué se descarta y a cambio de qué.
- Qué restricciones son duro y no se negocian.
- Qué pasa si la evidencia empata.

## Las skills

- `research`: la capacidad de investigar, con su procedimiento y su
  plantilla.
- `consultas`: un dato puntual, con su fuente.
- `architect-decisions`: evaluar la decisión entre opciones.
- `groma`: el mapa de arquitectura, para ubicar el cambio.
- `code-navigation`: explorar sin leer todo.
- `delegar`: repartir la lectura cuando el volumen no entra en un lote.
- `task-doc`: si la investigación es larga, el documento de trabajo.
- `review`: cuando la decisión se aplica a un riesgo alto.

## Las verificaciones

- [ ] La conclusión está en el primer párrafo.
- [ ] Cada afirmación tiene su fuente.
- [ ] Las fuentes primarias van primero.
- [ ] Se compararon sistemas completos, no features sueltas.
- [ ] Los límites están escritos: lo que no se pudo verificar y por qué.
- [ ] La decisión está contrastada con el repo y sus restricciones.
- [ ] La alternativa descartada está, con su motivo.
- [ ] El resultado quedó escrito en el repo, con su resumen breve.

## Lo que vuelve a Entry

- La **conclusión**, en tres o cuatro líneas.
- La **decisión** y su fundamento: por qué esta y no la otra.
- Las **fuentes**, con lo que aporta cada una.
- Los **límites** de lo que no se pudo verificar.
- La **ruta** del documento donde quedó la decisión.
- Lo que queda **abierto**, con la pregunta y a quién le toca.
