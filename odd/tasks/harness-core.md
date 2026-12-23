# harness-core — Core independiente de los agentes

Head: prim separa sus **capacidades** (reglas, estándares, políticas, contratos,
workflows, ticketing y memoria) de los **agentes** que las usan (razonamiento,
conversación y orquestación). Hoy el harness mezcla las dos cosas: el
contenido de prim vive en instrucciones por runtime, y la lógica de los
tickets vive en una tool del harness que además escribe las tablas del core.

Este documento es la **propuesta** (inspección, arquitectura objetivo y plan
de migración). No implementa nada hasta que el dueño lo apruebe.

Base: el pedido de reorientación del dueño (2026-12-17), `task.md` (la fuente
de verdad del modelo de tickets), `core/docs/` (los axiomas de prim) y el estado
actual del harness.

## Specs

- S1 (user, 2026-12-17, verbatim): "Extraer del harness las capacidades que pertenecen a Prim y hacerlas independientes del agente y del protocolo."
- S2 (user, 2026-12-17, verbatim): "**Prim Core:** reglas, estándares, políticas, contratos, workflows, ticketing y acceso a memoria. **CLI y MCP:** interfaces para acceder a las capacidades del Core. La lógica debe existir una sola vez, independientemente de cómo se consuma. **Agentes:** mantienen el razonamiento, la conversación y la orquestación."
- S3 (user, 2026-12-17, verbatim): "Evaluar qué componentes actuales deben trasladarse al Core y cuáles deben permanecer en cada agente."
- S4 (user, 2026-12-17, verbatim): "No deben compartir el mismo modelo de configuración."
- S5 (user, 2026-12-17, verbatim): "OAS es un agente generalista. Debe seguir el estándar operativo definido por Prim, independientemente del runtime que utilice. Cada empresa podrá adaptar ese estándar mediante configuraciones explícitas, sin modificar las garantías fundamentales de Prim."
- S6 (user, 2026-12-17, verbatim): "Prim proporciona el conocimiento y los procedimientos; OAS interpreta, investiga, conversa, analiza y toma decisiones." y "OAS conduce la entrevista y decide qué preguntar. Prim proporciona el método y aplica las reglas."
- S7 (user, 2026-12-17, verbatim): "Utiliza `task.md` como fuente de verdad para el modelo de tickets. No redefinas sus reglas."
- S8 (user, 2026-12-17, verbatim): "CAG ... debe poder combinar: Reglas y estándares de Prim. Reglas y convenciones de la empresa. Convenciones del proyecto. Preferencias personales del desarrollador. Skills propias y externas."
- S9 (user, 2026-12-17, verbatim): "Debe existir una jerarquía clara para resolver conflictos: las políticas de seguridad y las restricciones obligatorias de la empresa no pueden ser sobrescritas por preferencias personales."
- S10 (user, 2026-12-17, verbatim): "Conservar la arquitectura actual definida para CAG: **Entry → Playbooks → Skills**. Mantener los playbooks existentes: `bug-fix`, `feature`, `refactor`, `infra`, `migración` e `investigación`. Entry debe seguir siendo pequeño; los playbooks y las skills deben cargarse progresivamente. No trasladar a CAG los procedimientos de Grilling de OAS ni unificar artificialmente sus arquitecturas."
- S11 (user, 2026-12-17, verbatim): "Revisar cómo desacoplar Engram para que pueda utilizarse desde los distintos agentes." y "Conocimiento oficial de Prim: permanece en el Core. Contexto de proyectos e historial: permanece en memoria. Memoria y aprendizajes propios de cada agente: deben poder mantenerse separados." y "La memoria ... nunca debe sustituir al Core como fuente de verdad de políticas, contratos y estándares." y "Un agente nuevo debe poder consultar Prim y obtener la información vigente sin depender de la memoria de otro agente."
- S12 (user, 2026-12-17, verbatim): "Evaluar CLI y MCP como dos interfaces del mismo Core. ... No duplicar implementaciones ni depender de funcionalidades opcionales que todos los clientes no soportan."
- S13 (user, 2026-12-17, verbatim): "Los permisos, validaciones y restricciones deben aplicarse en Prim Core, no depender de que el agente se comporte correctamente."
- S14 (user, 2026-12-17, verbatim): "Cada runtime debe tener únicamente la integración e instrucciones mínimas necesarias para descubrir y utilizar Prim."
- S15 (user, 2026-12-17, verbatim): "El alcance es reestructurar el harness dentro de Prim, no reestructurar Prim alrededor del harness."
- S16 (user, 2026-12-17, verbatim): "No implementes hasta presentar esta propuesta. No hagas una reescritura general ni elimines componentes sin justificarlo. Parte de la arquitectura y el código existentes."
- S17 (user, 2026-12-17, verbatim): "Preservar las funcionalidades y garantías actuales." y "Evitar duplicación de reglas y conocimiento. No introducir capas, abstracciones o servicios innecesarios."
- S18 (task.md, verbatim): "El ticket es el **único disparador** de trabajo y el **único contrato** entre OAS, CAG y personas." y "**El contrato es inmutable durante la ejecución.**"

