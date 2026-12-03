Arquitectura de Harness para agentes de desarrollo

1. Objetivo

Diseñar un harness de desarrollo basado principalmente en Pi, que permita trabajar con agentes de IA de forma eficiente, consistente, verificable y progresivamente autónoma.

No se busca instalar o reproducir un framework existente. Se busca combinar las mejores ideas de distintas filosofías y herramientas, adaptándolas a un entorno propio.

El harness debe ser transversal: memoria, skills, subagentes, políticas, recuperación de contexto y verificación no deben depender de un proveedor o herramienta específica.

Prioridades (orden estricto)

1. Alcanzar el resultado esperado.
2. Producir código de calidad según el estándar personal del usuario, no necesariamente convenciones comunes.
3. Minimizar el coste.
4. Maximizar la velocidad.
5. Mantener la seguridad.
6. Aumentar la autonomía.
7. Aprender y mejorar progresivamente, sin contaminar el contexto.

Las decisiones arquitectónicas deben respetar este orden. No sacrificar calidad para reducir tokens, ni introducir complejidad que no produzca una mejora demostrable.

2. Filosofías y fuentes de referencia

2.1. Gentle: Engram, ODD y RDD

Gentle es una de las referencias arquitectónicas principales. No debe reducirse a una colección de herramientas o una capa sobre Pi. Su filosofía establece cómo debe trabajar el agente, conservar conocimiento y demostrar la calidad de sus resultados.

Engram: memoria persistente y contextual

Engram no debe tratarse como un almacén pasivo donde se guarda todo. Debe funcionar como un sistema de conocimiento con políticas explícitas de escritura y recuperación.

Principios:

* Escritura proactiva de conocimiento relevante.
* Guardar decisiones arquitectónicas, convenciones, preferencias, descubrimientos, correcciones y soluciones reutilizables.
* Mantener observaciones concisas, autocontenidas y recuperables.
* Resolver el proyecto o ámbito antes de escribir o recuperar información.
* Evitar mezclar información de proyectos distintos.
* Recuperar primero el contexto reciente y después ampliar la búsqueda según necesidad.
* Recuperar el detalle completo de una observación cuando el resumen no sea suficiente.
* Diferenciar hechos confirmados, hipótesis, decisiones y observaciones.
* Considerar la antigüedad y vigencia del conocimiento.
* Mantener continuidad entre sesiones mediante resúmenes, handoffs y recuperación contextual.
* No guardar información redundante que ya esté correctamente representada en el repositorio.
* No recuperar indiscriminadamente toda la memoria en cada tarea.

Separar conceptualmente:

1. Caché: resultados temporales y reproducibles, con reglas de invalidación.
2. Memoria de sesión: objetivo, estado, decisiones, archivos modificados y pendientes.
3. Memoria episódica: experiencias, errores, correcciones y soluciones.
4. Memoria semántica: hechos confirmados, preferencias y arquitectura.
5. Memoria procedimental: skills y workflows.
6. Instincts: observaciones candidatas sobre patrones de comportamiento.
7. ADRs: decisiones arquitectónicas del proyecto.

Engram debe ser el motor de memoria persistente de referencia, evitando sustituirlo por otra solución sin demostrar una limitación real.

ODD: Organic Driven Development

ODD propone que el proceso de desarrollo sea adaptativo y orgánico. El proceso debe crecer según la complejidad, incertidumbre y riesgo de la tarea.

Principios:

* No imponer planificación formal a tareas triviales.
* Explorar el proyecto antes de modificarlo.
* Determinar si existe autorización para implementar o si el usuario solo solicita análisis, investigación o planificación.
* Identificar incertidumbres reales y resolverlas antes de construir.
* No interrogar al usuario cuando los requisitos ya son suficientemente claros.
* Para tareas sustanciales, generar una especificación o documento de trabajo único.
* Mantener en ese documento requisitos, criterios de aceptación, tareas, decisiones, evidencias y progreso.
* Vincular el estado del trabajo con Engram para permitir su recuperación entre sesiones.
* Delegar tareas con contexto y referencias a las especificaciones originales.
* Implementar por unidades verificables.
* No marcar trabajo como terminado sin evidencia.

La complejidad debe determinarse por la incertidumbre, las dependencias, el riesgo y la dificultad de verificación; no simplemente por el número de archivos o líneas.

