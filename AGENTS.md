# prim

Este repo administra un VPS en producción.

## Seguridad del Host (MANDATORY)

1. **Diagnóstico (permitido):** Puedes leer configs, logs y estados del sistema sin preguntar.
2. **Mutación (REQUIERE PERMISO):** NUNCA ejecutes comandos que alteren el host sin preguntar primero. Esto incluye: `sudo`, editar `/etc/*`, `systemctl restart/enable/disable/mask`, `apt-get`, `chmod/chown/setfacl`, o modificar archivos del sistema.
3. Si debes mutar el host, detente. Explica QUÉ harás, POR QUÉ, CÓMO se revierte, y espera el "ok" del humano.
4. Escribir código, tests y commits dentro del repo está permitido sin preguntar.