## Tasks

| ID | Spec | Route | Commit |
|----|------|-------|--------|
| W1 | S1,S2,S3,S16 | Parent: la inspección y el diagnóstico, con evidencia | commit |
| W2 | S1,S2,S3,S4,S5,S6,S7 | Parent: la arquitectura objetivo y el reparto por componente | commit |
| W3 | S8,S9,S10 | Parent: la configuracion empresarial del OAS y la jerarquia de skills del CAG | commit |
| W4 | S11,S12,S13,S14 | Parent: CLI, MCP y Engram | commit |
| W5 | S6,S7,S16 | Parent: el plan de migracion incremental, con riesgos y criterios de aceptacion | commit |

## Log

- L1 (2026-12-17, user): el pedido de reorientacion. "Quiero reorientar la arquitectura del harness para desacoplar Prim de los agentes y permitir que sus capacidades sean utilizadas por distintos runtimes." Con la instrucción de no implementar hasta presentar la propuesta.

## 1. La arquitectura actual y los acoplamientos

### 1.1 El mapa

| Pieza | Donde | Que hace |
|---|---|---|
| El registro de contenido | `harness/manifest.toml` | 7 instrucciones (por `scope` y `always`), 2 agentes (`pi`→cag, `zeroclaw`→oas), 3 clases, 30 skills, 4 tools |
| Las instrucciones permanentes | `harness/common/instructions/` (principles, router, style, communication, commits) + `harness/agents/cag/instructions/entry.md` + `harness/agents/oas/instructions/oas.md` | El prompt que se arma en cada agente |
| Las skills | `harness/skills/<id>/SKILL.md` | El metodo y las capacidades, en el estandar de Agent Skills |
| Las tools | `harness/tools/{docs,embed,visual,check_style,check_skill}/` | 5 binarios; el `docs` tiene 17 comandos (documentos, RAG, tickets, roster, traza) |
| El instalador | `harness/installer/src/` | Escribe las instrucciones, copia las skills, baja los binarios, instala Engram |
| Los scripts | `harness/scripts/{delegate,fix-forward,judgment,freeze-diff}.sh` | Delegar a un hijo, el bucle del gate, los dos jueces ciegos |
| El modelo de prim | `core/src/schema/ddl.sql` + `core/docs/` (10 documentos) | Los axiomas, el data fabric, la gobernanza, el modelo de tickets |

### 1.2 Los acoplamientos, con la evidencia

**P1. La distribucion de contenido esta atada a Pi, no al rol.**
`manifest.toml:66-74` mapea runtime a contenido, pero el instalador solo
conoce a Pi: `SUPPORTED_AGENTS = &[PI_AGENT]` (`agent.rs:14-17`) y
`instruction_body()` consulta solo `manifest.agent(PI_AGENT)` (`agent.rs:475`).
Las instrucciones se escriben siempre en `~/.pi/agent/AGENTS.md`
(`agent.rs:402,497`), dentro de una region con marcadores (`agent.rs:520`).
Consecuencia: el rol `oas` esta declarado y **nunca se instala**
(`agent.rs:436` avisa "el adapter de {id} todavia no existe").

**P2. El adapter de ZeroClaw no existe.** `engram setup zeroclaw` solo esta
anotado como intencion (`harness/runtimes.md:23`).