ODD debe ser la base del workflow adaptativo.

RDD: Receipt-Driven Development

RDD establece una filosofía de confianza basada en evidencia verificable y autoridad delimitada.

No debe reducirse a una revisión adicional del código.

Principios:

* Evaluar el candidato de cambios que se pretende revisar.
* Congelar o identificar de forma inequívoca la versión del código sometida a revisión.
* Determinar el nivel de revisión según el riesgo.
* Ejecutar verificaciones y revisiones sobre un candidato identificable e inmutable.
* Recopilar evidencias asociadas exactamente a ese candidato.
* Evitar que una aprobación se aplique accidentalmente a cambios posteriores.
* Permitir correcciones acotadas y repetir la verificación cuando sea necesario.
* Mantener un registro verificable de revisiones y resultados.
* Diferenciar aprobación técnica de autorización para ejecutar acciones externas.

La revisión puede aprobar un candidato, pero eso no implica autorización para hacer commit, push, crear un PR, desplegar o ejecutar acciones irreversibles.

RDD debe convertirse en el fundamento del sistema de verificación y confianza del harness.

2.2. Lauren Tan / P Stack / Software Factory

Referencias:

* P Stack: https://youtu.be/4wBVuj2an8E
* All Code Is Slop: https://youtu.be/O_zcc6Xl12g
* Así usa la IA una ingeniera de SpaceX: https://youtu.be/PXd2KzUhDUc
* Entrevista con Matt Pocock y Lauren Tan: https://www.youtube.com/live/MN9dGgmLyso

Ideas fundamentales:

* El proceso puede organizarse en investigación, diseño, construcción, testing, revisión y entrega.
* No todas las tareas necesitan todas las etapas.
* Implementar, probar, detectar errores, corregir y repetir hasta cumplir los criterios.
* Evaluar las skills y agentes con tareas reales.
* Convertir errores recurrentes en guardrails, tests, reglas arquitectónicas o herramientas deterministas.
* Crear feature maps que expliquen dónde vive cada funcionalidad, sus dependencias y cómo probarla.
* Facilitar que el agente obtenga contexto suficiente para trabajar sin supervisión constante.
* Construir una Software Factory donde el camino correcto sea también el más sencillo.
* Utilizar coordinadores para agrupar tareas relacionadas, distribuir trabajo y evitar duplicaciones cuando exista complejidad real.
* Mantener una work queue para acumular observaciones y detectar problemas sistémicos.
* Utilizar quality sampling para evaluar la calidad del sistema sin depender de revisar manualmente cada cambio.
* Escalar la autonomía progresivamente mediante evidencia.

Trust Ladder

Niveles progresivos de autonomía:

1. Asistencia: el agente analiza y propone.
2. Ejecución verificada: implementa y demuestra que funciona.
3. Revisión independiente: otro proceso verifica el resultado.
4. Entrega autónoma reversible: puede completar tareas con rollback disponible.
5. Operación autónoma monitorizada: ejecuta procesos continuos con controles y observabilidad.

La autonomía debe depender del riesgo, la verificabilidad y la reversibilidad.

Inner loop y Outer loop

Inner loop:

* Investigar el repositorio.
* Planificar cuando sea necesario.
* Implementar.
* Verificar.
* Corregir.
* Revisar y entregar.

Outer loop:

* Capturar issues, errores de CI, solicitudes, mensajes y eventos externos.
* Transformarlos en trabajo estructurado.
* Agrupar, priorizar y asignar tareas.
* Permitir que agentes actúen sobre eventos externos con permisos específicos.

El Outer loop puede incorporarse posteriormente; no es requisito para construir el harness inicial.

2.3. Matt Pocock

Referencias: entrevistas y material sobre P Stack, skills y desarrollo asistido por agentes.

Ideas:

* Grill Me: aclarar requisitos, supuestos y ambigüedades antes de construir cuando sea necesario.
* Utilizar vocabularios y glosarios compartidos.
* Documentar decisiones importantes mediante ADRs.
* Crear especificaciones útiles y recuperables.
* Desarrollar skills como procedimientos destilados de experiencias reales.
* Recuperar contexto de sesiones anteriores mediante mecanismos como recall.
* Evitar convertir cada tarea en un interrogatorio.
* Las skills deben describir workflows y criterios, no repetir instrucciones obvias.

