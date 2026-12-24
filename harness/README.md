# prim harness

El componente que administra el entorno del agente de codigo (Pi u otros). 
El harness inyecta las instrucciones, roles y skills definidos en `manifest.toml` 
al runtime configurado. 

## La arquitectura, como quedo

**El Core** (`core/`) es la parte de prim que no depende del agente ni del
runtime: el dominio (tickets, roster, conocimiento), las reglas, las
validaciones, los permisos y el contenido canonico. Es una libreria de Rust
(`prim-core`) y funciona sin un LLM.

Una sola logica, tres puertas:

| Interfaz | Para quien | Que expone |
|---|---|---|
| **CLI** | Personas, scripts y agentes con terminal | `prim` (la administracion) y `docs` (las operaciones del dominio) |
| **MCP** | Los agentes | Las operaciones del producto, el canon (skills y recursos) y la memoria compartida |
| **HTTP** | Las integraciones | Las mismas operaciones, con la misma autorizacion |

**El harness** queda con lo que cambia segun el runtime: el adapter (el
paquete de conexion del OAS), las tools locales (`visual`, `docs`, `embed`,
`check_style`), las skills de la casa, los playbooks y la delegacion (las
clases de dificultad y `delegate.sh`). No tiene reglas: las que son de prim
viven en el Core.

**Como se instala una organizacion**: `prim install core` crea con las API lo
que se puede crear en las cuentas de la organizacion (la base de Turso, el
bucket de R2, el Worker, los canales de Discord y la auth key de Tailscale),
deja anotado el paso manual de lo que no puede crear, imprime el paquete de
conexion del MCP y escribe el receipt de lo que escribio. `prim config` muestra
la configuracion de la organizacion y la valida (el validador es el del Core).

**El canon** vive en `core/content/`: las skills (`ticket`, `research`,
`ingest`, `grilling`, `memory`, `oas`) y el tema (`theme.yaml`). Lo publica el
Core; el harness no guarda una copia.

**La memoria** son dos cosas: el cuaderno de la organizacion (`memoria.jsonl`),
un archivo en el repositorio de la organizacion que el Core lee y sirve por
`memory.query`, y **Engram**, la memoria local del agente de codigo, en su
maquina.

## Herramientas (Tools)

El directorio `tools/` contiene binarios auxiliares (una tool = un archivo plano `main.rs`) que el harness compila y publica:

- **check_skill**: Valida el formato de las skills contra el estandar de Agent Skills.
- **check_style**: Linter de redaccion y formato (texto plano).
- **docs**: Herramienta de busqueda, embeddings e ingesta de documentacion, y el almacen de los tickets (el contrato entre el OAS y el CAG).
- **embed**: Generador local de embeddings ONNX (usado por docs).
- **visual**: Generador y validador de recursos visuales (diagramas, charts).

*(Su uso y configuracion estan documentados en el `--help` de cada binario).*

## El flujo de tickets

El contrato entre el OAS que define y el CAG que ejecuta vive en el tool
`docs`: `docs ticket create`, `docs ticket <id> --transition`, `--version`,
`--block`, `--verify`. Los estados, quien puede hacer cada transicion y la
version con su hash estan en el canon de prim —la skill `ticket`, que publica
el Core y que el harness instala desde el binario `prim-mcp`—; los
procedimientos por tipo de tarea, en los playbooks del harness (`bug-fix`,
`feature`, `refactor`, `infra`, `migracion`, `investigacion`).

La plataforma externa de tickets no esta decidida: depende de cada empresa que
use prim. El flujo no depende de ella.

## El canon de prim

El canon (las reglas, los procedimientos y el contrato de los tickets) lo
publica el Core y vive en `core/content/skills/`: `ticket`, `research`,
`ingest`, `grilling`, `memory` y `oas`. Llega al runtime por dos caminos: el MCP
(la extension de skills) y, para los clientes que no la hablan, el binario
`prim-mcp --install-skills <dir>`, que escribe los mismos bytes que el Core
sirve. Aparte, cada skill se sirve tambien como recurso normal
(`prim://canon/<nombre>`), para el cliente que no habla la extension. El
harness no guarda una copia: las skills que son suyas estan en `skills/`, las
del canon no.

## El OAS: solo por MCP

El OAS no se instala: no tiene skills en disco ni tools. Se conecta al Core y
recibe todo por la conexion —el canon, las operaciones y la memoria
compartida—. Su estandar operativo es la skill `oas` del canon, y el paquete
de conexion lo imprime el Core:

```sh
prim-mcp --conexion
```

El bloque que sale es el que se pega en la configuracion MCP del cliente: el
endpoint, el transporte (`streamable-http`) y el token. La URL y el token se
leen del ambiente (`PRIM_MCP_URL` y `PRIM_MCP_TOKEN`).

El agente de codigo, en cambio, corre en el VPS: el harness lo instala con sus
skills, sus tools y su memoria local (Engram).

## El manifiesto: por rol, no por runtime

`manifest.toml` declara el contenido por rol. Cada agente declara su rol
(`role = "cag"`, `role = "oas"`) y nada mas: la lista de instrucciones la
resuelve el installer por scope, las de `scope = "common"` mas las del rol
del agente, en el orden en que estan declaradas.

Cada instruccion declara que archivo es (`id`, `file`), a quien aplica
(`scope`) y si se carga siempre (`always`). Un runtime no repite la lista:
cambia el runtime, no el contenido.

## La capa de la empresa: su configuracion

El Core lee y valida la configuracion de la organizacion (`core/src/config.rs`):
el archivo que dice `PRIM_ORG_CONFIG` o, por defecto, `~/.config/prim/org.json`.
Es JSON, y ahi se declaran los roles de la empresa, los equipos con su lider,
los proyectos con su PO y sus miembros, las skills propias y el tema visual.

La empresa puede **endurecer** el canon (mas aprobaciones, mas restricciones),
nunca aflojarlo: el validador rechaza lo que contradice una garantia y dice
cual. `prim-mcp --config` muestra la configuracion effective y la valida.

De esa configuracion salen dos cosas para el harness:

- `agent.steering`: el repositorio con las instrucciones fijas del agente. Sin
  el, el installer usa el repositorio de prim, como siempre.
- `skills.dir` y `skills.names`: las skills propias de la empresa, el nivel
  "empresa" de la resolucion por niveles.

## El tema visual: tres pasos

1. `<proyecto>/.harness/theme.yaml`: el override del proyecto. Gana.
2. El tema de la empresa: el que declara su configuracion.
3. El canon de prim: `core/content/theme.yaml`, embebido en el binario
   `visual`.

La paleta del canon no cambia: carbon `#2B2D29` y raw `#F3F0E7`, con Courier
Prime.