**P3. Las tools son binarios y el agente los llama con bash.** `docs` expone 17
comandos CLI (`docs/src/main.rs:25-45`) con `PRIM_DOCS_DSN` o un SQLite local
(`main.rs:60-67`). **No hay ningun servidor MCP en el repo**: no hay
dependencias ni implementaciones de `modelcontextprotocol` ni `jsonrpc`.

**P4. El catalogo de clases es de Pi.** `[[classes]]` declara modelo, nivel y
verbos canonicos (`manifest.toml:81-97`), y `delegate.sh` los traduce a las
herramientas de Pi (`delegate.sh:120-149`) y lanza `pi --model ... -p @prompt.md`
(`delegate.sh:320`). `judgment.sh` y `fix-forward.sh` heredan ese acoplamiento
(`judgment.sh:40-41`, `fix-forward.sh:197`).

**P5. La memoria es de Pi.** El instalador baja Engram, corre `engram setup pi`
(`agent.rs:301-314`), levanta el servicio systemd (`agent.rs:348`) y escribe la
extension guard de Pi (`agent.rs:144,381-382`). El protocolo de memoria entra
en el prompt por un marcador en el contenido (`router.md:50`,
`agent.rs:488,574-577`). El OAS no tiene memoria.

**P6. La logica de los tickets vive en el harness, pero el modelo es del core.**
`harness/tools/docs/src/tickets.rs` implementa la maquina de estados y las
politicas sobre las tablas del core (`entities`, `catalog`, `events`), y el CLI
**confia en los flags** que le pasan (`--actor`, `--as`): la identidad la
afirma el que llama.

**P7. Las reglas de prim estan duplicadas.** El contrato de los tickets vive
en tres sitios: la skill `ticket` (`harness/skills/ticket/SKILL.md`),
`core/docs/TICKETS.md` y el bloque permanente del OAS
(`harness/agents/oas/instructions/oas.md`). El test de desincronizacion vigila
los dos primeros (`tickets.rs`, `include_str!`), no el tercero.

**P8. No hay configuracion por empresa ni precedencia de skills.**
`core/src/config.yaml` es una plantilla, no esta integrada al harness ni al
instalador. El unico override por proyecto que existe es el tema visual
(`tools/visual/src/lib.rs:72-88`). Y el instalador **borra** la carpeta de
una skill antes de copiarla (`installer/src/main.rs:271-276`), asi que no hay
forma de que convivan dos skills del mismo nombre: no hay jerarquia.

## 2. La arquitectura objetivo

Tres capas, con una sola regla que las separa: **la capacidad es del Core, el
juicio es del agente, y el runtime es un adaptador**.

```
                     ┌──────────────────────────────────────────┐
                     │  PRIM CORE                                │
  reglas, standards, │  - la logica (una sola copia)            │
  politicas,         │  - los contratos (tickets, memoria)       │
  contratos,         │  - las politicas y las garantias          │
  workflows,         │  - el contenido: estandares, plantillas   │
  ticketing, memoria │                                          │
                     └───────────────┬──────────────────────────┘
                                     │
                 ┌───────────────────┴───────────────────┐
                 │                                       │
        ┌────────▼─────────┐                   ┌─────────▼─────────┐
        │  CLI (docs)      │                   │  MCP (prim-mcp)   │
        │  la misma logica │                   │  la misma logica  │
        └────────┬─────────┘                   └─────────┬─────────┘
                 │                                       │
                 │            ┌──────────────────────────┘
                 │            │
        ┌────────▼────────────▼─────────┐        ┌──────────────────┐
        │  AGENTES                       │        │  RUNTIMES        │
        │  - OAS: el estandar de prim,   │        │  - el manifest   │
        │    la entrevista, el criterio  │        │  - las clases    │
        │  - CAG: Entry -> Playbooks ->  │        │  - un installer  │
        │    Skills, la jerarquia       │        │    por runtime   │
        └───────────────────────────────┘        └──────────────────┘
```

- **El Core** tiene la logica, las reglas y las garantias. Es lo unico que
  se despliega una vez y lo que todos los agentes consultan.
- **CLI y MCP** son dos interfaces del mismo Core. Ninguna reimplementa nada.
- **Los agentes** mantienen el razonamiento, la conversacion y la
  orquestacion. Reciben el metodo del Core y agregan el criterio.