2.4. Addy Osmani

Referencia: enfoques de SDLC para desarrollo con agentes.

Ciclo:

1. Define.
2. Plan.
3. Build.
4. Verify.
5. Review.
6. Ship.

Ideas:

* PRDs para features sustanciales.
* Tareas pequeñas y criterios de aceptación.
* Atención a seguridad, rendimiento y mantenibilidad.
* Utilizar las etapas como capacidades disponibles, no como una secuencia obligatoria para toda tarea.

2.5. ECC: Everything Claude Code

Repositorio: https://github.com/affaan-m/ECC

ECC es una colección de patrones y componentes de harness:

* Agents.
* Skills.
* Hooks.
* Rules.
* Commands.
* Scripts.
* Continuous Learning.
* Instincts.
* Memory Vault.
* Security.
* Evals.

Ideas que deben estudiarse y adaptarse:

Continuous Learning

* Analizar sesiones y extraer patrones de trabajo.
* Detectar correcciones y preferencias recurrentes.
* Crear instincts como observaciones candidatas.
* Agrupar evidencia y promover patrones maduros a skills, reglas o guardrails.
* No convertir cada error aislado en una regla permanente.

Hooks

* Ejecutar operaciones deterministas ante eventos específicos.
* Automatizar validaciones, registro, recuperación y limpieza.
* Preferir scripts a llamadas LLM cuando la operación sea determinista.

Memory Vault

* Memoria portable y estructurada.
* Separación entre recuerdos, instrucciones y políticas.
* Los recuerdos son datos de contexto, no autoridad para ejecutar acciones.

Iterative Retrieval

* Permitir que un agente solicite información adicional cuando el contexto recuperado sea insuficiente.
* Limitar los ciclos de recuperación para evitar búsquedas infinitas.

Progressive Disclosure

* Cargar skills y documentos solo cuando sean relevantes.
* Mantener pequeño el contexto permanente.

Herramientas

* Preferir CLI frente a MCP cuando MCP solo envuelve una CLI.
* Utilizar MCP cuando aporte integración o capacidades reales.
* No instalar ECC completo sin inspeccionar cada componente y evaluar su compatibilidad con Pi.

2.6. Ponytail: minimalismo y simplificación

Referencia: https://youtu.be/UvVVATGIm7k

Filosofía:

* Antes de implementar, comprobar si realmente hace falta.
* Buscar funcionalidades existentes y reutilizables.
* Preferir funciones nativas y librerías ya instaladas.
* Evitar dependencias innecesarias.
* Detectar abstracciones sin valor.
* Eliminar dead code, factories innecesarias, interfaces con una sola implementación y servicios excesivos.
* Revisar si los tipos y capas adicionales realmente aportan valor.

Incorporar una skill simplify bajo demanda.

No asumir que las cifras de reducción de tokens anunciadas en videos son resultados reproducibles. Medir el impacto en el entorno real.

2.7. Lauren Tan: calidad y determinismo

La calidad no puede depender únicamente de instrucciones en lenguaje natural.

Jerarquía de controles:

1. Arquitectura y restricciones deterministas.
2. Compilador, tipos, lint y tests.
3. Verificaciones de runtime y E2E.
4. Revisión independiente.
5. Instrucciones y documentación.

Convertir errores recurrentes en controles ejecutables.

El repositorio es la fuente principal de contexto técnico. Evitar que el agente reproduzca deuda técnica o patrones incorrectos.

La verificación puede incluir screenshots, CDP, browser E2E, videos, diagramas, fuzzing y métodos formales cuando sean apropiados.

2.8. Fazt: diseño de skills

Referencia: https://youtu.be/oZTXrgHRi-k

Principios:

* Skills pequeñas.
* Una responsabilidad por skill.
* Procedimientos parametrizados.
* Workflows claros.
* Scripts para operaciones deterministas.
* Evitar mega-skills y grandes packs siempre activos.
* Evaluar las skills con tareas reales.

2.9. Gentle Shell y componentes relacionados

Distinciones:

* Gentle AI: configurador e instalador.
* Gentle Shell: runtime y capa de trabajo sobre Pi.
* Engram: memoria persistente local.
* ODD: filosofía y workflow de desarrollo adaptativo.
* RDD: verificación basada en evidencia.
* GGA: revisión de código y guardian.
* Herdr: gestión de sesiones y entorno de trabajo remoto.

