# Flujo de tickets: OAS y CAG

## Principios

- El ticket es el **único disparador** de trabajo y el **único contrato** entre OAS, CAG y personas.
- OAS habla con humanos y define. CAG ejecuta: no pregunta, escala.
- Solo se crea ticket si hay traspaso a otro actor o trabajo que debe quedar registrado.
- CAG carga por demanda: `entry → playbooks → skills` (referencia: P Stack). Esto reduce el contexto fijo.
- **El contrato es inmutable durante la ejecución.** Quien ejecuta trabaja contra una versión concreta.

---

## 1. ¿Hace falta un ticket?

Escalera de decisión de OAS (idea de Ponytail aplicada a solicitudes, no solo a código). Se para en el primer "sí":

1. ¿Se resuelve ahora en el chat? → responder, sin ticket.
2. ¿Ya existe un ticket o borrador igual? → completarlo con lo nuevo.
3. ¿Es un paso simple para una persona (ej. agregar un rol IAM)? → mensaje de chat.
4. ¿Requiere traspaso o debe persistir? → crear borrador.

**Investigaciones:** sin ticket si OAS las resuelve en la sesión. Con ticket si son largas, las pide otra persona o las usará otro ejecutor. En ese caso el **resultado se escribe en el ticket** para que el siguiente ejecutor lo reciba.

---

## 2. Estructura del ticket

**Obligatorios**

| Campo | Contenido |
|---|---|
| Título | Qué se hace, concreto y específico |
| Problema / necesidad | Qué se resuelve y por qué |
| Resultado esperado | Qué debe quedar logrado |
| Alcance | Qué incluye |
| Fuera de alcance | Qué NO se toca |
| Criterios de aceptación | Condiciones verificables, cada una con su comprobación (comando, prueba o evidencia) |

**Opcionales (solo si aportan)**

| Campo | Contenido |
|---|---|
| Contexto y evidencia | Comportamiento actual, logs, ejemplos, fuentes |
| Restricciones | Límites funcionales, técnicos, operativos o de negocio |
| Dependencias | Sistemas, componentes o tickets necesarios |
| Decisiones pendientes | Dudas a resolver antes de pasar a `READY` |
| Información técnica | Detalles conocidos, sin imponer solución |
| Referencias | Documentos, archivos, conversaciones, issues |

**Metadatos**

| Campo | Valores |
|---|---|
| Tipo | código, infra, investigación, gestión, persona |
| Ejecutor | persona, OAS o CAG (lo fija OAS al definir) |
| Estado | ver sección 3 |
| Versión | número vigente |
| Riesgo | bajo, medio, alto, e indicar si es reversible |
| Origen | reunión, requerimiento, issue, log, propuesta, bloqueo |
| Vínculos | padre, bloqueado por, relacionado con |
| Bloqueos activos | lista de partes bloqueadas (ver sección 7) |

**Versiones:** la versión vigente va **arriba** del ticket. El historial de cambios va **al final**.

---

## 3. Estados y transiciones

| De | A | Quién | Condición |
|---|---|---|---|
| `DRAFT` | `NEEDS_INFO` | OAS | Falta información |
| `NEEDS_INFO` | estado del que venía | OAS | Recogió la información y actualizó el ticket |
| `DRAFT` | `APPROVED` | Persona, o política automática | Es necesario y no está duplicado |
| `APPROVED` | `READY` | OAS | Definición completa y ejecutor asignado (no es automático) |
| `READY` | `IN_PROGRESS` | Ejecutor | Toma una versión concreta |
| `IN_PROGRESS` | `BLOCKED` | Ejecutor | Bloqueo total (ver sección 7) |
| `BLOCKED` | `IN_PROGRESS` | OAS | Resuelto y autorizado |
| `IN_PROGRESS` | `IN_REVIEW` | Ejecutor | PR abierto (o entrega presentada) |
| `IN_REVIEW` | `IN_PROGRESS` | Revisor | Pide cambios |
| `IN_REVIEW` | `DONE` | Automático | PR integrado según las reglas del repositorio |
| cualquiera | `CANCELLED` | OAS o persona | Ya no se hará |