- **Los runtimes** son adaptadores: saben donde vive el Core y como se le
  habla. Nada mas.

Las reglas que sostienen el diseno:

1. **Una sola logica.** El CLI y el MCP son dos puertas a la misma libreria.
2. **El Core aplica, el agente pide.** Los permisos, las validaciones y las
   transiciones se resuelven en el Core. Un agente que se porta mal no puede
   abrir un ticket que no le corresponde.
3. **El Core no depende del agente.** Ni del runtime, ni del protocolo, ni de
   la memoria.
4. **La memoria no es la fuente de verdad.** Es contexto y learning; las
   politicas y los contratos se leen del Core, siempre vigentes.

## 3. Que queda en OAS, que queda en CAG, que pasa al Core

| Pieza | Hoy | Destino | Por que |
|---|---|---|---|
| La maquina de estados de los tickets | `tickets.rs` (el harness) | **Core** | Es el contrato de prim; `task.md` es su fuente y el Core lo aplica |
| Las politicas (aprobacion, riesgo, permisos) | `tickets.rs` | **Core** | Son garantias: las aplica el Core, no el agente |
| El DDL y el plegado del log | `core/src/schema/ddl.sql` + `ticket_store.rs` | **Core** | Ya son del core; lo que falta es la logica al lado del modelo |
| El roster (personas, proyectos, equipos) | `ticket_store.rs` | **Core** | Es la identidad de la empresa, no del agente |
| Los documentos, el RAG y la traza | `docs` | **Core** | Son capacidades de prim, no del harness |
| Los estandares de codigo, testing, revision | `skills/estandar-codigo`, `testing`, `review` | **Core** (como contenido) | Son "las reglas y estandares de prim" del enunciado; se sirven por MCP y se copian al runtime |
| El contrato de los tickets (la skill) | `skills/ticket/SKILL.md` | **Core** (como contenido) | Es la semantica del producto; la copia en el runtime es el respaldo |
| La escalera del intake, la politica de aprobacion | `oas.md` | **Core** | Hoy estan duplicadas en tres sitios (P7) |
| El protocolo de memoria | el marcador `ODD_MEMORY` | **Core** (como contenido) | Es una politica de prim, no del runtime |
| El metodo de OAS (la entrevista, cuando preguntar) | `oas.md` + `grilling` | **OAS** | El dueno lo dijo: "OAS conduce la entrevista y decide que preguntar" |
| El criterio de OAS | `oas.md` | **OAS** | El juicio es del agente |
| El Entry | `agents/cag/instructions/entry.md` | **CAG** | Es la arquitectura que el dueno quiere conservar |
| Los seis playbooks | `skills/{bug-fix,feature,refactor,infra,migracion,investigacion}` | **CAG** | Igual: se conservan |
| Las skills de capacidad (testing, review, judgment, fix-forward, ...) | `harness/skills/` | **CAG** (con jerarquia) | El CAG combina las de prim, las de la empresa, las del proyecto y las del desarrollador |
| El manifesto, las clases, el installer | `manifest.toml`, `installer/` | **Runtime** | Son el adaptador: por eso pueden ser Pi, ZeroClaw, Muse o Grok |
| Los scripts de delegacion | `scripts/*.sh` | **CAG** + **Runtime** | `freeze-diff.sh` es neutral; `delegate.sh` conoce el comando del runtime |

## 4. La configuracion empresarial del OAS y la jerarquia de skills del CAG

### 4.1 OAS: el estandar de prim, con adaptacion controlada

- **El estandar es del Core**: el Intake (que se responde en el chat y que se
  abre un ticket), la definicion y la plantilla de un buen ticket, los criterios
  de calidad y de validacion, los estados, las transiciones y los permisos, y
  el metodo de la entrevista (como se conduce, que se pregunta).
  El Core lo sirve (por MCP y por CLI) y lo aplica.
- **La empresa lo adapta con un archivo explicito** (`prim.yaml` en la empresa
  o en el proyecto), con tres niveles: el estandar del Core, la adaptacion de
  la empresa (los roles, los PO, los equipos, whom se escala, como se nombra a
  las preguntas) y el contexto del proyecto.