No asumir que todos los componentes son indispensables. Conservar aquellos que aporten valor medible y evitar duplicar capacidades ya presentes en Pi o en otras herramientas.

3. Arquitectura objetivo

La arquitectura debe organizarse en capacidades independientes y transversales.

3.1. Orchestrator

Pi será el orquestador principal.

Responsabilidades:

* Interpretar la intención del usuario.
* Elegir el modo de trabajo.
* Recuperar el contexto necesario.
* Decidir cuándo investigar, planificar, implementar o delegar.
* Coordinar herramientas y subagentes.
* Supervisar la verificación.
* Mantener la responsabilidad final del resultado.

Evitar múltiples orquestadores permanentes que compitan por el control.

3.2. Context Engine

Integrar:

* Engram.
* Memoria de sesión.
* Resúmenes y handoffs.
* Instincts.
* Feature maps.
* ADRs.
* Recuperación contextual.
* Caché.

Principios:

* Recuperación selectiva.
* Aislamiento por proyecto.
* Escritura estructurada.
* Invalidación de información obsoleta.
* No duplicar documentación del repositorio.
* No cargar todo el historial en el contexto.

3.3. Workflow Engine

Skills pequeñas, modulares y bajo demanda.

Skills iniciales sugeridas:

Alta prioridad:

* clarify
* plan
* simplify
* verify
* review
* debug
* research

Bajo demanda:

* attack
* learn
* recall
* design

Las skills deben ser procesos compactos y evaluables.

3.4. Execution Engine

Capacidad de ejecutar trabajo mediante:

* CLI.
* Scripts.
* APIs.
* Herramientas nativas de Pi.
* Subagentes.
* Git worktrees.
* Browser automation.
* CDP y Playwright.
* Automatización de interfaz gráfica cuando no exista API, CLI o acceso DOM viable.

Orden preferido para automatización:

1. API.
2. CLI.
3. DOM, CDP o Playwright.
4. Automatización gráfica mediante clicks y teclado.

Evitar usar automatización visual cuando exista una interfaz más determinista.

3.5. Trust Engine

Implementar RDD como referencia conceptual.

Componentes:

* Lint.
* Format.
* Typecheck.
* Tests unitarios.
* Tests de integración.
* E2E.
* Verificación de runtime.
* Revisión independiente.
* Attack review.
* Evidencias.
* Identificación inmutable del candidato revisado.
* Checkpoints y rollback.
* Políticas de aprobación.

La verificación debe corresponder al riesgo y a los criterios de aceptación.

3.6. Learning and Evaluation Engine

Responsabilidades:

* Analizar correcciones y errores recurrentes.
* Identificar patrones útiles.
* Crear instincts candidatos.
* Promover patrones con evidencia a memoria, reglas, skills o guardrails.
* Evaluar las skills.
* Comparar variantes del harness.
* Detectar regresiones.
* Medir el impacto de los cambios.

No permitir que el sistema modifique automáticamente políticas críticas sin validación.

3.7. Outer Loop

Capacidad futura para integrar:

* GitHub.
* Issues.
* CI.
* Slack.
* Email.
* Eventos externos.
* Alertas.
* Work queues.

No es necesario implementarlo en la primera versión.

4. Modos adaptativos de trabajo

El harness debe elegir dinámicamente uno de tres modos.

Modo 1: Directo

Para tareas claras, pequeñas y de bajo riesgo.

Proceso:

1. Entender la solicitud.
2. Recuperar contexto mínimo.
3. Inspeccionar lo necesario.
4. Implementar.
5. Verificar.
6. Entregar.

Sin planificación formal, documentos ni subagentes innecesarios.

Modo 2: Planificado

Para features, cambios con dependencias o incertidumbre moderada.

Proceso:

1. Clarificar requisitos.
2. Investigar el repositorio.
3. Recuperar memoria relevante.
4. Identificar arquitectura y dependencias.
5. Diseñar la solución.
6. Definir criterios de aceptación.
7. Crear documento de trabajo.
8. Implementar por unidades.
9. Verificar cada unidad.
10. Revisar el resultado.
11. Actualizar el estado y la memoria.

Modo 3: Autónomo complejo

