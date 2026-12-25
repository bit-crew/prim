# harness-core — Core independiente de los agentes

Head: prim separa sus **capacidades de dominio** (las reglas, los contratos,
los datos, los permisos y las garantías) de los **agentes** que las usan (la
inteligencia y la orquestación) y de los **runtimes** que las consumen.

Hoy eso no existe: `core/` es solo documentación y un DDL, la lógica de
dominio vive en una tool del harness, y el OAS **nunca se instala**.

Este documento es la **propuesta** (Fases 1 y 2 del proceso del dueno) con las
decisiones pendientes (Fase 3). No implementa nada hasta que el dueño lo
apruebe.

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

- S19 (user, 2026-12-17, verbatim): "**Prim Core:** Debe ser independiente de los agentes y de los protocolos de comunicación. Contiene la lógica de dominio, las reglas, las operaciones y los contratos de Prim." y "La lógica de negocio no debe depender de MCP, HTTP, CLI, ZeroClaw o Pi." y "**El Core debe poder utilizarse sin un LLM.**"
- S20 (user, 2026-12-17, verbatim): "**Distribución:** Cada organización despliega su propia instancia de Prim Core en sus cuentas e infraestructura. No construir un Core SaaS compartido que centralice los datos de todas las organizaciones." y "Mantener la arquitectura existente de Prim: Cloudflare Workers para operaciones bajo demanda, Turso para estado transaccional y R2 para almacenamiento. No introducir servicios permanentes adicionales sin justificar su necesidad."
- S21 (user, 2026-12-17, verbatim): "**MCP:** interfaz para agentes compatibles. **CLI:** interfaz para personas, scripts y agentes con acceso a terminal. **HTTP/API:** interfaz de servicio cuando sea necesaria para las integraciones existentes. Todas deben invocar los mismos servicios de dominio." y "Aplicar autorización en el backend. No confiar en las instrucciones del modelo para proteger operaciones." y "Diseñar las capacidades para descubrimiento y carga progresiva. Evitar exponer decenas de herramientas cuando unas pocas operaciones bien diseñadas sean suficientes."
- S22 (user, 2026-12-17, verbatim): "El harness deja de ser el lugar donde se concentra toda la logica de Prim. Su responsabilidad es preparar e integrar los agentes con las capacidades del Core." y "Los agentes deben poder reemplazarse sin tener que reconstruir las capacidades de Prim. El harness debe evitar duplicar políticas y contratos que ya pertenecen al Core."
- S23 (user, 2026-12-17, verbatim): "**D. CLI principal de Prim.** Conservar el binario principal de Prim y su responsabilidad de administración." y "El CLI debe invocar los servicios del Core cuando corresponda. No debe convertirse en una segunda implementación del dominio."
- S24 (user, 2026-12-17, verbatim): "OAS consume las capacidades del Core mediante MCP. Prim Core proporciona las reglas, contratos, procedimientos, validaciones y operaciones. OAS conserva el razonamiento, la interpretación y la interacción con las personas." y "El Core no debe intentar conducir por sí mismo toda la conversación. No trasladar la inteligencia generalista de OAS al MCP."
- S25 (user, 2026-12-17, verbatim): "**Separación de autoridad** - OAS es el único agente autorizado para crear y modificar contratos de tickets. - CAG recibe tickets aprobados y listos para ejecución. - CAG no modifica requisitos, alcance ni criterios de aceptación. - Las personas conservan las aprobaciones que les corresponden."
- S26 (user, 2026-12-17, verbatim): "El archivo `task.md` contiene el contrato funcional completo. No volver a implementarlo desde una interpretación resumida de este prompt."
- S27 (user, 2026-12-17, verbatim): "| Reglas canónicas | Core | | Contratos de dominio | Core | | Procedimientos de dominio | Core | | Instrucciones específicas del agente | Harness | | Entry y Playbooks de CAG | Harness | | Skills oficiales | Harness | | Skills organizacionales | Repositorio/configuración de la organización | | Skills del proyecto | Proyecto | | Skills personales | Entorno del usuario | | Contexto histórico y preferencias | Memoria correspondiente |"
- S28 (user, 2026-12-17, verbatim): "Las instrucciones permanentes deben ser pequeñas. El conocimiento extenso y los procedimientos deben cargarse bajo demanda. Respetar el estándar Agent Skills existente y su compatibilidad con Pi y ZeroClaw. No duplicar documentación canónica en múltiples ubicaciones."
- S29 (user, 2026-12-17, verbatim): "Revisar las implementaciones y decisiones existentes de Engram y Tether antes de cambiar cualquier cosa. No unificar memorias que tienen objetivos y permisos diferentes. La memoria debe poder utilizarse desde diferentes agentes sin convertirla en una dependencia del runtime."
- S30 (user, 2026-12-17, verbatim): "Aprovechar los mecanismos de configuración existentes, incluido `agent.steering`, antes de crear nuevos sistemas de configuración. Cada organización debe conservar la propiedad de sus datos, memoria y servicios."
- S31 (user, 2026-12-17, verbatim): "No introducir frameworks, bases de datos, servicios o dependencias nuevos sin demostrar que resuelven una necesidad real."
- S32 (user, 2026-12-17, verbatim): "No eliminar ni sustituir componentes solamente porque cambie su ubicación arquitectónica. Preservar: el instalador, el manifiesto, los binarios y herramientas, las validaciones, los hooks, las skills existentes, los adapters, los mecanismos de memoria, la configuración actual, las capacidades que ya funcionan." y "Evitar cambios incompatibles innecesarios."
- S33 (user, 2026-12-17, verbatim): "No empieces implementando." y "**Detente y espera aprobación del plan antes de modificar archivos o implementar.**"
- S34 (user, 2026-12-17, verbatim): "**Prim debe ser independiente del agente, pero no independiente de sus propias reglas.** El agente aporta inteligencia y orquestación. Prim aporta capacidades, contratos, datos, permisos y garantías."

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
- L2 (M2, implementada): la instancia del Core por organizacion. El Core compila a `wasm32-unknown-unknown`: el motor local (SQLite) y la extraccion de documentos salen del build del Worker, y el cliente HTTP queda atras del trait `domain::store::ClienteHttp` (`ureq` en el binario, la Fetch API del runtime en el Worker). Los artefactos del despliegue estan en `core/deploy/` (la configuracion de Wrangler con `workers_dev = false`, el shim y el modulo wasm). `prim install core` es el instalador nativo del componente: crea con las API lo que se puede crear (la base de Turso, el bucket de R2, el despliegue del Worker, los canales de Discord y la auth key de Tailscale), reutiliza lo que ya existe, deja anotado con el paso manual exacto lo que no puede crear, imprime el paquete de conexion del MCP y escribe el receipt con lo que escribio, para que `prim uninstall core` lo saque. `prim config` muestra la configuracion efectiva de la organizacion y la valida (el validador es el del Core, `core/src/config.rs`).
- L3 (M2, el riesgo de D9 verificado): **el runtime del Worker no tiene I/O sincronico.** El dominio del Core es sincrono y el Store habla con Turso por HTTP: en el binario ese HTTP es `ureq` y es sincrono, pero en el Worker el unico cliente es la Fetch API, que es asincrona. El `Store` del Worker tiene la costura lista (`ClienteFetch::post_async`), pero las operaciones que tocan Turso desde el Worker necesitan que el dominio sea asincrono (un cambio en `core/src/domain/`, de otra etapa). Mientras tanto, el Worker sirve el canon y el protocolo, y la organizacion puede exponer el Core desde una maquina del tailnet con `tailscale serve` (la forma (b) de D7), donde el binario nativo habla el mismo MCP por HTTP.

## Fase 1 — Auditoria

### 1.1 El inventario

| Componente | Ubicacion | Responsabilidad real | Estado | Lo consume | Fuente de verdad | Destino |
|---|---|---|---|---|---|---|
| El modelo de datos | `core/src/schema/ddl.sql` | `entities`, `catalog`, `accounts`, `events` | Implementado; las invariantes fuertes son de aplicacion (`ddl.sql:74-78`) | El tool `docs` | El DDL | **Core** (se queda) |
| La logica de los tickets | `harness/tools/docs/src/{tickets,ticket_store}.rs` | Maquina de estados, permisos, politica, plegado del log, take atomico | Implementado y verificado | El CLI `docs`, el OAS | `task.md` + `core/docs/TICKETS.md` | **Core** |
| El RAG (documentos, busqueda) | `harness/tools/docs/src/main.rs`, `tools/embed` | La ingesta, la version y la consulta | Implementado (SQLite local o Turso) | Los agentes | El tool `docs` | **Core** (servicio de conocimiento) |
| La traza de peticiones | `harness/tools/docs/src/requests.rs` | Que se pide y con que frecuencia | Implementado | El router | El store | **Core** |
| El roster (personas, proyectos, equipos) | `harness/tools/docs/src/ticket_store.rs` | La identidad de la organizacion | Implementado | Los agentes | El store | **Core** |
| Las politicas y garantias | `tickets.rs` + `core/docs/` | Las reglas que el Core aplica | Documentadas, implementadas a medias | Todos | `task.md` | **Core** |
| El contenido canonico | `harness/skills/*`, `harness/common/instructions/*` | Los estandares, el contrato de los tickets, la politica de aprobacion, el protocolo de memoria | Implementado como archivos; **duplicado en tres lugares** | Los agentes | Disperso | **Core** (servido) + copia en el harness |
| El estandar operativo del OAS | `agents/oas/instructions/oas.md` | Como opera el OAS | Implementado | El OAS | Duplicado con la skill `ticket` | **OAS** (criterio) + **Core** (las reglas) |
| El Entry del CAG | `agents/cag/instructions/entry.md` | El punto de entrada permanente del CAG | Implementado | El CAG | — | **CAG** (se queda) |
| Los seis playbooks | `skills/{bug-fix,feature,refactor,infra,migracion,investigacion}` | Los procedimientos por tipo de trabajo | Implementados | El CAG | — | **CAG** (se queda) |
| Las skills de capacidad | El resto de `harness/skills/` | Las capacidades del CAG | Implementadas | El CAG | — | **CAG**, con jerarquia |
| El manifiesto | `harness/manifest.toml` | El registro de contenido por rol y runtime | Implementado | El installer | — | **Harness** |
| El installer | `harness/installer/` | Escribe el prompt, copia las skills, baja los binarios, instala la memoria | Implementado, **solo Pi** (`agent.rs:14-17`) | La persona | — | **Harness**, un adapter por runtime |
| Las clases | `manifest.toml` `[[classes]]` | El catalogo de modelos del harness | Implementado | `delegate.sh` | El manifiesto | **Harness** |
| Los scripts | `harness/scripts/` | Delegar, el bucle del gate, los dos jueces ciegos | Implementados, **atados a Pi** (`delegate.sh:320`) | El CAG | — | **CAG**, con el comando del adapter |
| Las tools auxiliares | `tools/{check_style,check_skill,visual}` | El verificador de estilo, el de skills, lo visual | Implementadas | Los hooks, el agente | — | **Harness** |
| El CLI principal | `src/` | La administracion de la maquina: org, bootstrap, install, update, check, doctor | Implementado, **sin logica de dominio** | La persona | — | **CLI** (se queda, e invoca el Core) |
| El componente `core` | `src/main.rs:83-88` | Declarado como componente | **No implementado** (`install_path: None`; `src/main.rs:272` avisa "aun no es instalable") | — | — | **Core** (hay que hacerlo) |
| La configuracion de instancia | `core/src/config.yaml` | La configuracion de una organizacion | Plantilla; **nadie la lee** | — | — | **Core**, con lector y validador |
| `agent.steering` | `core/src/config.yaml:41` | El repositorio con las instrucciones fijas del agente | **Nadie lo escribe ni lo lee** (`agent.rs:28` lo tiene hardcodeado) | — | — | **Harness** (lo consume) + **Core** (lo define) |
| La memoria (Engram) | `harness/installer/src/agent.rs:45-485` | El daemon local de memoria | Implementado, **atado a Pi** | Pi | — | **Harness** (el cliente) + **Core** (el protocolo) |
| La memoria (Tether) | Solo `core/docs/stack-selection.md:113-138` | La memoria de contexto por repositorio, sincronizada a Turso | **No implementado**: nada en el repo | — | — | Decision (D4) |
| La infra de Cloud | — | Workers, Turso, R2 | **No desplegada**: sin Terraform, sin Wrangler, sin llamadas a la API | — | — | **Core** (una instancia por organizacion) |
| El host | `rig/`, `files/` | El entorno de trabajo y la infra de la maquina | Implementado | La persona | — | **Se queda**: no es del Core ni del harness |