- **Lo que no se puede relajar**: las garantias del Core. Son las politicas de
  aprobacion (el codigo, la infra y el host los aprueba una persona), la
  inmutabilidad del contrato con su huella, el modelo de permisos, la
  obligacion de registrar la traza y las reglas de riesgo.
  **La adaptacion puede endurecer, nunca aflojar**: el validador del Core
  rechaza un archivo que contradiga una garantia, y lo dice con el nombre de
  la garantia. No es una convencion: es codigo del Core.
- El OAS decide **que preguntar y cuando**; el Core dice **como se valida** lo
  que el OAS escribio. Ningun de los dos duplica al otro.

### 4.2 CAG: la jerarquia de skills

Cinco niveles, en orden de prioridad:

| Nivel | De quien | Prioridad |
|---|---|---|
| 1. Prim | El Core (los estandares y las politicas) | No se puede sobrescribir |
| 2. La empresa | Las reglas y convenciones de la empresa | Obligatorias: solo se endurecen |
| 3. El proyecto | Las convenciones del repositorio | Especifican el nivel 2, con excepcion explicita |
| 4. El desarrollador | Sus preferencias | Nunca pisan el nivel 2 |
| 5. Las skills propias y externas | Marketplace y del agente | Se agregan al final |

**El mecanismo**, sin capas nuevas:

- Las skills viven en un arbol por nivel (`prim/`, `empresa/`, `proyecto/`,
  `dev/`, `externas/`), y el instalador **resuelve por nivel**: copia el nivel
  mas bajo al destino y cada nivel mas alto sobreescribe al anterior. Hoy el
  instalador borra y copia (`installer/src/main.rs:271-276`), asi que el
  sobreescribir por nivel es el mismo mecanismo con orden.
- Dos skills del mismo nombre en niveles distintos dejan **una sola** en el
  destino: la que gana por prioridad. Se acaban los nombres duplicados.
- **Las politicas del Core no son skills**: son el contenido del Core y sus
  controles en runtime. Por eso ninguna skill, de ningun nivel, puede
  debilitarlas. El nivel 1 no es "una skill mas": es el Core.
- La excepcion del nivel 3 (un proyecto que necesita apartarse de la regla de
  la empresa) es **explicita**: el archivo del proyecto la declara y el
  validador del Core la acepta solo si la regla de la empresa la permite.

## 5. CLI, MCP y Engram

### 5.1 CLI

El binario `docs` de hoy, sin cambios de comportamiento: es la interfaz
directa para una terminal. Le agregan los comandos de consulta del Core
(`docs standard <id>`, `docs policy show`), para que una persona o un script
puedan leer lo vigente sin pasar por un agente.

### 5.2 MCP

Un binario nuevo (`prim-mcp`) sobre la **misma libreria** que el CLI. Por
capa del protocolo:

| Capa | Que expone prim |
|---|---|
| Tools | Las operaciones: los tickets (las de `core/docs/TICKETS.md` seccion 11), los documentos, la busqueda, el RAG, la traza, el roster |
| Resources | Los estandares, la plantilla del contrato, la politica vigente, el estado de un ticket |
| Prompts | Las plantillas: la entrevista, la definicion de un ticket |
| Skills (extension) | Los comportamientos: los playbooks, el ODD, el metodo de la entrevista. Se descubren y se cargan bajo demanda, en la version que corre el servicio |
| Elicitation (nucleo) | Las aprobaciones: el servidor pregunta a la persona y recibe una respuesta tipeada |
| Tasks (extension) | Las operaciones largas, en segundo plano, con un handle durable |

Dos reglas que acotan el alcance:

- **La logica es una sola.** Las dos interfaces llaman a la misma libreria; no
  hay una implementacion por protocolo.
- **Nada opcional es obligatorio.** El nucleo del protocolo (tools, resources,
  prompts) es la base. Las extensions se negocian: el cliente declara su
  capacidad en cada request (`clientCapabilities`) y el servidor anuncia las
  suyas en `server/discover`. Un cliente que no habla la extension no la ve y
  sigue funcionando.

Con elicitation, ademas, se resuelve el problema que el verificador marco: la
identidad de quien aprueba deja de ser un flag que afirma el que llama, y pasa
a ser la sesion.

### 5.3 Engram