Para debugging difícil, refactors grandes, tareas paralelizables o cambios de alto riesgo.

Proceso:

1. Crear un coordinador temporal.
2. Explorar el problema en paralelo cuando aporte valor.
3. Definir especificaciones y límites.
4. Delegar tareas independientes.
5. Usar worktrees cuando haya modificaciones paralelas.
6. Implementar por unidades.
7. Ejecutar verificación independiente.
8. Realizar revisión adversarial cuando corresponda.
9. Consolidar resultados.
10. Registrar evidencias.
11. Entregar con autoridad delimitada.

No crear equipos permanentes de agentes. Los roles deben existir solo mientras sean necesarios.

5. Subagentes y Software Factory

Roles temporales sugeridos:

* Explorer: explora el repositorio y localiza contexto.
* Researcher: investiga documentación y alternativas.
* Implementer: implementa una unidad concreta.
* Tester: diseña y ejecuta verificaciones.
* Reviewer: realiza revisión independiente.
* Security Reviewer: busca vulnerabilidades y riesgos.
* Coordinator: organiza tareas relacionadas y evita duplicaciones.

Reglas:

* El agente principal conserva la responsabilidad final.
* Delegar solo cuando exista paralelismo real o especialización útil.
* Proporcionar objetivo, contexto, archivos permitidos, restricciones, permisos y formato de evidencia.
* Referenciar las especificaciones originales.
* Evitar que varios agentes modifiquen los mismos archivos.
* Usar Git worktrees para trabajos independientes.
* Comenzar con un máximo de dos subagentes simultáneos.
* Aumentar la concurrencia solo cuando los resultados lo justifiquen.
* Limitar tokens, tiempo, reintentos y presupuesto.
* Evitar swarms y duplicación de implementaciones.

6. Memoria, aprendizaje y mejora continua

Ciclo de aprendizaje:

1. El agente encuentra un error, una corrección o un patrón.
2. Registra una observación.
3. Determina si es específica de la sesión, del proyecto o transversal.
4. Busca evidencia adicional cuando sea necesario.
5. Clasifica el conocimiento como memoria, instinct, ADR, skill, test o guardrail.
6. Evalúa si realmente aporta valor.
7. Versiona el cambio cuando corresponda.
8. Comprueba que no genera regresiones.

Reglas:

* No guardar cada interacción.
* No convertir hipótesis en hechos.
* No duplicar información.
* No crear skills por errores aislados.
* Analizar patrones agrupados.
* Aprender al finalizar tareas relevantes o por lotes.
* Mantener la memoria compacta y recuperable.
* No autoalterar reglas críticas sin evaluación.

7. Seguridad y autonomía

Aplicar permisos según riesgo y reversibilidad.

Bajo riesgo

Ejemplos:

* Lectura.
* Búsqueda.
* Análisis.
* Ejecución de tests.
* Inspección de logs.

Autonomía alta.

Riesgo medio

Ejemplos:

* Modificar código.
* Cambiar configuración local.
* Añadir dependencias.
* Refactorizar.

Autonomía condicionada por alcance, Git, pruebas y checkpoints.

Alto riesgo

Ejemplos:

* Eliminar datos.
* Modificar infraestructura.
* Gestionar secretos.
* Hacer deploy.
* Ejecutar acciones externas irreversibles.

Requiere aprobación o controles explícitos.

Implementar:

* Permisos mínimos.
* Límites de filesystem y red.
* Sandboxes cuando sea necesario.
* Registro de acciones.
* Rollback.
* Separación entre aprobación técnica y autorización operativa.
* Protección contra instrucciones maliciosas en contenido externo.

8. Economía y rendimiento

Optimizar el coste por tarea correctamente terminada, no simplemente los tokens consumidos.

Estrategias:

* Modelo económico para exploración y tareas sencillas.
* Modelo capaz para arquitectura, debugging complejo y revisión crítica.
* CLI y scripts antes que MCP redundantes.
* Contexto selectivo.
* Progressive disclosure.
* Caché de resultados reproducibles.
* Límites de presupuesto y reintentos.
* Escalado de modelo cuando exista evidencia de bloqueo.
* Evitar subagentes si el coste de coordinación supera el beneficio.

Métricas:

