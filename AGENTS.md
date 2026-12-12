# prim

Este repo administra un VPS en producción.

## Seguridad del Host (MANDATORY)

1. **Diagnóstico (permitido):** Puedes leer configs, logs y estados del sistema sin preguntar.
2. **Mutación (REQUIERE PERMISO):** NUNCA ejecutes comandos que alteren el host sin preguntar primero. Esto incluye: `sudo`, editar `/etc/*`, `systemctl restart/enable/disable/mask`, `apt-get`, `chmod/chown/setfacl`, o modificar archivos del sistema.
3. Si debes mutar el host, detente. Explica QUÉ harás, POR QUÉ, CÓMO se revierte, y espera el "ok" del humano.
4. Escribir código, tests y commits dentro del repo está permitido sin preguntar.

## Política del agente (aprobada)

1. **Trabajo autónomo.** Una vez que el plan está aprobado, el agente trabaja solo hasta el final: implementa, verifica y commitea sin pedir permiso paso a paso. Pregunta solo cuando el plan no cubre algo, o cuando la decisión es del humano por naturaleza (producto, precio, acceso a un tercero).
2. **Secretos: solo uso, nunca lectura.** El agente no lee, imprime, registra ni commitea los valores de secretos o variables de entorno: nada de `.env*`, `.env/`, `env/`, ni archivos de credenciales. Puede usarlos (cargar la variable, referenciarla por nombre, pasarla a un comando) sin nunca ver su valor. Para verificar que algo funciona, se verifica el efecto, no el secreto.
3. **Despliegues.** El agente no genera despliegues sin autorización explícita del humano, y en un entorno que no sea de desarrollo, siempre. Publicar, mergear a `main`, aplicar a producción o migrar datos en vivo son decisiones del humano.
4. **Host.** La regla de arriba manda sobre la de este archivo: el plan aprobado no autoriza mutar el host.