Reglas:

- `READY` exige: sin decisiones pendientes, criterios verificables, ejecutor asignado y permisos compatibles.
- Cada ejecutor solo recibe tickets `READY` cuyo ejecutor sea él (CAG solo toma los de CAG).
- Solo OAS cambia el contrato. Ningún ejecutor lo modifica ni lo completa.

**Política de aprobación automática.** La define una persona en un archivo de configuración versionado (tipos de ticket y nivel de riesgo permitidos). OAS no puede ampliarla. Por defecto: solo gestión de bajo riesgo. Los tickets de **código, infra o host siempre los aprueba una persona**: nacen de fuentes no confiables (logs, reuniones, texto externo) y CAG ejecuta con permisos de código.

---

## 4. Flujo de creación (OAS)

**Entrada.** Reuniones, requerimientos escritos, issues, propuestas proactivas, bloqueos y logs. OAS decide con la escalera de la sección 1. También se puede crear y confirmar desde el chat.

**Revisión del borrador.**

1. Compara con otros borradores y tickets aprobados para evitar duplicados; si hay uno, añade lo nuevo.
2. Pide aprobación; si hay duda, confirma con quien lo pidió.
3. Deja traza de cambios.

**Definición** (`APPROVED → READY`). OAS entrevista a la persona adecuada hasta que el ticket quede claro y verificable, y fija el ejecutor según capacidades y permisos. Usa `grilling` (Matt Pocock): preguntas por rondas, cada una con respuesta recomendada. Si el ticket ya llega completo, OAS solo lo comprueba y lo pasa a `READY`.

**Salida.** Se publica en la plataforma de tickets (GitHub, Jira u otra, por definir).

---

## 5. Quién resuelve

| Ejecutor | Casos | Notas |
|---|---|---|
| Persona | Interacción con el mundo físico o acciones fuera de los permisos del agente | Si es muy simple, mensaje de chat y no ticket |
| OAS | Tareas con skill propia (ej. investigación) | Ticket solo según la sección 1 |
| CAG | Código, infra y similares | Solo tickets `READY`; no usa `grilling` |

---

## 6. Flujo de ejecución (CAG)

**Entrada.** Un ticket `READY` con ejecutor CAG, en una versión concreta.

### 6.1 Entry: comprender y planificar

- Verifica estado, ejecutor y versión del contrato.
- Entiende problema, resultado, alcance y criterios.
- Clasifica por tipo, complejidad, incertidumbre y riesgo.
- Aplica **ODD**: qué explorar, resolver y verificar.
- Aplica **Ponytail**: la solución más sencilla que resuelva todo.
- **Plan proporcional** (prueba de reanudación de ODD): si el trabajo se retoma solo con el ticket y el `git diff`, ejecuta sin plan. Si no, escribe un plan corto (tareas, dependencias, verificaciones) como comentario del ticket.
- Entry coordina y mantiene el plan coherente.

### 6.2 Playbooks y skills

Estructura:

- **Entry:** interpreta, clasifica, planifica y orquesta.
- **Playbooks:** procedimientos por **tipo de tarea** (así funcionan los de P Stack): `bug-fix`, `feature`, `refactor`, `infra`, `migración`, `investigación`. Ejemplo: `bug-fix` exige reproducir primero.
- **Skills:** capacidades reutilizables que usan los playbooks: `research`, `design`, `test`, `review` y herramientas específicas.

Build, Verify, Review y Ship (6.3 a 6.6) son **etapas comunes de todo el proceso**, no playbooks.

**Forward y backpressure (Dex Horthy) operan en todos los niveles:**

- Forward: pasar a la siguiente acción útil; no investigar sin fin cuando ya hay evidencia suficiente.
- Backpressure: no seguir acumulando cambios ni avanzar si hay fallos, contradicciones, dependencias sin resolver o información insuficiente.
- Entry lo aplica al plan global, y cada playbook a su propio trabajo.

Los playbooks reportan resultados, evidencia y decisiones a Entry, que integra y actualiza el plan.

### 6.3 Build: implementar