### 1.2 Los hallazgos que mandan

1. **El Core no tiene codigo.** `core/` es documentacion, una plantilla de
   configuracion y un DDL. La logica que le corresponde vive en
   `harness/tools/docs`, y `prim install core` responde "aun no es instalable"
   (`src/main.rs:272`).
2. **El OAS nunca se instala.** El rol esta declarado en el manifiesto y el
   instalador lo salta: "el adapter de zeroclaw todavia no existe"
   (`agent.rs:436`). El agente que gestiona los tickets no llega a ningun lado.
3. **No hay superficie MCP**, pero `core/docs/TICKETS.md:19` afirma que los
   tickets se acceden solo por MCP y que "no hay otra puerta".
4. **No hay nada desplegado.** Workers, Turso y R2 existen en la
   documentacion y en la plantilla. `config.yaml` no lo lee ningun ejecutable.
5. **`agent.steering` no lo escribe ni lo lee nadie.** El instalador tiene el
   repositorio hardcodeado (`agent.rs:28`).
6. **Dos memorias documentadas y una implementada.** Tether solo existe en
   `core/docs/stack-selection.md`; Engram existe, pero como servicio de Pi.
7. **Las reglas de prim estan en tres lugares**: la skill `ticket`,
   `core/docs/TICKETS.md` y el bloque permanente del OAS. El guard de
   desincronizacion vigila los dos primeros, no el tercero.
8. **El CLI `prim` es el orquestador de la maquina, no el dominio.** Una
   "organizacion" en el codigo es una carpeta en `~/work` con un par de llaves
   SSH (`src/org.rs:3-12`), no la estructura corporativa que describe
   `core/docs/GOVERNANCE.md`.
9. **No hay jerarquia de skills posible**: el installer borra la carpeta de la
   skill antes de copiarla (`installer/src/main.rs:271-276`).
10. **El DDL no garantiza lo que parece.** La partida doble, el append-only y la
    integridad de `void_of` son de la aplicacion (`ddl.sql:74-78`).

### 1.3 Contradicciones que necesitan una decision humana

| # | Contradiccion | Como se resuelve |
|---|---|---|
| C1 | `TICKETS.md` dice "solo por MCP"; el codigo es un CLI que confía en los flags | La migracion define la interfaz real y el documento se corrige |
| C2 | `FABRIC.md` define el Core como el centro de datos; el codigo lo corre una tool del harness | La logica pasa al Core y el documento se actualiza |
| C3 | `stack-selection.md` elige ZeroClaw y Tether; el instalador instala Pi y Engram | D4 (la memoria) y D6 (el adapter del OAS) |
| C4 | `README.md` dice que `config.yaml` es el punto de entrada; nadie lo lee | El Core lo lee y lo valida, o se declara que la configuracion vive en otro lado |
| C5 | `prim install core` dice que no es instalable, pero el Core es el corazon del diseno | El Core pasa a ser un componente instalable (una etapa propia) |
| C6 | `GOVERNANCE.md` describe una organizacion como estructura corporativa; el codigo la maneja como carpeta local | Se define que es "organizacion" en el Core y se realinea el CLI |

## Fase 2 — Diseno

### 2.1 La arquitectura objetivo

```
┌───────────────────────────────────────────────────────────────┐
│ PRIM CORE  (una instancia por organizacion)                   │
│  la logica de dominio, las reglas, los contratos, los datos,   │
│  los permisos, la auditoria, el acceso a Turso y R2           │
│  - el codigo del dominio (nuevo)                              │
│  - el DDL y sus invariantes                                    │
│  - el contenido canonico (los estandares, las plantillas)     │
└───────────┬──────────────────────────┬────────────────────────┘
            │                          │
   ┌────────▼────────┐        ┌────────▼───────────────────────┐
   │ CLI (`prim`)     │        │ MCP + HTTP (la instancia)      │
   │ la administracion│        │ tools, resources, prompts      │
   └────────┬────────┘        └────────┬───────────────────────┘
            │                          │
            └──────────┬───────────────┘
                       │
        ┌──────────────▼───────────────┐
        │ HARNESS (por runtime)         │
        │ el manifest, las instrucciones│
        │ minimas, las skills, los      │
        │ adapters, el installer        │
        └──────────────┬───────────────┘
                       │
        ┌──────────────▼───────────────┐
        │ AGENTES                       │
        │ OAS: criterio y conversacion  │
        │ CAG: Entry -> Playbooks ->    │
        │       Skills                  │
        └──────────────────────────────┘
```

Las reglas que lo sostienen:

1. **Una sola logica.** El dominio vive en el Core. El CLI, el MCP y el HTTP
   lo invocan; ninguno lo reimplementa.
2. **El Core aplica, el agente pide.** Permisos, validaciones y transiciones se
   resuelven en el backend. Un agente que se porta mal no puede abrir un
   ticket que no le corresponde.
3. **El Core no depende del agente.** Ni del runtime, ni del protocolo, ni de
   la memoria. Y se puede usar sin un LLM.
4. **Una instancia por organizacion.** Cada una en sus cuentas (Workers, Turso,
   R2). No hay un Core compartido que centralice datos de varias
   organizaciones.
5. **La memoria no es la fuente de verdad.** Es contexto y learning. Las
   reglas se leen del Core, siempre vigentes.

### 2.2 La estructura de carpetas

```
prim/
├── core/                       # PRIM CORE
│   ├── docs/                   # la especificacion (CONCEPT, FABRIC, GOVERNANCE,
│   │                           #   TICKETS, stack-selection, BOOTSTRAP)
│   ├── schema/ddl.sql          # el DDL canonico
│   ├── domain/                 # NUEVO: la logica de dominio
│   │   ├── tickets/             #   la maquina de estados, las transiciones, los roles
│   │   ├── policy/             #   la politica de aprobacion, el riesgo, los permisos
│   │   ├── people/             #   el roster, la identidad, la pertenencia
│   │   ├── knowledge/           #   los documentos, la busqueda, la ingesta
│   │   ├── memory/             #   el acceso a la memoria (el protocolo, no el daemon)
│   │   └── audit/              #   la trazabilidad
│   ├── content/                # NUEVO: el contenido canonico (los estandares,
│   │                           #   las plantillas, la politica, el protocolo de memoria)
│   ├── api/                    # NUEVO: la superficie MCP y HTTP (las interfaces)
│   └── deploy/                 # NUEVO: lo que despliega la instancia (wrangler, etc.)
├── src/                        # el CLI principal (`prim`): la administracion
├── harness/                    # el harness
│   ├── manifest.toml           #   el registro de contenido, por rol y por runtime
│   ├── instructions/           #   las instrucciones minimas, por rol
│   ├── skills/                 #   las skills oficiales y las de cada agente
│   ├── adapters/               #   NUEVO: un adapter por runtime (pi, zeroclaw, ...)
│   ├── tools/                  #   las tools auxiliares (check_style, check_skill, visual)
│   └── scripts/                #   delegar, el bucle del gate, los jueces
├── rig/, files/                # el host: sin cambios
└── core/, src/, harness/       # (el resto, sin cambios)
```

### 2.3 Los limites entre Core, Harness y CLI

| Puede vivir en... | Que va ahi |
|---|---|
| **El Core** | La logica de dominio, las politicas, los contratos, las validaciones, el ticketing, la memoria (el protocolo), la auditoria, el acceso a Turso y R2, el contenido canonico |
| **El harness** | El manifiesto, las instrucciones minimas de cada agente, las skills (oficiales y de cada agente), los adapters, las tools auxiliares, el installer, la configuracion del cliente de memoria |
| **El CLI** | La administracion de la maquina (organizaciones, secretos, instalacion, diagnostico) y las operaciones que invoca el Core |
| **El agente** | El razonamiento, la conversacion, la orquestacion y el criterio |

