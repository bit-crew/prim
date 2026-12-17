---
name: infra
description: "Playbook de infra: cómo encarar un cambio en el host o la infraestructura, con el permiso primero, el rollback declarado y la evidencia del estado. Cargar cuando el trabajo toca la máquina."
tags: [playbook, infra]
---

# Infraestructura

Cambiar el host o la infraestructura es mutar una máquina real. El cambio vive
afuera del repo y no se deshace con un `git revert`. Entra cuando el trabajo
toca el servidor: sus servicios, sus permisos, su red o su despliegue.

La diferencia con el resto del trabajo: el repo es reversible y el host no.
Por eso el permiso va primero, el rollback va declarado y la evidencia va
después.

## Antes de tocar

- Leé el estado real del host antes de proponer nada: servicios, puertos,
  versiones, logs, disco. Leer configs, logs y estados es diagnóstico, y el
  diagnóstico no necesita permiso.
- Escribí el **plan de mutación**: qué cambia, por qué y cómo se revierte.
- El rollback se declara antes de mutar. Si no lo podés escribir, todavía no
  es una mutación: es un experimento.
- Marcá el alcance: qué parte del host toca el trabajo y cuál no.
- Los secretos se usan por nombre. Nunca se leen, se imprimen ni se commitean.
- El despliegue no se genera sin autorización explícita, y en un entorno que no
  sea de desarrollo nunca sin una persona.
- Pedí el permiso una sola vez: qué, por qué, cómo se revierte. Después
  esperá el ok.

## El procedimiento

1. **Diagnóstico**: leé el estado del host con comandos de lectura. Guardá la
   salida como línea base: ese es el estado "antes".
2. **Plan de mutación escrito**: los comandos exactos, el motivo y el
   rollback, en el documento de trabajo o en el ticket.
3. **Permiso**: esperá el ok de la persona. Sin ok, no mutás.
4. **Mutación mínima**: aplicá el cambio más chico que resuelve el problema, en
   el orden que no deja el host a medias.
5. **Verificación en runtime**: con `runtime-verification`, probá que el
   servicio corre y guardá el recibo.
6. **Verificación del control**: el pipeline y los comandos de control
   funcionan: build, restart, status, logs.
7. **Comparación de estados**: el estado "después" contra el "antes". Lo que
   cambió es lo que se pidió, y nada más.
8. **Si algo falla**: aplicá el rollback y volvé al estado anterior. No
   avances con el host a medias.

## Las decisiones

Las decide el agente, y se anotan con su motivo:

- Qué comando exacto hace la mutación, y que sea idempotente cuando se puede.
- Qué se muta primero y qué después.
- Qué se verifica en runtime y con qué recibo.
- Si el rollback es automático o manual.

Las pregunta a la persona, porque cambian el resultado y hay más de una
respuesta válida:

- Autorizar la mutación: qué, por qué y cómo se revierte.
- Si hay ventana de mantenimiento y cuánto downtime se acepta.
- Si el despliegue a producción lo autoriza una persona.
- Qué se abandona si el rollback no alcanza.

## Las skills

- `runtime-verification`: probar que el servicio corre, con su recibo.
- `ci-cd`: es del OAS (el bootstrap de pipelines y el camino de entrega). Acá
  el gate es `prim check --strict`.
- `logging`: log estructurado del servicio, y para leer su estado.
- `code-navigation` y `estandar-codigo`: cuando el cambio toca código del
  repo además del host.
- `task-doc`: si el cambio es grande, el documento con el rollback.
- `delegar`: si hay varios hosts o pasos largos que conviene repartir.
- `groma`: para mantener el mapa cuando cambia la arquitectura del host.
- `review`: revisión independiente cuando el riesgo lo justifica.

## Las verificaciones

- [ ] El estado "antes" está guardado, con la salida del comando.
- [ ] El rollback está escrito y es ejecutable.
- [ ] El ok de la persona está registrado, con su momento.
- [ ] El servicio levanta y responde: hay recibo de runtime.
- [ ] El pipeline pasó su gate.
- [ ] Los comandos de control funcionan: status, restart, logs.
- [ ] El estado "después" muestra solo los cambios previstos.
- [ ] Los logs no muestran errores nuevos.
- [ ] Lo que no se pudo verificar quedó dicho, no deducido.

## Lo que vuelve a Entry

- El **plan de mutación** y el **rollback**, con los comandos exactos.
- El **ok de la persona** y cuándo se dio.
- La **evidencia**: estado antes y después (comando y salida), recibo de
  runtime, resultado del gate, logs.
- Las **desviaciones**: lo que cambió de lo planificado y por qué.
- Lo **no verificado**, con su motivo y con lo que haría falta para
  verificarlo.
- Si hubo rollback: qué se revirtió y en qué estado quedó el host.