* Coste total por tarea.
* Tiempo hasta completar.
* Número de iteraciones.
* Porcentaje de tareas correctamente terminadas.
* Intervenciones humanas.
* Regresiones.
* Tokens de contexto.
* Uso de subagentes.
* Errores de verificación.
* Cumplimiento de los criterios de aceptación.

Métrica principal:

Coste por tarea correctamente terminada que cumple el estándar personal de calidad.

9. Evaluación del harness

No asumir que una arquitectura es mejor por tener más componentes.

Comparar experimentalmente:

1. Pi directo.
2. Pi con instrucciones y reglas.
3. Pi + Engram.
4. Pi + Engram + skills.
5. Pi + skills + subagentes.
6. Harness completo con ODD, RDD y aprendizaje.

Usar tareas reales y comparables.

Medir:

* Calidad del resultado.
* Coste.
* Tiempo.
* Iteraciones.
* Errores.
* Intervenciones.
* Seguridad.
* Consistencia.
* Capacidad de recuperación entre sesiones.

No mantener componentes que añadan complejidad sin aportar mejoras demostrables.

10. Plan de implementación sugerido

Fase 1: Fundamentos

* Inspeccionar Pi y su configuración actual.
* Inspeccionar Gentle Shell, Engram, ODD y RDD.
* Identificar capacidades existentes y duplicaciones.
* Definir límites de responsabilidad.
* Establecer el estándar personal de calidad.
* Diseñar la arquitectura mínima.

Fase 2: Memoria y contexto

* Integrar políticas de escritura y recuperación de Engram.
* Definir separación de memorias.
* Implementar continuidad de sesión.
* Añadir handoffs.
* Evaluar recuperación contextual.
* Establecer reglas de vigencia e invalidación.

Fase 3: Workflow adaptativo

* Implementar los tres modos.
* Crear skills esenciales.
* Incorporar especificaciones y documentos de trabajo para tareas sustanciales.
* Establecer recuperación del estado mediante Engram.

Fase 4: Verificación RDD

* Definir candidatos de revisión identificables.
* Implementar verificaciones automáticas.
* Incorporar revisión independiente.
* Asociar evidencias a versiones concretas.
* Separar aprobación técnica de acciones operativas.
* Añadir rollback y controles.

Fase 5: Subagentes

* Implementar delegación acotada.
* Añadir worktrees.
* Crear roles temporales.
* Limitar concurrencia y presupuesto.
* Evaluar resultados frente a ejecución directa.

Fase 6: Aprendizaje y evaluación

* Implementar extracción de observaciones.
* Introducir instincts.
* Crear evaluaciones de skills.
* Promover patrones validados.
* Medir regresiones y beneficios.

Fase 7: Outer loop

* Integrar eventos externos.
* Crear work queues.
* Añadir coordinación de tareas.
* Automatizar flujos repetitivos con permisos delimitados.

11. Instrucciones para el agente que recibe este documento

Este documento es una base de investigación y diseño, no una orden para implementar todo inmediatamente.

Antes de proponer cambios:

1. Inspecciona el entorno real, las versiones y las herramientas instaladas.
2. Examina la implementación actual de Pi, Gentle Shell, Engram, ODD y RDD.
3. Consulta la documentación y el código fuente cuando sea necesario.
4. Identifica qué capacidades ya existen.
5. Distingue principios filosóficos de funcionalidades concretas.
6. Identifica incompatibilidades y duplicaciones.
7. Comprueba qué componentes de Gentle se pueden reutilizar directamente y cuáles deben adaptarse.
8. No inventes comportamientos ni atribuyas características a herramientas sin evidencia.
9. No propongas migraciones o instalaciones innecesarias.
10. No implementes cambios todavía si no se ha solicitado explícitamente.

El resultado inicial debe ser:

* Arquitectura actual.
* Arquitectura objetivo.
* Mapa de componentes y responsabilidades.
* Comparación de capacidades existentes y faltantes.
* Decisiones arquitectónicas propuestas.
* Riesgos y limitaciones.
* Plan incremental de implementación.
* Evaluación de coste y complejidad.

La solución debe conservar la filosofía de Gentle (Engram, ODD y RDD), combinarla con las prácticas de Software Factory y mantener el minimalismo de Ponytail.

Principio rector: hacer lo mínimo necesario para alcanzar el resultado esperado, conservar el conocimiento útil y demostrar mediante evidencia que el trabajo está correctamente terminado.
