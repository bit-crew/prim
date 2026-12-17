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
version con su hash estan en la skill `ticket`; los procedimientos por tipo de
tarea, en la skill `playbooks`.

La plataforma externa de tickets no esta decidida: depende de cada empresa que
use prim. El flujo no depende de ella.
