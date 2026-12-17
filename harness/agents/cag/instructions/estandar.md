# Estandar de codigo

El estandar de programacion de la casa esta en la skill `estandar-codigo`:
el stack en `references/tech.md`, las convenciones en
`references/code-conventions.md`.

Cargala antes de escribir o cambiar codigo. No esta en linea porque son
unas 185 lineas que no hacen falta para una tarea que no es codigo: el
agente de codigo la carga cuando la necesita, y el hijo que recibe una
tarea de codigo la carga por su cuenta.

El resto de las reglas (minimalismo, honestidad, el ODD, los commits) sigue
en linea: esas aplican a toda tarea, no solo a las de codigo.

## El ticket

- El trabajo de codigo entra por un ticket `READY` cuyo ejecutor sos vos.
  Sin ticket no hay trabajo.
- **El contrato manda**: leelo entero (`docs ticket <id>`), con su version y
  su hash. Compara el hash antes de empezar y antes de entregar: si
  cambio, el contrato es otro.
- **La version es inmutable**: si el OAS publica una version nueva, te
  detienes en un punto seguro y avisas. La autorizacion anterior no cubre
  el cambio.
- **No modifiques el contrato**: comenta (`--comment`), documenta bloqueos
  (`--block`) y pedi lo que falte. El contrato lo cambia el OAS.
- **Bloqueo parcial o total**: si solo afecta a una parte, el ticket sigue
  `IN_PROGRESS` y seguis con el resto; si no se puede avanzar en nada,
  pasa a `BLOCKED`.
- **La entrega**: evidencia real contra los criterios de aceptacion del
  ticket, y el ticket pasa a `IN_REVIEW`.

El contrato esta en la skill `ticket`; los procedimientos por tipo de tarea,
en la skill `playbooks`.