Regla de prueba: **si una regla se puede cumplir sin el agente, es del Core.**
Y: **si algo cambia segun el runtime, es del harness.**

### 2.4 Los flujos

**OAS y el Core** (el ejemplo del grilling):

1. OAS ve que hay que definir un ticket.
2. Consulta al Core la definicion de un buen ticket, su plantilla y el metodo de
   la entrevista (`resources` del Core).
3. OAS conduce la entrevista: decide que preguntar y cuando.
4. OAS usa las validaciones del Core (`tools` de validacion) sobre lo que
   escribio.
5. OAS crea el borrador (`tool` de apertura, con la sesion: el Core aplica los
   permisos, los estados y la persistencia).
6. El Core devuelve el ticket con su version y su huella.

El Core no conduce la conversacion ni decide que preguntar: eso es del OAS.

**Todo el OAS se sirve por el MCP, incluido el metodo de la entrevista.**
El Core publica las skills del OAS (`ticket`, `research`, `ingest`, `grilling`)
con la extension oficial *Skills over MCP*: `skills/list`, `skills/get` y el
contenido por `resources/read` sobre URIs `skill://<nombre>/SKILL.md`, con el
manifiesto completo de cada archivo (uri, digest sha256 y tamano).
Un cliente MCP cualquiera (Pi, ZeroClaw, Muse, Grok) recibe asi el metodo del
OAS, sin tener las skills instaladas.
El OAS conserva el **criterio** (que preguntar, cuando y por que) y el Core
conserva las **reglas** (que es un ticket valido, quien aprueba, que
transiciones existen) y los **procedimientos** (la entrevista, la
investigacion, la ingesta).
El `grilling` que el Core sirve es la implementacion del metodo de Matt
Pocock (el arbol de decisiones, la frontera, las rondas numeradas y la
respuesta recomendada), con su atribucion, y no el archivo del marketplace.

**CAG y el Core**:

1. El CAG recibe un ticket `READY` (por el canal que corresponda).
2. El Entry clasifica el trabajo y carga el playbook.
3. El playbook usa las capacidades del Core cuando las necesita (el RAG, el
   registro, la trazabilidad), siempre por la interfaz.
4. El CAG **no** modifica el contrato: si necesita un cambio, lo pide (al
   OAS, por el ticket).
5. El Core aplica los permisos en cada operacion.

### 2.5 Las interfaces

Una sola logica, tres puertas.

| Interfaz | Para quien | Que expone |
|---|---|---|
| **CLI** (`prim`, y los comandos del dominio) | Personas, scripts, agentes con terminal | Las operaciones del Core, y la administracion |
| **MCP** | Los agentes | Pocas operaciones bien disenadas: `ticket.open`, `ticket.validate`, `ticket.transition`, `ticket.comment`, `ticket.search`, `knowledge.query`, `people.resolve`. Los recursos: los estandares, la plantilla, la politica. Los prompts: la entrevista |
| **HTTP** | Las integraciones existentes (Discord, el Worker, los scripts) | Las mismas operaciones, con la misma autorizacion |

Reglas de diseno:

- **Pocas operaciones, bien disenadas.** No decenas de tools: un nucleo de
  operaciones de ticket, de conocimiento y de personas, con la carga progresiva
  por recurso y por skill.
- **La autorizacion en el backend.** El Core decide, no el prompt. La sesion
  (Discord, el IdP, la CLI local) es la que porta la identidad.
- **Nada opcional es obligatorio.** El nucleo del protocolo es la base; las
  extensions (skills, tasks, apps) se negocian.
- **Cada interfaz invoca los mismos servicios.** Una operacion de dominio es
  una funcion; las tres interfaces la llaman.

### 2.6 La configuracion por organizacion

Cinco niveles, con un orden explicito:

| Nivel | Donde | Que define |
|---|---|---|
| Universal de prim | El Core (versionado con el Core) | Las reglas que no dependen de nadie: la maquina de estados, la politica de aprobacion, las garantias |
| De la organizacion | `config.yaml` de la organizacion (en su repo o en su config) | Sus roles, sus equipos, sus proyectos, sus PO, su calendario, sus canales |
| Del proyecto | El repo del proyecto | Sus convenciones, su contexto |
| Del agente | El harness (por runtime) | Las instrucciones minimas y el adapter |
| Del usuario | Su entorno | Sus preferencias, sus skills personales |

Reglas:

- **Las reglas universales no dependen de la configuracion de nadie.** Un
  archivo de organizacion puede **endurecer** el estandar (mas aprobaciones,
  mas restricciones), nunca aflojarlo. El validador del Core rechaza lo que
  contradiga una garantia, y dice cual.
- **Se reaprovecha `agent.steering`**: es el mecanismo que ya existe para las
  instrucciones fijas del agente, y hoy no lo escribe ni lee nadie. Lo define
  el Core, lo consume el adapter del harness.
- **`config.yaml` pasa a leerse.** Hoy es una plantilla muda: el Core lo lee,
  lo valida y lo usa. `prim config` lo muestra y lo explica.

### 2.7 El modelo de memoria

Tres conceptos, con tres destinos:

| Que | Donde | Ambito |
|---|---|---|
| El conocimiento canonico (las reglas, los contratos, las plantillas, los procedimientos) | **El Core** | El de la organizacion |
| El contexto de OAS (la informacion individual, las preferencias, el historial de trabajo) | La memoria | El de OAS |
| La memoria de CAG (las decisiones, las convenciones, los errores, la continuidad por repositorio) | La memoria | El de CAG, por repositorio |

- **El Core nunca lee de la memoria para responder una politica.** La memoria
  es una optimizacion (evita consultas repetidas), no la fuente.
- **Un agente nuevo consulta el Core y obtiene la informacion vigente**, sin
  depender de la memoria de otro agente.
- **Engram hoy** es un daemon local atado a Pi. **Tether** solo existe
  documentado, con un MCP sobre stdio y una replica en Turso (que calza con
  "sin servicios persistentes"). La decision es D4.

### 2.8 La estrategia de compatibilidad

Regla: **no se elimina ni se sustituye un componente porque cambie de
lugar.** Cada cambio declara que hacia, como se conserva y como se garantiza
la continuidad.

| Hoy | Como se preserva |
|---|---|
| `prim` (el CLI) | Sigue siendo el CLI principal, con los mismos comandos. Las operaciones del dominio se le agregan como llamadas al Core |
| `docs` (el binario) | Se conserva como cliente del Core mientras el Core no este desplegado; su logica pasa al Core. El asset del release no cambia de nombre en esta primera etapa |
| El installer y el manifiesto | Se conservan. El manifiesto suma el contenido por rol (hoy por runtime) y el installer suma un adapter por runtime |
| Los hooks y el gate | Se conservan tal cual. `prim check` sigue siendo la puerta |
| Las skills existentes | Se conservan. El installer deja de borrar para poder resolver por nivel |
| Los adapters | `pi` se conserva; `zeroclaw` se agrega (es el que falta) |
| La memoria | Se conserva el mecanismo (Engram) y se le agrega el ambito por agente; Tether se decide (D4) |
| Los binarios publicados | Los nombres no cambian en la primera etapa: `prim`, `harness-install`, `visual`, `docs`, `embed`, `check_style` |

### 2.9 El plan de migracion por etapas

| Etapa | Que | Riesgo | Aceptacion |
|---|---|---|---|
| M0 | **La decision de forma**: el idioma y el lugar del Core (D1, D2) | Bajo | La decision escrita y el esqueleto del proyecto nuevo |
| M1 | **El Core, esqueleto**: el crate o paquete del dominio, con el DDL y la maquina de estados movidos desde el harness, **sin cambiar el comportamiento**. El CLI `docs` pasa a ser un cliente de la libreria | Medio | Los tests del dominio en verde; la salida del CLI identica; el gate pasa |
| M2 | **La primera instancia**: el despliegue de una organizacion (Workers + Turso + R2) con la interfaz HTTP, y `prim config` que configura y valida | Alto | Una organizacion real con su instancia; `config.yaml` leido y validado |
| M3 | **La interfaz MCP**: las mismas operaciones, servidas por MCP, con elicitation para las aprobaciones | Medio | El Inspector ve las operaciones; un test de paridad demuestra que CLI, HTTP y MCP dan lo mismo |
| M4 | **El contenido canonico**: los estandares, el contrato de los tickets, la politica y el protocolo de memoria pasan al Core, que los sirve. Se borra la duplicacion | Medio | El bloque permanente del OAS baja; un guard verifica que no queden dos fuentes |
| M5 | **La jerarquia**: el contenido por rol en el manifiesto, las skills por nivel, la configuracion por organizacion con su validador | Medio | Los tests de precedencia y de validacion; el installer resuelve por nivel |
| M6 | **El adapter de ZeroClaw**: el OAS se instala de verdad, con sus instrucciones, sus skills y su memoria | Alto | El OAS instalado, con su prompt minimo, usando el Core |
| M7 | **El cierre**: la documentacion de la arquitectura tal como quedo, la deprecacion de lo viejo y las notas de migracion | Bajo | La documentacion coincide con el codigo; el gate pasa |

El orden tiene una logica: **primero la logica (M1), despues la instancia
(M2), despues las interfaces (M3), despues el contenido (M4) y la jerarquia
(M5), y al final los adapters (M6)**. El adapter del OAS es lo mas valioso
(por fin se instala) y lo mas arriesgado (toca el prompt y la memoria), asi
que va cuando lo demas ya esta.

### 2.10 El mapa explicito: donde termina cada componente

