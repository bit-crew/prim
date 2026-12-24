# prim harness

El componente que administra el entorno del agente de codigo (Pi u otros). 
El harness inyecta las instrucciones, roles y skills definidos en `manifest.toml` 
al runtime configurado. 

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
`ingest`, `grilling` y `memory`. Llega al runtime por dos caminos: el MCP
(la extension de skills) y, para los clientes que no la hablan, el binario
`prim-mcp --install-skills <dir>`, que escribe los mismos bytes que el Core
sirve. El harness no guarda una copia: las skills que son suyas estan en
`skills/`, las del canon no.