| Que | Donde | Por que |
|---|---|---|
| El conocimiento oficial de prim (los estandares, los contratos, las politicas) | **El Core** | Es la fuente de verdad. Si estuviera en la memoria, un agente nuevo dependeria de lo que otro escribio |
| El contexto de proyectos y el historial | **La memoria**, compartida y con su ambito | Es lo que evita consultas repetidas |
| Los aprendizajes de cada agente | **La memoria**, con un ambito por agente | El OAS y el agente de codigo no mezclan lo que aprendieron |

El protocolo de memoria (consultar antes de explorar, guardar lo aprendido)
deja de ser un marcador en un archivo del router (`router.md:50`) y pasa a ser
**contenido del Core**, que cada runtime sirve. El cliente de memoria (la
extension guard de Pi) es del adapter: se instala por runtime, y el
comportamiento es el mismo.

La garantia: un agente nuevo consulta el Core y obtiene la informacion
vigente, sin depender de la memoria de otro. La memoria es una
optimizacion, nunca la fuente.

## 6. Que se reutiliza, que se modifica, que se elimina

| Componente | Veredicto | Detalle |
|---|---|---|
| `tickets.rs`, `ticket_store.rs`, `requests.rs` | **Se reutilizan y se mudan** | Son la logica del Core; pasan a ser la libreria |
| `core/src/schema/ddl.sql` | **Se conserva** | Ya es el modelo canonico; el Core lo aplica |
| `core/docs/TICKETS.md` | **Se conserva** | Es la especificacion del contrato; el Core la aplica y la sirve |
| El binario `docs` | **Se conserva** | Es el CLI del Core; mismo nombre y mismo comportamiento |
| El nuevo `prim-mcp` | **Se agrega** | La segunda interfaz, sobre la misma libreria |
| `manifest.toml` | **Se modifica** | El contenido se declara por rol, no por runtime; se agrega el asset del MCP |
| `installer/` | **Se modifica** | Un adapter por runtime; la resolucion de skills por nivel; el contenido del Core por nivel tambien |
| `agents/cag/instructions/entry.md` | **Se conserva** | El Entry sigue siendo el punto de entrada del CAG, y sigue siendo chico |
| Los seis playbooks | **Se conservan** | Con la diferencia de que el Core tambien los sirve (para los runtimes que no los tengan locales) |
| `skills/ticket/SKILL.md` | **Se conserva, pero pasa a ser contenido del Core** | Hoy esta triplicada (P7): el Core la tiene, y el runtime recibe la copia |
| `agents/oas/instructions/oas.md` | **Se modifica** | Se achica: las reglas del producto pasan al Core; queda el criterio del OAS |
| `common/instructions/{principles,router,style,communication,commits}.md` | **Se modifican** | Las politicas de prim pasan al Core; queda el minimo por runtime |
| `harness/skills/odd/` | **Se conserva** | El metodo, con el matiz de que el Core tambien lo sirve |
| El marcador `ODD_MEMORY` | **Se elimina** | El protocolo de memoria pasa a ser contenido del Core, no un marcador en un archivo |
| `skills/playbooks/` (la de seis secciones) | **Ya no existe** | Se sustituyo por los seis playbooks |
| `scripts/freeze-diff.sh` | **Se conserva** | Ya es neutral |
| `scripts/delegate.sh` | **Se modifica** | La forma de lanzar el hijo pasa a ser la del adapter del runtime, no `pi` a pelo |
| `scripts/fix-forward.sh`, `judgment.sh` | **Se modifican** | Dependen de `delegate.sh` |
| `engram` (la extension guard de Pi) | **Se mueve al adapter** | El protocolo es del Core; el cliente, del runtime |

**No se elimina nada de valor**: el nucleo del ODD, los playbooks, las skills de
capacidad, el modelo del core, el DDL y las garantias se conservan. Lo que se
elimina es la duplicacion (P7) y el acoplamiento a Pi (P1-P5).

## 7. El plan de migracion incremental

Cada fase es una unidad de trabajo con su criterio de aceptacion. La puerta
del repo (`prim check --strict`) corre en todas: es el minimum.

### F1. El Core como libreria (riesgo: bajo)