| Componente | Termina en | Como |
|---|---|---|
| `harness/tools/docs/src/tickets.rs` | **El Core** (`core/domain/tickets/`) | Se mueve; la maquina de estados no cambia |
| `harness/tools/docs/src/ticket_store.rs` | **El Core** (`core/domain/`) | Se mueve; el DDL y el plegado, igual |
| `harness/tools/docs/src/requests.rs` | **El Core** (`core/domain/knowledge/`) | Se mueve |
| `harness/tools/docs/src/main.rs` (la parte de tickets) | **El CLI** (`prim`) | Se convierte en cliente del Core |
| `harness/tools/docs` (documentos, RAG) | **El Core** (`core/domain/knowledge/`) | Se mueve; el embedding y la consulta, igual |
| `harness/tools/embed` | **El Core** | Se mueve como servicio |
| `harness/tools/{check_style,check_skill,visual}` | **El harness** | Se quedan |
| `harness/skills/ticket/` | **El Core** (contenido) + copia en el harness | El Core lo sirve; el harness copia la version |
| `harness/skills/{odd,bug-fix,feature,refactor,infra,migracion,investigacion}` | **El harness** | Se quedan; el CAG los carga |
| El resto de `harness/skills/` | **El harness** | Se quedan, con jerarquia |
| `harness/common/instructions/` | **El Core** (las reglas) + **el harness** (el minimo por runtime) | Se parte segun la regla de 2.3 |
| `harness/agents/cag/instructions/entry.md` | **El harness** | Se queda, y apunta al Core para lo canonico |
| `harness/agents/oas/instructions/oas.md` | **El harness** | Se achica: las reglas pasan al Core |
| `harness/manifest.toml` | **El harness** | El contenido se declara por rol |
| `harness/installer/` | **El harness** | Un adapter por runtime |
| `harness/scripts/` | **El harness** | El comando del hijo, por adapter |
| `src/` (el CLI `prim`) | **El CLI** | Se queda; suma las operaciones del Core |
| `core/src/schema/ddl.sql` | **El Core** | Se queda |
| `core/src/config.yaml` | **El Core** | Pasa a leerse y validarse |
| `core/docs/` | **El Core** | Se corrige lo que contradice el codigo |
| `rig/`, `files/` | **El host** | Sin cambios |

### 2.12 El canon de prim y la capa de la empresa

Dos capas, con una regla clara decedence: **el canon es el piso, la capa de
la empresa es la extension**.

**El canon de prim** (lo que el Core publica por el MCP, sin excepciones):

| Que | Como se sirve |
|---|---|
| El formato del ticket y su plantilla | `standard://ticket`, `template://ticket` |
| La definicion de una investigacion y de un ticket | `standard://ticket`, `standard://investigation` |
| La maquina de estados, los estados, las transiciones y quien puede que | `policy://tickets` (de las constantes del codigo) |
| Las preguntas para definir bien un requerimiento, con el metodo de la entrevista | La skill `grilling` (por la extension de skills) y el prompt `interview` |
| Los procedimientos: investigar, ingerir, gestionar un ticket | Las skills `research`, `ingest`, `ticket` |
| El tema visual por defecto | `theme://default` |

**La capa de la empresa** (lo que cada empresa cambia, facil y sin tocar el
canon): vive en su configuracion, no en el codigo.

| Que | Donde |
|---|---|
| Los roles, los equipos, los proyectos, el PO, los canales | El archivo de configuracion de la organizacion |
| **Los estilos y los colores** | El tema de la empresa, en su configuracion |
| Sus propias skills y sus propias preguntas | Su repositorio o su configuracion, servidas como skills propias del Core |
| Las reglas del equipo y del proyecto | El repositorio del proyecto |

**El tema se resuelve en tres pasos**, y el del medio es nuevo:

1. `<proyecto>/.harness/theme.yaml`: el override del proyecto. Gana.
2. El tema de la empresa, que el Core sirve (`theme://company`).
3. El tema por defecto de prim (`theme://default`).

Hoy el orden es proyecto y default (`harness/tools/visual/src/lib.rs:85-90`): el
paso 2 mete a la empresa en el medio, sin tocar el formato del archivo.

**La regla de precedencia, en una frase**: el canon fija el minimo (los estados,
los permisos, el formato); la empresa puede endurecerlo o extenderlo (mas
aprobaciones, mas preguntas, su estilo), nunca aflojarlo.

### 2.11 El alta de una organizacion (el flujo que pidio el dueno)

| # | Quien | Que pasa |
|---|---|---|
| 1 | La persona | Crea la empresa y su correo electronico |
| 2 | La persona, y prim en lo que se pueda | Con ese correo: el servidor de Discord, la cuenta de Cloudflare, la de Tailscale y la de Turso. El instalador automatiza lo automatizable |
| 3 | La persona | En un PC o un VPS: el comando `curl` que instala prim |
| 4 | Prim, y la persona | Crea el `.env.local`, editable en nano, vim o helix, con todas las variables que prim necesita: los tokens, los usuarios, las cuentas |
| 5 | Prim | Crea la infraestructura y los servicios en Cloudflare, protegidos por Tailscale, y devuelve los datos para conectar el MCP con prim |

**Lo que ya existe y se reusa** (sin inventar mecanismos):

- `prim org new <org>` ya crea el directorio `~/work/<org>`, el `.env.local` con
  permisos 0600, el par de llaves SSH por organizacion y el `includeIf` de git
  (`src/org.rs:88-105,234-246`). O sea: **el paso 4 ya esta escrito**. Lo que
  falta es que la lista de variables la genere el Core y que el instalador la
  abra en el editor.
- `prim org secret` ya escribe secretos sin pasarlos por argv ni por receipts
  (`src/org.rs:126`, `src/files.rs:134`).
- Los receipts ya garantizan el ciclo de vida reversible (`src/lifecycle.rs:35`).
- `prim install core` ya esta declarado como componente, con `install_path: None`
  (`src/main.rs:83-88`): **ahi va el instalador del Core** (M2).
- La proteccion de la maquina con Tailscale ya existe en el host (`rig/vps/`,
  `rig/nix/`).

**Lo que hay que construir** (todo en M2, salvo lo marcado):

1. El instalador del Core: el Worker, la base de Turso, el bucket de R2, el
   servidor de Discord con sus canales, el tailnet y el endpoint del MCP.
2. La lista de variables del `.env.local`, **generada por el Core** (no escrita a
   mano en el repo) y explicada linea por linea.
3. `prim config edit`: abrir el archivo en el editor que la persona prefiera.
4. La devolucion de los datos de conexion del MCP: la URL, el transporte y el
   token, listos para pegar en el cliente.

**Sobre el CAG**: sus capacidades (los playbooks y las skills) se instalan como
skills en el runtime, por el harness. Lo demas (los tickets, el conocimiento, el
roster) llega por MCP. A que agentes se les da soporte se decide por demanda,
no por anticipado.

**Que se puede automatizar y que no** (verificado contra la documentacion
oficial de cada proveedor):

| Componente | Lo que `prim install` automatiza | Lo que aporta la persona |
|---|---|---|
| **Discord** | Los canales, los roles, los permisos y los webhooks (`POST /guilds/{id}/channels`, `/roles`) | **Crear el servidor**: el endpoint `POST /guilds` fue dado de baja el 28 de julio de 2025. Y autorizar al bot con su enlace OAuth |
| **Cloudflare** | El despliegue del Worker (`wrangler deploy`), el bucket de R2, las rutas DNS, las politicas de Access | Crear la cuenta, verificar el correo y sacar el primer API Token (siempre hace falta la UI) |
| **Tailscale** | Los sub-tailnets, las auth keys y el registro de los nodos (con un OAuth client) | Crear la cuenta con su IdP y generar el OAuth client en el panel |
| **Turso** | Las bases (`turso db create`) y los tokens (de escritura o de solo lectura) | El registro y el Platform API Token (`turso auth api-tokens mint`) |
| **MCP** | El transporte, las cabeceras y el `.env.local` | Pegar el endpoint y el token en el cliente MCP |

O sea: **el paso 2 se automatiza a partir del momento en que la persona creo
las cuentas** (y el servidor de Discord). El instalador no puede crear cuentas
de terceros: eso exige la verificacion de identidad del proveedor.

