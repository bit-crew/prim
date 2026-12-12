# prim harness

El componente que administra el entorno del agente de codigo (Pi u otros). 
El harness inyecta las instrucciones, roles y skills definidos en `manifest.toml` 
al runtime configurado. 

## Herramientas (Tools)

El directorio `tools/` contiene binarios auxiliares (una tool = un archivo plano `main.rs`) que el harness compila y publica:

- **check_skill**: Valida el formato de las skills contra el estandar de Agent Skills.
- **check_style**: Linter de redaccion y formato (texto plano).
- **docs**: Herramienta de busqueda, embeddings e ingesta de documentacion.
- **embed**: Generador local de embeddings ONNX (usado por docs).
- **visual**: Generador y validador de recursos visuales (diagramas, charts).

*(Su uso y configuracion estan documentados en el `--help` de cada binario).*