- El paquete de `docs` pasa a tener un target de libreria: la logica (el
  modelo, el plegado, los tickets, las politicas, el roster, la traza) queda
  en la libreria, y el binario queda como la CLI delgada que ya es.
- El nombre del asset (`docs`) **no cambia**: no se tocan el instalador, el CI,
  los scripts ni las skills que lo nombran.
- **Aceptacion**: los tests del crate siguen en verde sin cambios de
  comportamiento; el gate pasa; la salida de la CLI no cambia.

### F2. La interfaz MCP (riesgo: medio)

- El binario `prim-mcp` sobre la misma libreria, con tools, resources y
  prompts. Elicitation para las aprobaciones. Las extensions (skills, tasks)
  solo si el cliente las declara.
- **Aceptacion**: el Inspector del MCP ve las tools; un test de paridad
  demuestra que la CLI y el MCP producen el mismo ticket; el gate pasa.

### F3. El Core sirve el contenido (riesgo: medio)

- Los estandares, el contrato de los tickets, la politica de aprobacion y el
  protocolo de memoria pasan al Core, como contenido que se sirve.
- El bloque permanente del OAS deja de duplicar las reglas: las apunta.
- Se borra el marcador `ODD_MEMORY`.
- **Aceptacion**: el bloque siempre-cargado del OAS baja de palabras; un test
  verifica que cada regla del bloque permanente del OAS exista en el Core (no
  hay dos fuentes); el gate pasa.

### F4. La configuracion del OAS y la jerarquia del CAG (riesgo: medio)

- El archivo de configuracion de la empresa con sus niveles y su validador
  (endurecer si; aflojar no).
- Las skills por nivel, resueltas en la instalacion, con el overwrite por
  nivel. Las politicas del Core, fuera del sistema de skills.
- **Aceptacion**: los tests de precedencia y de validacion; la instalacion
  deja una sola skill por nombre; el receipt sigue siendo exacto.

### F5. Los adapters por runtime (riesgo: alto)

- El manifiesto selecciona el contenido por rol, y el installer tiene un
  adapter por runtime. El primero, ZeroClaw (el OAS), que hoy no existe.
- **Aceptacion**: `prim install --agents pi` se comporta como hoy (comparacion
  del prompt instalado); el adapter de ZeroClaw instala el contenido del OAS
  con su formato; el gate pasa.

### F6. La memoria desacoplada (riesgo: medio)

- El protocolo de memoria, del Core. El cliente, por runtime. Los ambitos por
  agente.
- **Aceptacion**: dos ambitos no se mezclan; el Core no lee de la memoria para
  responder una politica; el gate pasa.

### F7. El cierre (riesgo: bajo)

- La documentacion de la arquitectura tal como quedo (no el diseno idealizado),
  la deprecacion de los caminos viejos y las notas de migracion.
- **Aceptacion**: la documentacion coincide con el codigo; el gate pasa.

### El orden y por que

F1 y F2 antes que todo lo demas: sin la libreria, el MCP seria una segunda
implementacion (justo lo que el dueno prohibe). F3 antes que F4: primero la
fuente unica, despues los niveles que la consumen. F5 al final: es el
adapter, y solo tiene sentido cuando el contenido ya no depende del runtime.

## Decisiones que pide el dueno

- **D1. Donde vive el codigo del Core.** Recomendacion: `core/` (una libreria
  al lado de su DDL y sus documentos), con los binarios `docs` (el CLI) y
  `prim-mcp`. La alternativa: dejarlo en `harness/tools/docs` y llamar "Core" al
  paquete, sin mover codigo. El primero es mas claro; el segundo respeta al
  pie de la letra el alcance ("el harness dentro de Prim").
- **D2. El nombre del CLI.** Recomendacion: no renombrar `docs` en esta
  migracion (el asset del release, el instalador, el CI y las skills lo nombran).
  Renombrar es trabajo sin valor ahora.
- **D3. El formato de la configuracion de la empresa.** Recomendacion: YAML,
  el mismo del Core (`core/src/config.yaml`), con el validador en el Core.
- **D4. El orden de las fases.** Recomendacion: F1, F2, F3, F4, F5, F6, F7.
  F5 (el adapter de ZeroClaw) es la que mas riesgo tiene y la que mas valor
  da: es el OAS el que hoy no se instala.