**La proteccion, con precision** (importa, porque el paso 5 dice "protegido por
Tailscale"):

- **Un Worker es una URL publica.** Tailscale no puede ponerla detras: protege
  la red de las maquinas, y expone servicios locales con `tailscale serve`
  (solo del tailnet) o con `funnel` (publicos).
- **El Core se protege con Cloudflare Access**: una politica de *Service Auth*
  para las maquinas (los headers `CF-Access-Client-Id` y
  `CF-Access-Client-Secret`, que van en el `.env.local`) y una politica *Allow*
  para las personas, con el IdP de la organizacion: **Discord** (el conector
  OIDC generico contra el descubrimiento de Discord; el paso a paso esta en
  `core/deploy/README.md`).
- **Tailscale** queda para la red privada de la organizacion: los nodos, las
  ACLs y el acceso del hardware.
- Y un detalle que hay que no olvidar: la ruta `*.workers.dev` puede **esquivar**
  la politica de Access. Se desactiva (`workers_dev = false`) y el Worker se
  expone solo por un dominio propio protegido.

**Los datos que devuelve el paso 5** (para conectar el MCP): la URL del
endpoint, el transporte (`streamable-http`), las cabeceras de autenticacion
(el service token de Access) y el alcance de las operaciones. El SDK oficial de
MCP corre sobre la Fetch API de los Workers, asi que el Core se sirve ahi sin
runtime extra.


## Fase 3 — Decisiones, riesgos y alternativas

### 3.1 Las decisiones que cambian el resultado

**D1. El idioma y el lugar del Core.**
- (a) **Rust, con el mismo codigo para el Worker (wasm)**. Una sola
  implementacion, los tests del dominio en `cargo test` (el gate ya los corre),
  y el CLI lo puede invocar en proceso. El costo: el toolchain de wasm y una
  capa de storage (el nativo habla libSQL, el Worker habla la API HTTP de
  Turso).
- (b) **TypeScript en el Worker**, que es donde vive. Sin toolchain de wasm y
  con la API de Cloudflare de primera. El costo: el gate necesita un runner de
  JS, y el CLI pasa a hablar HTTP con el Core (no lo puede invocar en proceso).
- (c) **Rust como servicio local** en la maquina de la organizacion. El
  costo: un proceso persistente mas, contra el axioma de no introducir
  servicios.
- *Recomendacion*: **(a)**, por el gate y por la unidad de la logica. La
  capa de storage es inevitable en cualquier caso.

**D2. Donde vive el codigo del Core: `core/` o `harness/core/`.**
- (a) **`core/`**, con el DDL y los documentos al lado. Es lo que el dueno
  nombro ("Prim Core") y lo que hace legible el repo. Mueve codigo dentro del
  arbol de prim.
- (b) **`harness/core/`**, sin mover nada de lugar. Respeta al pie de la letra
  el alcance ("el harness dentro de Prim") pero deja el Core con un nombre que
  no lo dice y separado de su propia especificacion.
- *Recomendacion*: **(a)**, y que el alcance de "el harness dentro de Prim" se
  lea como "no reestructurar prim alrededor del harness" (que es lo que dice
  el enunciado).

**D3. Que hace el Core en su primera version.**
- (a) **Solo los tickets y la identidad** (el roster, la maquina de estados,
  los permisos, la politica). Es el nucleo que el flujo de `task.md` necesita y
  es donde esta la logica que hoy esta en el lugar equivocado.
- (b) **Los tickets mas el RAG y la traza**: el Core completo de una vez, con
  mas superficie y mas riesgo.
- *Recomendacion*: **(a)** primero, con (b) como etapa siguiente.

**D4. La memoria: Tether, Engram, o los dos.**
- (a) **Tether** (el MCP sobre stdio con la replica en Turso): lo que ya
  eligio `stack-selection.md`, y encaja con "sin servicios persistentes".
  Contra: no existe nada de el en el repo.
- (b) **Engram** (el daemon local que ya se instala): existe y anda, pero es
  un servicio persistente local y esta atado a Pi.
- (c) **Los dos**, con roles distintos: Tether para la memoria de CAG por
  repositorio, Engram para la memoria contextual de OAS.
- *Recomendacion*: **(c)**, que es lo que la documentacion ya describe, pero
  decidiendo **que se implementa primero** (Tether es lo que el Core necesita
  para la memoria por proyecto; Engram ya esta instalado y alcanza para
  mientras).

**D5. El nombre de la interfaz de linea de comandos del dominio.**
- (a) **El CLI principal `prim`** gana los comandos del dominio (`prim ticket
  ...`), y `docs` queda como cliente transitorio hasta que el Core este
  desplegado.
- (b) **`docs` se conserva como nombre** y `prim` lo invoca.
- *Recomendacion*: **(a)**, con (b) como puente: el asset del release no
  cambia de nombre en la primera etapa (compatibilidad, S32).

**D6. Donde vive la regla de "el OAS es el unico que crea contratos".**
- (a) **En el Core**, como permiso del backend: solo la sesion del OAS puede
  abrir o cambiar un contrato.
- (b) **En las instrucciones del OAS y del CAG**, como convencion.
- *Recomendacion*: **(a)**, que es lo que pide el enunciado ("aplicar
  autorizacion en el backend") y lo que ya senalo el verificador.

**D8. El runtime del OAS: nada de ZeroClaw.**
El dueno dejo ZeroClaw (mantenimiento demaisado) y va por un runtime que hable
MCP (Muse o Grok). Como el canon llega por MCP, ese runtime **no necesita el
installer del harness**: se conecta al Core y recibe el metodo (las skills)
por la extension. El adapter, entonces, es la conexion (la URL, el token y la
instruccion minima), no una instalacion. El harness queda para el CAG.

**D9. Todo el codigo del MCP en Rust.**
Queda confirmado D1(a): el servidor MCP del Core es Rust en las dos formas (el
binario local y el modulo wasm del Worker). En el Worker, el codigo del
protocolo y del dominio va en Rust (wasm) y el adaptador de la plataforma
(la Fetch API) es una envoltura minima del runtime. **El riesgo a verificar**:
el `Store` del Core habla con Turso por HTTP y con SQLite de forma nativa; en
un Worker solo hay la via HTTP, y el cliente HTTP tiene que compilar a wasm.

**D10. La memoria: servicio del Core, en Rust, por MCP, sobre Turso.**
Verificado (2026-12-17) contra la documentacion oficial:

- **Engram** (el motor actual): MCP sobre stdio, HTTP local y CLI. SQLite con
  FTS5 (BM25), **sin embeddings**. El ambito es por proyecto, **sin aislar
  por agente**. **No puede apuntar a Turso**: solo un archivo local (o Git
  Sync, o Engram Cloud). En modo MCP es un subproceso efimero; en modo HTTP,
  un daemon permanente. Se descarta: no sirve como memoria compartida.
- **Tether**: MCP sobre stdio (`remember`, `recall`, `link`, `forget`), SQLite
  local con permisos 0600 y **replica embebida de libSQL** hacia Turso
  (las escrituras van al primario; las lecturas, del archivo local con sync
  cada 30 s). Ambito por proyecto (`proj:<nombre>`), **sin ambito por
  agente**. Es un paquete de Python. Valida la forma, no la dependencia.
- **Turso**: FTS nativo (Tantivy: `USING fts`, `fts_match()`, `fts_score()`)
  en la nube y FTS5 estandar en el motor embebido; **tipos de vectores
  nativos** (`vector32`, `vector64`) con `libsql_vector_idx`, pero Turso **no
  genera los embeddings** (se traen de afuera); la replica embebida escribe
  siempre en el primario (las escrituras offline no se concilian solas);
  `turso db create`, tokens con `--read-only` y permisos por tabla, y
  branching de bases.

Consecuencia: **la memoria se implementa en el Core, en Rust, sobre Turso**, con
tres ambitos que no se mezclan: el canon (en el binario), el contexto
compartido del proyecto (`scope = 'project'`) y lo privado de cada agente
(`scope = 'agent:<id>'`). El recall arranca con FTS (el nativo de Turso) y el
semantico (vectores nativos de Turso con los embeddings de afuera) es la capa
siguiente. El ambito lo deriva el Core de quien llama, como en los tickets.

**D11. El OAS va solo por MCP. El CAG corre en el VPS con sus skills y sus
tools. La memoria es un mix.**
El dueno lo aclaro el 2026-12-17 (corrigiendo una lectura anterior mia):

- **El OAS**: nada de skills instaladas ni de tools. Todo por MCP: el canon, las
  operaciones, su estandar operativo y la memoria compartida. El harness no lo
  instala: se le da la conexion.
- **El CAG**: si tiene skills y tools, y corre **en el VPS** (donde instalar no
  es problema). El harness sigue siendo suyo: el installer instala el canon (que
  viene del Core) y las skills del harness, mas las tools.
- **La memoria es un mix**: **Engram solo para el CAG** (local, en el VPS) y
  **Turso para el resumen y el contexto compartido** (el Core). Engram **no**
  sale del harness. El canon `memory` dice que el CAG usa Engram en su maquina y
  publica al Core lo que es compartido; el OAS solo tiene la del Core.
- El Core ademas sirve el canon como resource normal (`prim://canon/<nombre>`),
  para que un cliente que no habla la extension de skills lo lea igual.

**D7. Como se expone el Core y quien lo protege.**
- (a) **Un Worker, protegido por Cloudflare Access** (service token para las
  maquinas, IdP para las personas), con el tailnet de Tailscale para la red
  privada de la organizacion. Es la opcion que encaja con la arquitectura ya
  decidida (Workers, Turso, R2) y con el principio de cero servicios
  persistentes. El costo: un Worker es una URL publica, y por eso el
  `workers.dev` tiene que quedar desactivado.
- (b) **Un servicio en una maquina del tailnet**, expuesto con `tailscale serve`.
  La proteccion la da Tailscale de verdad, pero es un proceso persistente (contra
  el axioma) y la maquina tiene que estar encendida.
- *Recomendacion*: **(a)**, con (b) como la opcion para quien no quiera
  exponer nada publico.
- **El IdP es Discord** (L22): la persona entra con "Login with Discord" y
  no hay correo ni contrasena. La clave de identidad de la sesion del Core es
  el **ID de usuario de Discord**, no el correo. Access no tiene un IdP de
  Discord propio, asi que el IdP se declara con el conector **OIDC generico**
  contra el documento de descubrimiento de Discord
  (`https://discord.com/.well-known/openid-configuration`). La identidad
  llega al Worker en el JWT de Access (`Cf-Access-Jwt-Assertion`), en el claim
  `sub` del IdP; el paso a paso esta en `core/deploy/README.md`.


### 3.2 Los riesgos

| Riesgo | Donde | Como se contiene |
|---|---|---|
| El Core queda expuesto: un Worker es una URL publica | M2 | Access con service token, `workers_dev = false` y dominio propio. La exposicion se verifica en la Fase 5 |
| El alta depende de cuentas que solo crea la persona | M2 | El instalador pide solo lo que la API no puede hacer, y lo dice: servidor de Discord, el primer token de cada proveedor |
| El Core no se despliega y queda en el papel | M2 | Es la primera etapa con una organizacion real; el criterio de aceptacion es una instancia funcionando |
| La logica se parte en dos (el Core y el harness) | M1, M4 | El guard de desincronizacion pasa a cubrir el par (codigo, contenido del Core) |
| El prompt del agente crece | M4, M5 | Las instrucciones permanentes quedan en el minimo por rol; el resto se sirve |
| Se rompe el CLI o el gate | M1, M3 | La paridad (CLI, HTTP, MCP) es un test, y el gate corre en cada etapa |
| Se duplica la logica de nuevo, ahora en dos interfaces | M3 | Un test de paridad entre las tres interfaces |
| El OAS se instala y no funciona | M6 | Es la etapa de mayor riesgo: se hace al final, con el Core ya en pie |
| La memoria se rompe o se mezcla entre agentes | M5, M6 | Los ambitos por agente, con sus tests |

### 3.3 Lo que este documento no decide

El como exacto de cada etapa (los commits, los nombres, el orden interno) se
define al empezar cada una, con el codigo delante. Lo que este documento
decide es la arquitectura, el reparto y el orden.

**Fase 3 cumplida: esperando la aprobacion del dueno para empezar M0.**

- L2 (2026-12-17, user): el flujo del alta de una organizacion, que es el
  escenario donde el Core se ve funcionar: correo de la empresa, cuentas
  (Discord, Cloudflare, Tailscale, Turso), instalacion por `curl`, el
  `.env.local` editable, el despliegue de la infraestructura y la devolucion de
  los datos para conectar el MCP. Queda como la seccion 2.11 y es el criterio
  de aceptacion de M2.
- L3 (2026-12-17, user): "el CAG se instalara como skills, ya iremos viendo
  para que tipo de agentes daremos soporte; el resto es MCP". Queda anotado en
  2.11: las skills del CAG las instala el harness; las capacidades llegan por
  MCP.

## Fase 4 — El paso a paso

Las decisiones que quedan: **D1 Rust con el mismo codigo para el Worker (wasm)**,
**D2 el codigo del Core en `core/`**, **D3 la primera version cubre tickets e
identidad**, **D4 las dos memorias, Tether primero**, **D5 el CLI del dominio es
`prim`, con `docs` de puente**, **D6 la autoridad en el backend**, **D7 el Core
es un Worker protegido por Cloudflare Access, con Tailscale para la red**.

### M0. La forma (decision, no codigo)

- Crear el paquete del Core: `core/Cargo.toml` con un target de libreria
  (`core`), y los modulos `domain/{tickets,policy,people,knowledge,audit}`,
  `content/` y `api/`.
- Declarar el crate en el workspace (`Cargo.toml`).
- Sin logica movida todavia: el paquete nace con su esqueleto.
- **Aceptacion**: `cargo build -p prim-core` en verde; el gate pasa; el arbol
  nuevo no tiene archivos vacios.

### M1. El Core esqueleto (el dominio movido, el comportamiento igual)

- Mover `harness/tools/docs/src/{tickets,ticket_store,requests}.rs` a
  `core/src/domain/`, sin cambios de logica.
- Extraer la parte de dominio del tool `docs` a una libreria (`core/src/`) y
  dejar el binario `docs` como cliente: los comandos quedan delgados.
- `core/src/schema/ddl.sql` pasa a ser la referencia del schema, y el Core lo
  aplica al abrir la base.
- **Aceptacion**: los tests del dominio en verde sin cambiar una linea de
  asercion; la salida del CLI `docs` identica (comparacion del contrato de
  salida); `prim check --strict` pasa; el `receipt` del installer sigue
  nombrando los mismos assets.

### M2. La instancia por organizacion

- `core/src/api/`: el servidor MCP (streamable HTTP) y la API HTTP, sobre la
  misma libreria de dominio.
- `core/deploy/`: lo que despliega la instancia (`wrangler.toml`, el script de
  despliegue, la creacion de R2, la de Turso, la de Discord y la de Tailscale).
- `prim install core`: el componente que hoy avisa "aun no es instalable"
  (`src/main.rs:83-88`): lee el archivo local de secretos, crea lo que se puede
  crear con las API, deja lo que no en la lista de pasos manuales, y **devuelve
  los datos de conexion del MCP**.
- `prim config`: muestra, valida y abre el archivo de secretos en el editor.
- **Aceptacion**: una organizacion real con su instancia desplegada; el MCP
  responde con las operaciones de ticket; el archivo local de secretos queda con
  los tokens que el Core necesita y ninguno de mas.

### M3. La superficie MCP con elicitation

- Las operaciones del Core expuestas como tools del MCP (pocas: abrir,
  validar, transicionar, comentar, buscar, resolver persona).
- **Las skills del OAS servidas por la extension oficial**: `skills/list`,
  `skills/get` y el contenido por `resources/read` sobre
  `skill://<nombre>/SKILL.md`, con el manifiesto completo (uri, digest
  sha256, tamano). El Core sirve `ticket`, `research`, `ingest` y `grilling`.
- `server/discover` (obligatorio en la revision 2026-07-28): las versiones que
  soporta el servidor, sus capacidades y la extension declarada.
- Los recursos: el estandar del ticket, su plantilla, la politica vigente, el
  estado de un ticket.
- Los prompts: la entrevista.
- **Elicitation** para las aprobaciones: el Core pregunta a la persona y
  recibe `accept`, `decline` o `cancel`.
- **Aceptacion**: el Inspector del MCP ve las operaciones y los recursos; un
  test de paridad demuestra que CLI, HTTP y MCP dan lo mismo; la aprobacion
  por elicitation queda registrada con la identidad de quien approve.

### M4. El contenido canonico

- Mover a `core/content/`: el estandar del ticket, la plantilla, la politica de
  aprobacion, el protocolo de memoria y los estandares de codigo y testing.
- El Core los sirve (resources y, cuando el cliente negocia la extension,
  skills).
- Se borra la duplicacion: el bloque permanente del OAS y el de la skill
  `ticket` quedan con punteros, no con las reglas.
- Se borra el marcador `<!-- ODD_MEMORY -->`: el protocolo de memoria pasa a
  ser contenido del Core.
- **Aceptacion**: el bloque siempre-cargado del OAS baja; un guard verifica que
  no queden dos fuentes para la misma regla; el gate pasa.

### M5. La jerarquia y la configuracion

- El manifiesto declara el contenido **por rol** (no por runtime).
- Las skills se resuelven por nivel (prim, empresa, proyecto, desarrollador,
  externas): el installer deja de borrar y sobreescribe por orden.
- El archivo de configuracion de la organizacion: lo lee y lo valida el Core.
  Puede endurecer el estandar; nunca aflojarlo. El validador dice cual garantia
  contradice.
- `agent.steering` pasa a ser real: lo define el Core, lo consume el adapter.
- El tema visual: el orden de resolucion pasa a ser proyecto, empresa, canon
  (2.12). La empresa lo cambia en su configuracion, sin tocar el canon.
- **Aceptacion**: los tests de precedencia y de validacion; el installer
  resuelve por nivel y deja una sola skill por nombre; el receipt sigue exacto.

### M6. El adapter del OAS y la superficie "todo por el MCP"

- El estandar operativo del OAS pasa al canon: la skill `oas`. El OAS lo
  recibe por MCP, y el harness borra su bloque permanente (`agents/oas`) y su
  entrada en el manifiesto.
- El Core genera el paquete de conexion -el endpoint, el transporte y el
  token- en el formato que leen los clientes MCP: `prim-mcp --conexion`.
- El canon se sirve tambien como resource normal: `prim://canon/<nombre>`,
  para el cliente que no habla la extension de skills.
- La memoria es un mix: Engram queda en el harness, para el agente de codigo
  (en su maquina); el Core sirve la parte compartida, y el canon `memory`
  dice que se publica al Core lo que es compartido.
- El installer sigue instalando las skills del agente de codigo: el harness
  es suyo y corre en el VPS.

### M6. El adapter del OAS (un runtime que habla MCP)

- **Nada de ZeroClaw**: el dueno lo dejo por mantenimiento. El OAS va por un
  runtime que hable MCP (Muse o Grok).
- Como el canon llega por MCP, ese runtime **no se instala con el installer
  del harness**: se conecta al Core (la URL y el token) y recibe el metodo.
- El adapter es, entonces: la documentacion de la conexion, la instruccion
  minima del OAS (el criterio, no las reglas) y el archivo de configuracion que
  el cliente MCP lee.
- El harness queda para el CAG.
- **Aceptacion**: el OAS conectado al Core por MCP, con su instruccion minima
  y el canon disponible por la extension; el gate pasa.

### M7. El cierre

- La documentacion de la arquitectura tal como quedo (no el diseno idealizado).
- La deprecacion de los caminos viejos y las notas de migracion.
- **Aceptacion**: la documentacion coincide con el codigo; el gate pasa.

#### La arquitectura, como quedo

**El Core** (`core/`): la parte de prim que no depende del agente ni del
runtime —el dominio (tickets, roster, conocimiento), las reglas, las
validaciones, los permisos y el canon—. Es una libreria de Rust (`prim-core`)
y funciona sin un LLM. Una sola logica, tres puertas:

| Interfaz | Para quien | Que expone |
|---|---|---|
| **CLI** | Personas, scripts y agentes con terminal | `prim` (la administracion) y `docs` (las operaciones del dominio) |
| **MCP** | Los agentes | Las operaciones del producto, el canon (skills y recursos) y la memoria compartida |
| **HTTP** | Las integraciones | Las mismas operaciones, con la misma autorizacion |

**El harness**: el adapter (el paquete de conexion del OAS), las tools locales
(`visual`, `docs`, `embed`, `check_style`), las skills de la casa, los
playbooks y la delegacion (las clases de dificultad y `delegate.sh`). No
tiene reglas: las que son de prim viven en el Core.

**El alta de una organizacion**: `prim install core` crea con las API lo que se
puede crear en las cuentas de la organizacion (Turso, R2, el Worker, Discord y
Tailscale), deja anotado el paso manual de lo que no puede crear, imprime el
paquete de conexion del MCP y escribe el receipt de lo que escribio.
`prim config` muestra y valida la configuracion de la organizacion.

**El canon**: en `core/content/` —las skills (`ticket`, `research`, `ingest`,
`grilling`, `memory`, `oas`) y el tema (`theme.yaml`)—. Lo publica el Core; el
harness no guarda una copia.

**La memoria**: dos cosas —el cuaderno de la organizacion (`memoria.jsonl`), un
archivo en el repositorio de la organizacion que el Core lee y sirve por
`memory.query`, y **Engram**, la memoria local del agente de codigo, en su
maquina—.

### El orden y el porque

M0 y M1 antes que todo: sin la libreria, el MCP seria una segunda
implementacion. M2 antes que M3: la instancia es lo que hace real al Core.
M4 antes que M5: primero la fuente unica, despues los niveles que la
consumen. M6 al final: es el adapter, y solo tiene sentido cuando el Core ya
esta en pie. M7 es el cierre de la documentacion.

### El orden de los commits

Un commit por fase, con los tests y la documentacion al lado del codigo, y el
gate en verde en cada uno. Cada commit deja el sistema funcionando.

- L4 (2026-12-17, user): "que todo eso incluido grilling va a ir en el MCP" —
  correccion al diseno: no es solo la semantica del producto lo que va por el
  MCP, sino **todo el OAS**, con el metodo de la entrevista incluido. El Core
  publica las skills del OAS con la extension oficial *Skills over MCP*, asi
  que un cliente MCP cualquiera recibe el metodo del OAS sin tener las skills
  instaladas. El OAS conserva el criterio; el Core, las reglas y los
  procedimientos.

- L5 (2026-12-17, user): el reparto final pedido — "hay cosas que son propias
  de prim, como el formato de los tickets, la definicion de una investigacion
  y de un ticket, la maquina de estados, las preguntas para definir bien el
  requerimiento con grill me, etc, y estas todas van en el MCP. Otras cosas van
  de acuerdo a cada empresa y seria ideal que se pueda modificar facilmente, por
  ejemplo los estilos, colores, etc". Queda como la seccion 2.12: el canon en el
  MCP, la capa de la empresa en su configuracion (con el tema visual en el
  medio de la resolucion), y la regla de que el canon es el piso.

- L6 (2026-12-17, parent): M4 — el canon de prim queda en un solo lugar: el
  Core. Las copias del harness (`harness/skills/ticket`, `harness/skills/research`
  y `harness/skills/ingest`) se borran; el canon vive en `core/content/skills/`
  y lo publica el Core. El `grilling` del marketplace ya no se instala (el Core
  sirve el suyo): la lista de skills externas se parte en la que se instala y la
  que se limpia al desinstalar, para que una copia vieja se pueda borrar. El
  canon llega al runtime por dos caminos: el MCP y `prim-mcp --install-skills
  <dir>`, que escribe los mismos bytes que el Core sirve, asi que los digests
  coinciden; el installer lo llama y lo que escribo queda en el receipt, para
  que el uninstall borre exactamente eso. El protocolo de memoria deja de
  inyectarse (salen el marcador `<!-- ODD_MEMORY -->` y `ODD_MEMORY_STEPS`) y
  pasa al canon como la skill `memory`. El bloque permanente del OAS queda con
  punteros al Core, no con las reglas. El hook de pre-commit revisa tambien las
  skills del canon. Quedaron cuatro lugares fuera de las superficies
  autorizadas que apuntaban a las copias: el `include_str!` del guard de
  desincronizacion (en el dominio del Core y en el tool `docs`) y las dos
  expectativas del catalogo de skills del Core, que ahora son cinco.

- L7 (2026-12-17, user): "ya no voy a usar zeroclaw, requiere mucho
  mantenimiento, creo que voy por muse o grok bot. Adicionalmente quiero todo el
  codigo del mcp en rust". Dos decisiones: el runtime del OAS pasa a uno que
  hable MCP (D8), asi que no necesita el installer del harness: se conecta al
  Core y recibe el canon por la extension. Y el codigo del MCP queda en Rust en
  las dos formas (D9), lo que confirma D1(a) y deja un riesgo por verificar: el
  cliente HTTP de Turso dentro del Worker (wasm).

- L8 (2026-12-17, parent): M5 — la jerarquia y la configuracion. El manifiesto
  declara el contenido **por rol**: el agente declara su rol y la lista de
  instrucciones la resuelve el installer por scope (las de `common` mas las
  del rol, en el orden en que estan declaradas). El Core lee y valida la
  configuracion de la organizacion (JSON: la variable `PRIM_ORG_CONFIG` o, por
  defecto, `~/.config/prim/org.json`): los roles, los equipos con su lider,
  los proyectos con su PO y sus miembros, las skills propias y el tema visual.
  El validador rechaza lo que contradice una garantia del canon y dice cual
  (`prim-mcp --config` la muestra y la valida): la empresa puede endurecerlo,
  nunca aflojarlo. El tema visual se resuelve en tres pasos —el proyecto, la
  empresa y el canon— y el default de prim se mudo al Core
  (`core/content/theme.yaml`; `harness/theme/theme.yaml` se fue con el). Las
  skills se resuelven por nivel (canon, harness, empresa, proyecto,
  desarrollador, externas) y el installer **no pisa lo que no es suyo**: lo que
  no esta en su receipt se deja y se avisa. `agent.steering` pasa a ser real:
  lo define la organizacion y lo consume el installer; sin el, sigue el
  repositorio de prim, como siempre.

- L9 (2026-12-17, user): "vamos primero con lo mas importante: la memoria
  compartida entre el OAS, sea cual sea, y el CAG, sea cual sea. La idea es
  que sea tipo MCP, para esto he agregado una cuenta de Turso que permita
  centralizar esto". Queda como D10: la memoria es un servicio del Core, en
  Rust, expuesto por MCP, con Turso como almacen central. Se revisaron Engram
  (se descarta: no puede apuntar a Turso ni aislar por agente) y Tether (valida
  la forma MCP + replica a Turso, pero es Python y no tiene ambitos por agente).
  Engram sale del harness cuando el servicio del Core este vivo, y el protocolo
  de memoria del canon pasa a hablar de las operaciones del Core.

- L10 (2026-12-17, user): "quiero que todo quede dentro del MCP, no un mix skill
  MCP, la idea es que cualquier agente puede usar prim solo con el MCP, no que
  tenga que configurar skills y otro monton de cosas". Es D11 y **cambia el
  alcance de M6**: el Core sirve todo (el canon y los procedimientos del agente
  de codigo) por MCP, el installer deja de instalar skills, y el bloque
  permanente de cada runtime queda en el minimo. El harness queda como el
  adapter y las tools locales.

- L11 (2026-12-17, user): correccion de D11 — "el OAS solo sera a por medio de
  MCP, el CAG si que tendra algunas skills y tools, y la idea de este es usarlo
  en el VPS por lo que no tengo problema en instalar cosas". Y la memoria:
  "Engram (solo para el CAG) y Turso para el resumen y contexto compartido".
  O sea: el harness sigue siendo del CAG (que corre en el VPS con sus skills y
  sus tools) y el OAS entra solo por MCP. Engram no sale; el Core suma la parte
  compartida.

- L12 (2026-12-17, parent): **la memoria compartida, implementada** — D10 y la
  seccion 2.7. La memoria es un servicio del Core, en Rust, por MCP, sobre la
  misma base de los tickets: una tabla `memories` (`id` con prefijo `M-`, el
  ambito `project:<id>` o `agent:<id>`, el tipo cerrado `decision`,
  `convencion`, `historial` o `traspaso`, el titulo, el contenido, las
  etiquetas, la fuente, el autor y las dos marcas de tiempo). Las operaciones
  son cinco: `memory.remember`, `memory.recall`, `memory.list`,
  `memory.publish` y `memory.forget`. **El ambito lo deriva el Core de quien
  llama** (la sesion), no de lo que pida el cliente: el filtro se aplica
  siempre, en el codigo del dominio, y el pedido de un ambito ajeno se
  rechaza con el motivo (nadie lee el `agent:<id>` de otro; la
  `memory.publish` es la unica puerta de salida, y sube la memoria al
  proyecto en vez de copiarla). La busqueda es de texto completo y tiene dos
  caminos: el indice del motor (FTS5 en el embebido, el FTS nativo de Turso
  con `fts_match` y `fts_score` en la nube) y un `LIKE` de reserva cuando el
  motor no tiene un indice usable; la respuesta dice cual contesto. El canon
  `memory` se actualiza para nombrar las operaciones y para decir que el
  agente de codigo guarda su cuaderno en Engram y publica al Core lo que es
  compartido. Lo que queda pendiente: probar el camino de Turso contra una
  instancia real (el codigo esta escrito en la sintaxis documentada de Turso,
  pero el gate solo corre contra SQLite), y decidir si la busqueda semantica
  (los vectores nativos de Turso) entra como la capa siguiente.

- L13 (2026-12-24, parent): **el Core expone el conocimiento y el roster** — el
  dominio de los documentos pasa a `core/src/domain/conocimiento.rs`: la
  ingesta (la extraccion con AnyDoc, el resumen y el `content_hash`), la
  version (la tabla `documents`, con `vigente` y `superseded_by`), la busqueda
  (la similitud por embeddings y la de palabras) y el render (el HTML con el
  theme). Las escrituras del roster pasan a `core/src/domain/roster.rs`:
  `persona.upsert`, `proyecto.upsert`, `proyecto.miembro`, `equipo.upsert` y
  `equipo.miembro`, con los permisos del Core (el roster lo escribe el OAS;
  los miembros de un proyecto, su PO; los de un equipo, su lider). El binario
  `docs` queda como **cliente**: los mismos comandos, la misma salida y los
  mismos codigos, y ahora llaman al dominio del Core; la paridad la prueban
  los tests de las dos interfaces (el CLI de verdad contra el MCP, y el estado
  final en las dos bases). Las tools nuevas del MCP son `knowledge.ingest`,
  `knowledge.query`, `knowledge.get` y `knowledge.render`, mas las cinco del
  roster: el ambito y el permiso los aplica el Core segun la sesion, no lo que
  pida el cliente. Los dos motores quedan afuera y el Core los invoca, como
  hace con el resto: el de embeddings (el binario `embed` o la API
  `PRIM_EMBED_URL`) y el visual (el binario `visual`, que tiene el theme); el
  CLI, que ya tiene el motor visual embebido, se lo pasa al Core y no
  depende del binario. El canon se actualiza: las skills `ingest` y `research`
  hablan de las operaciones del Core y no del comando `docs`, y la skill `oas`
  deja de avisar que el roster y la ingesta no estaban expuestos. La
  superficie del MCP paso de las siete operaciones del diseño (2.5) a
  veinte —las once de los tickets, las cinco de la memoria, las cinco del
  roster y las cuatro del conocimiento—: queda pendiente decidir si se
  agrupan por carga progresiva. Lo que queda pendiente: el trabajo pendiente
  (`docs jobs`) sigue en el binario y no tiene operacion en el Core; las
  reglas del roster siguen duplicadas en `core/src/domain/tickets.rs` hasta
  que ese modulo se retire (esta fuera de las superficies de esta etapa); y
  el render por MCP depende del binario `visual` instalado.

- L14 (2026-12-24, parent): **M1 — el dominio pasa al Core y el `docs` queda
  como cliente.** El dominio de los tickets, el roster y la base se movieron a
  `core/src/domain/` sin cambiar una linea de logica: los estados, quien puede
  cada transicion, los permisos y la politica viven ahi. El binario `docs`
  quedo como cliente —los mismos comandos, la misma salida, los mismos
  codigos— y el DDL (`core/src/schema/ddl.sql`) paso a ser la referencia del
  schema: el Core lo aplica al abrir la base. El canon del ticket es el
  estandar que el Core publica.

- L15 (2026-12-24, parent): **M3 — la superficie del Core.** El Core expone
  el dominio por MCP (streamable HTTP) y por HTTP, sobre la misma libreria:
  los tickets (`ticket.open`, `ticket.validate`, `ticket.transition`,
  `ticket.comment`, `ticket.search`), las personas (`people.resolve`), las
  cinco del roster, las cuatro del conocimiento y `memory.query`. Las skills
  del OAS se sirven por la extension oficial *Skills over MCP* (`skills/list`,
  `skills/get` y el contenido por `resources/read` sobre
  `skill://<nombre>/SKILL.md`), con el manifiesto completo (uri, digest
  sha256, tamano); el canon tambien se sirve como recurso normal
  (`prim://canon/<nombre>`) para el cliente que no habla la extension. El
  permiso lo aplica el Core, en el backend, con la sesion de quien llama.
  **Queda pendiente:** la elicitation de las aprobaciones —que el Core pregunte
  a la persona y reciba `accept`, `decline` o `cancel`— no esta implementada:
  hoy la aprobacion es una transicion mas, con el permiso del Core.

- L16 (2026-12-24, parent): **M6 — el OAS entra por MCP.** El OAS ya no se
  instala: no hay un agente `oas` en el manifest y el harness no le deja
  bloque permanente. Su runtime habla MCP, se conecta al Core (la URL y el
  token) y recibe el canon por la extension; el paquete de conexion lo imprime
  `prim-mcp --conexion`, y el canon tambien se puede instalar en disco con
  `prim-mcp --install-skills <dir>`, que escribe los mismos bytes que el Core
  sirve. ZeroClaw queda fuera (el dueno lo dejo por mantenimiento: D8). El
  harness queda para el CAG: sus skills, sus tools, su memoria local (Engram) y
  la delegacion.

- L17 (2026-12-24, parent): **M7 — el cierre.** La documentacion de la
  arquitectura, tal como quedo, quedo en este documento, en
  `harness/README.md` y en `core/docs/TICKETS.md`: que es el Core, que
  interfaces tiene (CLI, MCP, HTTP), que queda en el harness (el adapter, las
  tools locales, la delegacion), como se instala una organizacion
  (`prim install core`), donde vive el canon y como es la memoria (el cuaderno
  en git y Engram). Las limpiezas de la etapa: las reglas del roster quedan en
  un solo lugar —`core/src/domain/roster.rs` tiene los permisos y los comandos
  del roster, y usa las reglas del dominio (el PO, el lider, el actor y la
  sesion) que estan en `core/src/domain/tickets.rs`; la copia que estaba en
  `tickets.rs` se fue—, el `scope` de las instrucciones lo declara el manifest
  (el installer no lo relee), la etiqueta del theme dice el canon (no el
  harness), la plantilla de la configuracion nombra las dos rutas del theme y el
  bloque `gop` (de donde se lee el cuaderno), el agente `zeroclaw` sale del
  manifest con el motivo, y la documentacion de la memoria deja de describir la
  tabla `memories` y las cinco tools: ahora son el archivo `memoria.jsonl` en
  git y la tool `memory.query`.

- L18 (2026-12-24, parent): **D7 — la forma de exponer el Core mientras el
  dominio sea sincronico.** El runtime del Worker no tiene E/S sincronico: la
  Fetch API es asincrona y el dominio del Core es sincrono (L3). La decision
  que queda abierta es la forma (b) de D7: **el Core se expone con `tailscale
  serve`** desde una maquina del tailnet, donde el binario nativo habla el
  mismo MCP por HTTP, hasta que el dominio sea asincrono (un cambio en
  `core/src/domain/`, de otra etapa). El Worker, mientras tanto, sirve el canon
  y el protocolo.

- L19 (2026-12-24, parent): **lo que queda pendiente.**
  (1) El camino de escritura del Core para la memoria: el cuaderno lo escribe
  hoy el agente de codigo en su repositorio (append y commit) y el OAS solo
  lee; falta la puerta por la que el OAS publica al cuaderno.
  (2) La cola de trabajos (`docs jobs`) sigue en el binario y no tiene
  operacion en el Core.
  (3) La limpieza del FTS de Turso ya no aplica: la memoria dejo de ser una
  tabla con indice —es el cuaderno en git, con busqueda de texto—, asi que no
  queda indice que limpiar; lo unico que quedaba era la documentacion, y esta
  actualizada.

- L20 (2026-12-24, parent): **la ultima limpieza de la reestructuracion.** Las
  copias muertas del dominio que quedaban en el tool `docs`
  (`tickets.rs`, `requests.rs` y `ticket_store.rs`) se borran: el dominio vive
  en `core/src/domain/` y el binario quedo como cliente (el `README.md` del tool
  apunta al archivo nuevo). Las menciones de ZeroClaw que quedaban se
  actualizan: `harness/runtimes.md` dice que el harness instala el runtime del
  agente de codigo y que el OAS entra por MCP (sin que el harness le instale
  nada); `core/docs/stack-selection.md` decide que el OAS es un agente que
  habla MCP, que lo elige la organizacion y que prim no lo opera; `FABRIC.md` y
  `GOVERNANCE.md` hablan del OAS y del audit log del Core, no de un runtime;
  `TODO.md` dibuja al OAS como un cliente MCP; `harness/audit-superficie.md`
  queda como foto historica con su nota; `check_skill` nombra un runtime
  generico. Los fixtures que usaban "zeroclaw" como id de agente (el
  instalador y el CLI) usan un id generico: no cambian de comportamiento. El
  scope de `embed` pasa de `oas` a `common`: ya no hay agente OAS en el harness
  y el motor de embeddings lo invoca el Core, que corre en la maquina del VPS.
  El test e2e del reparto (`el_agente_de_codigo_recibe_visual_y_el_rag`)
  espera ahora que el agente de codigo reciba tambien `embed`; sigue ignorado
  (e2e: red y release), y hoy la verificacion no aplica porque el release
  publicado todavia no trae el set completo de tools.

- L21 (2026-12-25, implementada): **D7 — el Core es asincrono y el Worker lo
  puede atender.** El dominio (`core/src/domain/`) deja de ser sincrono: el
  Store habla con Turso por HTTP y en el Worker el unico cliente es la Fetch
  API, que es asincrona (L3). El cliente HTTP detras del trait
  `domain::store::ClienteHttp` ahora es asincrono y generico —una peticion
  (metodo, url, cabeceras, cuerpo) y una respuesta (estado, cuerpo)—: en el
  binario lo atiende `ureq` en un hilo aparte (el ejecutor no espera la red) y
  en el Worker la Fetch API del runtime. Las otras dos salidas del dominio que
  hablaban HTTP por su cuenta —la API de los embeddings
  (`conocimiento::vector_api`) y la plataforma de la memoria
  (`memoria::bajar`)— pasan por el mismo cliente, asi que tambien funcionan en
  el Worker. Todo lo que toca la base (`Store::query`, `Store::execute`, el
  esquema, los tickets, el roster, la traza, la memoria y el conocimiento)
  es `async fn`, y el dispatcher del MCP (`api::mcp::despachar`) tambien. El
  binario nativo y el tool `docs` tapan el asincronismo con un executor
  minimo, sin runtime externo: `prim_core::bloquear` (un hilo, un candado y
  una senal; `core/src/lib.rs`). El punto de entrada del modulo wasm
  (`core/deploy/worker/src/lib.rs`) devuelve una promesa de JavaScript: el
  shim (`core/deploy/src/worker.js`) la tiene que esperar. Los transportes
  nativos (`api::http` y `api::stdio`) son del host: en el Worker no hay
  sockets ni entrada estandar.

- L22 (2026-12-25, parent): **D7 — Discord como IdP de Cloudflare Access, y
  los detalles de M2 (`prim install core`).** El IdP de las personas es
  **Discord**: la persona hace "Login with Discord" (sin correo ni contraseña)
  y lo que Access le entrega al Worker es el **ID de usuario de Discord**, que
  es la clave de identidad de Prim. Verificado contra la documentación
  oficial: **Cloudflare Access no tiene un IdP de Discord propio** (no está en
  la lista de IdP de la documentación de Access ni en los tipos de la API de
  identity providers), así que el IdP se declara con el conector **OIDC
  genérico** apuntando al documento de descubrimiento de Discord
  (`https://discord.com/.well-known/openid-configuration`), que es un OIDC
  completo: `authorization_endpoint` (`https://discord.com/api/oauth2/authorize`),
  `token_endpoint` (`https://discord.com/api/oauth2/token`),
  `userinfo_endpoint` y `jwks_uri` (`https://discord.com/api/oauth2/keys`),
  con PKCE `S256` y firma `RS256`, los dos que Access soporta. La redirect URI
  de la aplicación de Discord es la de Access
  (`https://<team-name>.cloudflareaccess.com/cdn-cgi/access/callback`). La
  identidad viaja al Worker en el JWT de Access: el header
  `Cf-Access-Authenticated-User-Email` (puede venir vacío, porque Discord solo
  devuelve el correo si la cuenta lo tiene verificado) y, sobre todo, el
  header `Cf-Access-Jwt-Assertion`, cuyo payload trae `aud`, `iss`, `exp`,
  `sub` y el claim `custom` con los claims OIDC declarados en el IdP: ahí va
  el `sub` de Discord, que es el ID de usuario. El Worker tiene que
  **validar** el JWT (firma con las claves del equipo en
  `https://<team-name>.cloudflareaccess.com/cdn-cgi/access/certs`, más `aud` y
  `exp`), no solo ver que el header está. La política de Access del Worker es
  *Allow*, pero la regla no puede ser "Everyone" (con Discord, cualquier
  cuenta del mundo completa el login): o el selector *OIDC Claim* con el ID de
  cada miembro, o la regla *Emails* si se pide el scope `email`. Todo el paso
  a paso queda en `core/deploy/README.md`.
  **M2:** el instalador (`src/lifecycle.rs`) ya estaba; lo que faltaba era
  dejar claro qué necesita el Core de la configuración. El `.env.local` de la
  organización lleva ahora, explícitas, las variables de Discord: el IdP
  (`PRIM_DISCORD_CLIENT_ID` y `PRIM_DISCORD_CLIENT_SECRET`, los que se
  pegan en Access) y el bot (`PRIM_DISCORD_BOT_TOKEN` y
  `PRIM_DISCORD_GUILD_ID`, el id del servidor que creó la persona). El login
  **no usa un token**: el token es el del bot, y el IdP vive en el panel de
  Access. Falta (fuera de las superficies de esta etapa): el instalador no
  lista todavía el IdP de Discord ni el service token de Access entre sus
  pasos manuales, y el Core todavía no lee la identidad del JWT: las dos cosas
  son de la etapa siguiente del Worker.