- Smallest complete change (Ponytail): reutilizar lo existente, sin abstracciones ni dependencias nuevas, sin ampliar el alcance.
- Conservar validaciones y manejo de errores; respetar contratos e invariantes.
- Preferir Bash, archivos y operaciones deterministas (Philipp Schmid).
- Analizar entidades, reglas y contratos cuando el dominio lo exige (Frank Coyle).

### 6.4 Verify: validar con evidencia real

- Contra los criterios de aceptación del ticket.
- Tests unitarios e integración, types, linters, CI, pruebas funcionales, contratos e invariantes, seguridad, efectos secundarios.
- Usar resultados reales de las herramientas para detectar y corregir errores (Lydia Hallie).
- Entry decide si hay evidencia suficiente.

### 6.5 Review: control de calidad

Comprobar que:

- Resuelve el problema original y cumple los criterios.
- No cambió el alcance ni introduce regresiones conocidas.
- Es consistente con la arquitectura y convenciones.
- No añade complejidad injustificada.
- Las verificaciones tienen evidencia suficiente.

Revisión independiente solo cuando el riesgo o la complejidad la justifiquen.

### 6.6 Ship: entrega

PR que:

- Describe problema y solución, y referencia el ticket **y su versión** (`Closes #123`).
- Resume cambios y verificaciones ejecutadas.
- Indica limitaciones o riesgos conocidos.
- Pasa los controles del repositorio.

CAG avisa a OAS con el enlace al PR y la evidencia. Con el PR abierto el ticket pasa a `IN_REVIEW`; pasa a `DONE` cuando el PR se integra.

---

## 7. Bloqueos

**Cuándo.** Requisitos contradictorios, información insuficiente, imposibilidad técnica, dependencia no disponible, necesidad de cambiar alcance o criterios, o una decisión que corresponde a producto o negocio.

**Bloqueo parcial.** Si solo afecta a una parte, el ticket **sigue `IN_PROGRESS`**, la parte afectada se anota en "Bloqueos activos" y el ejecutor continúa con el resto.

**Bloqueo total.** Si no se puede avanzar en nada, el ticket pasa a `BLOCKED`.

**Qué hace el ejecutor.** Documenta el bloqueo **en el ticket** (tipo, qué intentó, qué necesita, quién puede decidir). El chat solo avisa. No modifica ni completa el ticket por su cuenta.

**Qué hace OAS.** Investiga, pide información o contacta a las personas. Si hace falta, crea tickets nuevos **vinculados**. Si el bloqueo sigue sin respuesta, escala a la persona responsable.

---

## 8. Versiones y cambios de contrato

- El ejecutor trabaja contra una versión **inmutable**.
- Si OAS cambia alcance, criterios o restricciones, publica una **nueva versión**. La autorización anterior no cubre el cambio.
- Al haber una nueva versión, el ejecutor se detiene en un punto seguro. OAS evalúa el impacto y decide: continuar, rehacer o cancelar. Si cambia el alcance, vuelve a pasar por aprobación y `READY`.

---

## 9. Permisos (se aplican en el runtime, no solo por instrucción)

| Actor | Puede | No puede |
|---|---|---|
| OAS | Crear, editar, versionar, aprobar (según política) y asignar tickets | Aprobar tickets de código, infra o host sin una persona |
| CAG | Leer tickets, comentar, documentar bloqueos, vincular PR | Modificar el contrato |
| Personas | Aprobar según la política | |

**Por verificar con el tracker elegido:** en varios (por ejemplo GitHub) el permiso de comentar puede ser el mismo que el de editar el cuerpo del ticket. Si es así, guardar cada versión como instantánea con su huella (hash) y que CAG compare contra ella antes de ejecutar y antes de entregar.

---

## 10. Pendientes por decidir

- Plataforma de tickets (los estados serían etiquetas si se usa GitHub Issues).
- Permisos efectivos de cada actor en esa plataforma.
- Conjunto de pruebas para medir la decisión de OAS de crear o no un ticket.
- Flujo de ejecución cuando el ejecutor es OAS o una persona (esta guía detalla solo CAG).
