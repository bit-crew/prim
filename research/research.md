

he encontrado otrso videos interezantes sobre el tema que opinas YoutubeTranscriptAPI  https://youtu.be/AnUH-wLTizU?si=QB__dbB4WtQKlXmT, https://youtu.be/438fSpJ-FjE?si=BfiA0hkPA5nL9IKs, https://youtu.be/-NFMsM2y0Vk?si=aBQGWi8clWPjmB22, https://youtu.be/vlfCjWuv4es?si=ykkRYp_1AQbrKDmg, https://youtu.be/cYcYfM9Mvwo?si=vb_KypKZsKuriISh, https://youtu.be/RiaTyJ2POVo?si=_8jnPgk74ZC_u2v-.

Ves qeu aportan algo?

Sí. Estos videos aportan bastante, y algunos cambian decisiones que habíamos planteado para tu harness. Mi conclusión inicial es que hay cuatro aportes importantes: simplificar radicalmente el harness, formalizar el conocimiento del dominio, convertir la Software Factory en un pipeline verificable y utilizar modelos especializados para reducir costes.

No todos merecen implementarse. Algunos son principios arquitectónicos; otros son patrones que conviene probar en Pi.
1. Philipp Schmid: eliminar el 90 % del harness

I deleted 90% of my harness (And It Got Better) · Google DeepMind
Aporte prioritario

Este es probablemente el video más relevante para tus prioridades de coste y simplicidad.

Schmid compara agentes con herramientas especializadas (read, write, edit, planificación, memoria, etc.) frente a un agente que prácticamente solo tiene Bash y acceso al sistema de archivos.

Su experimento muestra que, en su conjunto de aproximadamente 350 tareas, el rendimiento final era parecido, pero el enfoque Bash podía reducir considerablemente las llamadas, tokens y coste por tarea. En algunos casos reporta tareas casi dos veces más económicas.

La explicación es importante: los modelos más capaces pueden encadenar varias operaciones en una sola llamada y escribir scripts que realizan cambios coordinados, en vez de ejecutar una secuencia de operaciones herramienta por herramienta.

Qué incorporaría:

    No crear una herramienta específica para cada operación que el modelo ya puede realizar con Bash.

    Favorecer scripts y operaciones agrupadas.

    Dar acceso al entorno real de trabajo, no solamente a una colección de herramientas pequeñas.

    Mantener herramientas especiales únicamente cuando aporten capacidades que Bash no ofrece, como visualizar imágenes.

    Medir coste por resultado, no solo tasa de éxito.

    Repetir evaluaciones cada vez que se cambia de modelo.

Hay una advertencia: Bash concentrado en una sola herramienta aumenta la importancia de los permisos, sandboxing, inspección de comandos y control de acciones peligrosas.

Mi conclusión: deberíamos revisar el conjunto de herramientas de Pi y eliminar las redundantes. No adoptaría Bash como única herramienta obligatoriamente: usaría una interfaz mínima y capacidades especializadas cuando realmente aporten valor.
2. Frank Coyle: ontologías como guardrails para agentes

Ontologies as Guardrails for Agents · UC Berkeley
Aporte arquitectónico importante

Este video introduce algo que todavía no habíamos contemplado suficientemente: el conocimiento formal del dominio como mecanismo de control de los agentes.

La propuesta combina:

    LLM: razonamiento probabilístico.

    Ontologías: definiciones y relaciones formales.

    Reglas lógicas: restricciones verificables.

    Knowledge Graph: representación de entidades y hechos.

Su planteamiento es que los modelos pueden razonar, pero no son una fuente fiable de verdades estructuradas. Por eso conviene rodearlos de restricciones explícitas.

Presenta una progresión:

1. Taxonomía

Vocabulario, términos, sinónimos y definiciones compartidas.

2. Ontología

Clases, atributos, jerarquías y relaciones.

3. Knowledge Graph

Instancias y hechos concretos relacionados.

4. Guardrails

Reglas y restricciones que pueden comprobarse.

Menciona tecnologías como RDF, RDFS y OWL, que permiten definir relaciones, dominios, rangos, propiedades transitivas e inversas y otras restricciones.
Aplicación a nuestro harness

Esto es particularmente interesante para proyectos grandes o complejos.

Por ejemplo, en un proyecto de Data Engineering podríamos definir:

    Pipeline, Dataset, Table, Column, Job.

    Un pipeline produce datasets.

    Un dataset contiene tablas.

    Una tabla tiene columnas.

    Un job consume y genera datasets.

    Un objeto de Data Vault tiene reglas de identificación y trazabilidad.

El agente podría contrastar sus decisiones con estas relaciones en lugar de depender exclusivamente de documentación dispersa.

No construiría un Knowledge Graph universal para cada proyecto. Introduciría una capa opcional de conocimiento estructurado cuando el dominio, las relaciones y las restricciones lo justifiquen.

La conexión con Engram: Engram almacena experiencias y conocimiento recuperable; una ontología representa conocimiento formal y relaciones válidas. Son complementarios, no sustitutos.
3. Dex Horthy: 12 reglas para una Software Factory

12 Rules for a Software Factory That Doesn't Ship Slop · Factory
Aporte prioritario

Este video profundiza en algo que ya habíamos extraído de P Stack, pero aporta una perspectiva más operacional: una fábrica de software debe diseñarse para evitar que el código mediocre llegue a producción, no simplemente para producir más código.

Las ideas destacables de la transcripción son:

    Evaluar resultados con benchmarks que midan la calidad del código, no solo si pasan los tests.

    No confundir tests aprobados con código de calidad.

    Introducir verificadores y barreras deterministas.

    Mantener la trazabilidad de lo que hizo cada agente.

    Diseñar procesos que detecten errores antes de llegar a revisión.

    No asumir que un reviewer más barato es necesariamente más económico: una revisión incorrecta puede generar más iteraciones y peores resultados.

    Medir la calidad de la fábrica como sistema.

El punto más interesante es que pasar los tests no necesariamente significa que el código sea bueno. Puede haber soluciones que cumplen los casos conocidos, pero introducen deuda, complejidad o fragilidad.
Qué agregaría al diseño

Un conjunto de verificaciones distintas:

Dimensión
	

Qué comprueba

Correctness
	

Cumple requisitos y comportamiento

Regression
	

No rompe funcionalidades existentes

Maintainability
	

Respeta el estándar de calidad

Architecture
	

Mantiene límites y dependencias

Security
	

No introduce vulnerabilidades

Efficiency
	

No introduce complejidad o costes innecesarios

Y una distinción importante: las verificaciones baratas y deterministas deben ocurrir antes de pagar por revisiones LLM.

Esto refuerza RDD: no basta con almacenar una aprobación; hay que definir qué evidencia respalda esa aprobación y qué dimensiones fueron evaluadas.
4. ZazenCodes: una Software Factory con pipeline determinista

Build a Better Software Factory with Claude Code
Aplicación práctica

Este video muestra una implementación concreta que combina un orquestador, subagentes, GitHub Issues, scripts y un pipeline de trabajos.

Su arquitectura tiene varios elementos interesantes:

Etapa
	

Responsabilidad

Intake
	

Evaluar si merece implementarse y determinar el riesgo

Spec
	

Especificar el cambio

Build
	

Implementar

Gate
	

Ejecutar comprobaciones deterministas

Review
	

Revisiones especializadas y paralelas

Approve
	

Determinar si se puede fusionar automáticamente o requiere intervención

La parte que más rescato es el deterministic spine: el flujo general no depende exclusivamente de que un LLM recuerde qué debe hacer. Hay scripts que controlan el avance de los trabajos.

También incorpora:

    Encolado de tareas.

    Procesamiento paralelo.

    Límites de concurrencia.

    Observabilidad por trabajo.

    Historial de decisiones.

    Reintentos y retorno a la etapa de construcción.

    Diferentes niveles de revisión según el riesgo.

Hay una lección importante en el propio ejemplo: un reviewer demasiado débil puede generar falsos positivos y enviar código correcto de nuevo a implementación. Por eso hay que evaluar la calidad del reviewer y no asumir que añadir más agentes mejora el resultado.

Qué incorporaría: la separación entre orquestación probabilística y pipeline determinista. Es una aplicación práctica de ODD y RDD.

No copiaría su dependencia de Claude Code ni su estructura completa de carpetas. Adaptaría el patrón a Pi y a Herdr.
5. Modelos System 1: delegar tareas sencillas a modelos especializados

Video sobre Cloudflare, modelos de decisión y extracción estructurada, incluido en las transcripciones recibidas.

Este enfoque es interesante porque cuestiona que absolutamente todo deba pasar por un LLM de razonamiento general.

La propuesta separa dos tipos de trabajo:

    System 1: operaciones rápidas, especializadas y de bajo coste.

    System 2: razonamiento profundo, planificación y resolución de problemas complejos.

El video presenta dos ejemplos:

Decision models: seleccionar herramientas, clasificar solicitudes y decidir rutas de ejecución.

Extraction models: transformar entradas desestructuradas —mensajes, logs, documentos— en estructuras JSON tipadas.

El ejemplo de Cloudflare utiliza modelos de decisión para reducir una lista de herramientas disponibles y modelos de extracción para identificar información relevante de los logs antes de enviarla al LLM principal.

La ventaja potencial es importante: menos tokens de entrada, menos ciclos de razonamiento y menos llamadas al modelo principal.
Cómo lo aplicaría

Modelo especializado económico

Clasifica, extrae, filtra, normaliza y enruta.

Pi / modelo de razonamiento

Analiza, decide, planifica y ejecuta el trabajo complejo.

Validación determinista

Comprueba el resultado y aplica restricciones.

Casos posibles:

    Clasificar la dificultad de una tarea.

    Extraer errores relevantes de logs grandes.

    Clasificar memorias antes de almacenarlas en Engram.

    Detectar si una consulta necesita memoria episódica o semántica.

    Seleccionar herramientas adecuadas.

    Extraer criterios de aceptación de un issue.

No debemos asumir que un modelo System 1 es siempre fiable. Sus salidas deben validarse con schemas y reglas deterministas. Tampoco conviene añadir un modelo adicional si el coste de la llamada supera el ahorro que genera.
6. Lydia Hallie: repensar las mejores prácticas para agentes autónomos

Rethinking Claude Code Best Practices · Anthropic
Aporte prioritario

Este video complementa muy bien Gentle y RDD. La idea central es que, conforme los modelos mejoran, las responsabilidades que antes asumía el desarrollador deben trasladarse al modelo, al harness o al entorno.

Su arquitectura tiene cuatro capas:

Capa
	

Responsabilidad

Modelo
	

Entender intención, implementar y corregir

Harness
	

Orquestar, aplicar políticas y ejecutar hooks

Entorno
	

Limitar filesystem, red, secretos y procesos

Verificación
	

Tests, CI, revisión independiente y evidencias

Tres ideas especialmente importantes:

1. Las instrucciones deben adelgazar.

Mantener únicamente información que el agente no pueda deducir del repositorio. Demasiadas reglas pueden interferir con modelos más capaces y provocar llamadas innecesarias.

2. Permisos y sandbox no son lo mismo.

Una regla de permisos puede evitar que se invoque una herramienta, pero no necesariamente controlar los efectos secundarios de un script o sus procesos hijos. Para eso hace falta aislamiento a nivel del sistema operativo.

3. Verificación durante el trabajo, no solamente al final.

Cada unidad debe tener criterios de aprobación. Hooks y CI deben impedir que una tarea se considere terminada cuando falla una comprobación obligatoria.

También propone separar el orquestador de los implementadores: el primero decide, distribuye y evalúa; los segundos ejecutan.

Mi conclusión: es una de las mejores referencias para implementar la autonomía de forma segura. Refuerza RDD, pero aporta una distinción especialmente valiosa entre permisos, aislamiento y verificación.
7. Cómo encajan todos los videos

Esta es la síntesis que incorporaría a nuestra arquitectura:

Referencia
	

Aporte diferencial
	

Decisión

Gentle
	

Engram, ODD, RDD
	

Fundamento arquitectónico

Philipp Schmid
	

Harness mínimo, Bash y eficiencia
	

Simplificar herramientas

Frank Coyle
	

Ontologías y restricciones formales
	

Conocimiento estructurado opcional

Dex Horthy
	

Calidad y evaluación de Software Factory
	

Verificación multidimensional

ZazenCodes
	

Pipeline determinista y observabilidad
	

Implementar spine determinista

Lydia Hallie
	

Autonomía, sandbox y verificaciones incrementales
	

Fortalecer seguridad

System 1 / Cloudflare
	

Decisión y extracción especializadas
	

Optimizar coste y latencia

Lauren Tan
	

Feedback loops, evals y guardrails
	

Mejora continua

ECC
	

Hooks, instincts y memoria
	

Adaptar componentes útiles

Ponytail
	

Simplificación radical
	

Eliminar complejidad innecesaria
8. Arquitectura que propondría ahora

Hay una evolución respecto a nuestro diseño anterior: ya no organizaría el harness principalmente alrededor de la cantidad de motores o herramientas. Lo organizaría alrededor de conocimiento, ejecución, confianza y eficiencia.
Harness objetivo

1. Knowledge Layer

Engram · Políticas de escritura y recuperación · ODD · ADRs · Ontologías opcionales · Feature maps

2. Orchestration Layer

Pi · Modos adaptativos · Coordinador · Selección de modelos · Gestión de contexto

3. Execution Layer

Bash · CLI · Scripts · APIs · Skills · Subagentes · Worktrees

4. Trust Layer

RDD · Guardrails · Sandbox · Tests · CI · E2E · Review independiente · Evidencias

5. Learning Layer

Instincts · Agent evals · Skill evals · Feedback loops · Quality sampling

TRANSVERSAL

Cost & Performance: selección de modelos, caché, llamadas agrupadas, límites y métricas de coste por resultado.
9. Qué cambiaría concretamente de nuestro plan

No implementaría todos los conceptos a la vez. Haría estos ajustes:

Prioridad
	

Cambio

Muy alta
	

Auditar y reducir las herramientas de Pi

Muy alta
	

Aplicar las políticas reales de Engram

Muy alta
	

Implementar ODD y modos adaptativos

Muy alta
	

Incorporar RDD con evidencias y candidatos identificables

Alta
	

Crear pipeline determinista con hooks y scripts

Alta
	

Implementar sandbox y permisos por riesgo

Alta
	

Evaluar la calidad de los reviewers

Media
	

Experimentar con modelos especializados de extracción y decisión

Media
	

Crear ontologías para proyectos que lo necesiten

Media
	

Incorporar Software Factory y procesamiento de issues

Posterior
	

Outer loop y coordinación de múltiples trabajos autónomos
10. Mi conclusión

Hay tres ideas que considero especialmente importantes para el proyecto:

Primera: menos harness, más capacidad real del modelo. Schmid demuestra por qué debemos cuestionar cada herramienta, instrucción y capa que añadimos. El harness no debe convertirse en una carga para el modelo.

Segunda: la autonomía requiere infraestructura determinista. Lydia Hallie, Dex Horthy y Lauren Tan refuerzan que no se debe confiar la seguridad y calidad únicamente a instrucciones o a la inteligencia del agente.

Tercera: memoria y conocimiento no son lo mismo. Engram resuelve la continuidad de experiencias y conocimiento recuperable. Las ontologías pueden expresar reglas y relaciones formales del dominio. Ambas cosas pueden coexistir sin necesidad de construir un complejo sistema de embeddings y grafos desde el principio.

Mi recomendación es mantener Gentle como fundamento filosófico, tomar de P Stack y Software Factory sus mecanismos de ingeniería, y aplicar el minimalismo de Schmid para que el resultado no termine siendo un framework innecesariamente grande.

La métrica que debe decidir qué se queda es el coste de producir un resultado correcto, mantenible y verificable según tu estándar.

Los videos son experiencias y propuestas de sus autores, no benchmarks comparables entre sí. En particular, las mejoras de coste y rendimiento habría que reproducirlas con tus tareas y modelos antes de tomar decisiones definitivas.
Puedes darme una review completo de todas las fuentes de del proyecto todas las que te he compartido, con colcusiones, referenciasl a videos, repositoris, etc, qeuiro guardar toda est aainvestigación en un markdown, no importa lo larga qeu quede pero qeu este bien completa con todos los conceptos y pruebas importaantes
from pathlib import Path

content = r"""# Investigación consolidada: arquitectura de harness para agentes de desarrollo

**Documento de investigación y decisiones — 10 de diciembre de 2026**

## Propósito

Consolidar las fuentes compartidas y revisadas durante la investigación sobre harnesses de agentes de desarrollo, memoria persistente, workflows, software factories, subagentes, verificación, autonomía y optimización de costes.

El documento sirve como:
- Registro de fuentes y referencias.
- Revisión crítica de las ideas y evidencias importantes.
- Base conceptual para diseñar un harness propio sobre Pi.
- Contexto transferible a otro agente para continuar la investigación o implementar el sistema.

No es una especificación cerrada ni una orden para instalar todas las herramientas mencionadas. Las propuestas se deben validar en el entorno real y con tareas representativas.

---

# 1. Resumen ejecutivo

La conclusión general de la investigación es que un harness eficaz no se construye acumulando herramientas, prompts, agentes y automatizaciones. Se construye haciendo que el agente pueda:

1. Entender correctamente la intención y el estado del proyecto.
2. Recuperar el conocimiento necesario sin cargar todo el historial.
3. Elegir el proceso mínimo adecuado para la tarea.
4. Ejecutar con herramientas suficientes, pero sin interfaces redundantes.
5. Verificar su resultado mediante evidencia independiente y reproducible.
6. Respetar límites de seguridad, permisos y autoridad.
7. Aprender de errores y correcciones sin contaminar su contexto.
8. Medir si cada componente mejora realmente el coste por resultado correcto.

La investigación converge en cinco grandes principios:

- **Gentle (Engram, ODD y RDD):** continuidad de conocimiento, desarrollo adaptativo y revisión basada en evidencia.
- **Lauren Tan / P Stack / Software Factory:** entorno de ingeniería confiable, feedback loops, guardrails deterministas y autonomía progresiva.
- **Philipp Schmid:** simplificar el harness y reducir el coste operativo de las interacciones con el modelo.
- **Lydia Hallie y Dex Horthy:** trasladar responsabilidades desde la supervisión humana hacia el modelo, el harness y el entorno, manteniendo controles deterministas.
- **Frank Coyle:** cuando el dominio lo exige, complementar el razonamiento probabilístico con vocabularios, ontologías, relaciones y restricciones formales.

La arquitectura objetivo no debería ser una mega-plataforma ni un swarm permanente. Debería ser un sistema adaptativo, con Pi como orquestador principal, Engram como memoria persistente, workflows inspirados en ODD, verificación inspirada en RDD, herramientas mínimas y capacidades especializadas activadas bajo demanda.

## Prioridades del proyecto

Orden estricto definido por el usuario:

1. Alcanzar el resultado esperado.
2. Producir código de calidad adaptado al estándar personal del usuario, no necesariamente a la convención más común.
3. Minimizar el coste.
4. Maximizar la velocidad.
5. Mantener la seguridad.
6. Aumentar la autonomía.
7. Aprender y mejorar progresivamente, sin llenar o contaminar el contexto.

La métrica principal debe ser:

> **Coste total por tarea correctamente terminada, verificada y conforme al estándar de calidad esperado.**

No optimizar tokens, velocidad o cantidad de PRs de forma aislada.

---

# 2. Inventario de fuentes compartidas

Se distinguen tres categorías:

- **Fuente primaria:** repositorio, documentación oficial o charla del autor.
- **Análisis secundario:** video o artículo que explica, compara o interpreta una herramienta o filosofía.
- **Referencia contextual:** proyecto o herramienta mencionado en una fuente, pero que no se ha investigado en profundidad.

## 2.1. Videos iniciales: workflows, skills y filosofía de ingeniería

### 1. P Stack: How a Cursor Engineer Ships Code With AI — Eric Tech

https://youtu.be/4wBVuj2an8E

Explica los workflows y skills de Lauren Tan / P Stack. Organiza el trabajo en etapas: planificación, diseño, construcción, testing, entrega y mantenimiento.

Ideas:
- Investigar primero el código existente (brownfield).
- Separar entender cómo funciona algo de entender por qué funciona así.
- Usar investigación y diseño antes de cambios complejos.
- Comparar alternativas de diseño con varios modelos cuando exista incertidumbre relevante.
- Implementar con TDD y prácticas de ingeniería.
- Verificar el comportamiento real mediante E2E.
- Revisar y limpiar el diff antes de entregar.
- Utilizar skills para procedimientos recurrentes, no como instrucciones genéricas permanentes.

Es una explicación secundaria de P Stack, no la fuente canónica de cada skill.

### 2. All Code Is Slop (Except Mine) — Lauren Tan

https://youtu.be/O_zcc6Xl12g

Charla de Lauren Tan en AI Engineer CODE 2026.

Tesis principal: el trabajo del ingeniero es mantener o mejorar la calidad del código mientras aumenta drásticamente la productividad con agentes. El camino no es confiar ciegamente en el modelo, sino mejorar el entorno en el que trabaja.

Ideas:
- Pirámide invertida de confianza.
- Arquitectura, APIs, tipos y restricciones como controles deterministas.
- Lint, compilador y tests para impedir patrones incorrectos.
- Verificación de runtime y formal.
- Skills, instrucciones y comentarios solo para aspectos que requieren juicio.
- El código existente es uno de los inputs más importantes del agente.
- La deuda técnica y los antipatrones se replican porque el modelo los interpreta como patrones establecidos.
- Convertir correcciones recurrentes en reglas ejecutables, no añadir siempre más texto a `AGENTS.md`.

La charla menciona cifras de throughput y calidad de su equipo. Deben entenderse como resultados de un entorno concreto, no como una garantía general.

### 3. Así usa la IA una ingeniera de SpaceX — ConquerAI

https://youtu.be/PXd2KzUhDUc

Resumen de una entrevista con Lauren Tan.

Tres mecanismos destacados:

**Feedback loops**
- El agente implementa.
- Ejecuta tests o interactúa con la aplicación.
- Observa el resultado.
- Corrige y repite hasta cumplir la intención.

**Agent evals**
- Analizar errores y correcciones.
- Convertir patrones repetidos en skills, tests o controles.
- Evaluar si las skills realmente mejoran el resultado.

**Guardrails**
- Restricciones que el agente no puede eludir mediante una instrucción distinta.
- Arquitectura, lint, tipos, tests y permisos.

También presenta:
- Control Glass para automatización de interfaz gráfica.
- Feature maps que explican dónde está una funcionalidad y cómo probarla.
- Reproducción autónoma de bugs.
- Diferencia entre código correcto y código de calidad.

### 4. LIVE: Poteto (creator of pstack) on shipping 1,000's of PR's a month at SpaceX — Matt Pocock

https://www.youtube.com/live/MN9dGgmLyso

Entrevista extensa entre Matt Pocock y Lauren Tan.

Conceptos importantes:
- Trust Ladder.
- Inner loop y Outer loop.
- Coordinadores y agentes especializados.
- Work queues.
- Captura y agrupación de observaciones.
- Contexto suficiente para que los agentes trabajen sin microgestión.
- Verificación como condición para escalar autonomía.
- Quality sampling.
- Recuperación de contexto entre sesiones.
- Aprendizaje a partir de intervenciones y correcciones.
- Autonomía basada en reversibilidad y evidencia.

La entrevista es especialmente importante para comprender que una software factory no consiste simplemente en ejecutar muchos agentes en paralelo. Necesita coordinación, límites, memoria de trabajo y verificación.

### 5. Pocock vs Pstack vs Osmani: Which Skill Pack Wins? — Rob Shocks

https://youtu.be/sU9MW8Ycq2M

Comparación secundaria de tres enfoques:

- Matt Pocock: clarificación, Grill Me, vocabulario, planificación y contexto.
- Lauren Tan / P Stack: investigación profunda, diseño, paralelismo, construcción y verificación.
- Addy Osmani: ciclo SDLC más tradicional: define, plan, build, verify, review, ship.

Conclusión útil:
- Los packs resuelven problemas diferentes.
- No es conveniente instalar todos en todos los proyectos.
- Las skills son procesos y criterio destilados en Markdown.
- El workflow debe seleccionarse según el tipo de tarea.

### 6. Claude Code Cuts Token Usage by 94% | Here's Why — Eric Tech / Ponytail

https://youtu.be/UvVVATGIm7k

Explica la filosofía de simplificación asociada a Ponytail.

Principios:
- ¿Realmente hace falta construir esta funcionalidad?
- ¿Ya existe algo equivalente?
- ¿Podemos reutilizar componentes?
- ¿Existe una función nativa o una librería ya instalada?
- ¿Estamos creando abstracciones innecesarias?
- ¿Podemos resolverlo con menos código y menos dependencias?

Incluye auditorías de simplificación y refactorización.

**Límite de evidencia:** el porcentaje de reducción anunciado en el título es una afirmación del video. No debe tomarse como resultado universal ni como benchmark independiente.

### 7. Así creo skills de IA que realmente uso todos los días (7 tips) — Fazt

https://youtu.be/oZTXrgHRi-k

Ideas:
- Skills pequeñas y reutilizables.
- Una responsabilidad por skill.
- Instrucciones concretas y parametrizadas.
- Procedimientos que puedan repetirse.
- Automatizar con scripts cuando la operación sea determinista.
- No crear skills gigantes que mezclen demasiadas responsabilidades.
- Reutilizar workflows en distintos modelos y herramientas.

El video contiene también promoción de servicios externos; esa parte no es evidencia sobre diseño de harness.

### 8. MiniMax M3.1 Flash — análisis de modelo y plan de código

https://youtu.be/pJ92bxQj36A

Video sobre MiniMax M3.1 Flash y su uso para programación con agentes.

Ideas relevantes:
- En un agente de programación hay múltiples llamadas por tarea: lectura, edición, comandos, tests y correcciones.
- El caching de contexto puede cambiar mucho el coste real.
- La evaluación debe considerar tareas de repositorios existentes, no solo generación aislada.
- Un modelo económico puede ser adecuado para trabajo repetitivo y tareas de programación acotadas.

**Límite de evidencia:** precios, planes, cuotas y benchmarks citados en el video son históricos y deben verificarse antes de tomar decisiones actuales. No utilizar cifras comerciales del video como precios vigentes.

### 9. 5 herramientas open source que cambiarán tu flujo de trabajo — Fazt

https://youtu.be/pDN4zR8blwM

Menciona herramientas y proyectos del entorno de desarrollo:
- Zed.
- WezTerm.
- Obsidian.
- Raspberry Pi.
- OpenClaw.

La lección relevante no es instalar todos esos programas. Es priorizar herramientas abiertas, configurables, hackeables y adaptables al flujo real.

Para el harness:
- No cambiar editor o terminal por moda.
- Obsidian puede servir como interfaz de documentación, pero no debe duplicar innecesariamente la memoria persistente.
- OpenClaw representa otro tipo de agente persistente, no un reemplazo automático de Pi.
- Mantener la arquitectura ligera.

### 10. Dejé de pagar 4 suscripciones de IA por ESTOS repos — Fazt

https://youtu.be/5JJgfcJxyyg

Muestra proyectos como:
- Archify: convertir código o ideas en diagramas navegables.
- Omniroute: routing entre proveedores/modelos.
- Herdr: gestión y visualización de sesiones/agentes.
- Orca y otros proyectos de herramientas para agentes.
- Otros proyectos de infraestructura y desarrollo asistido por IA.

Aplicación:
- Herdr ya forma parte del entorno del usuario y debe evaluarse como interfaz/gestor de sesiones, no sustituirse sin motivo.
- Archify puede ayudar con documentación visual y arquitectura.
- Omniroute solo tiene sentido si el routing multi-provider aporta ahorro o resiliencia medible.
- No añadir una segunda capa de observabilidad o gestión si Herdr y Pi ya resuelven esa necesidad.
- Revisar compatibilidad, mantenimiento y seguridad antes de instalar.

## 2.2. Videos añadidos posteriormente: nuevas ideas sobre harness y software factories

### 11. I deleted 90% of my harness (And It Got Better) — Philipp Schmid, Google DeepMind

https://youtu.be/AnUH-wLTizU

Experimento que compara harnesses con herramientas especializadas frente a un agente con una herramienta principal Bash.

Ideas:
- Las herramientas finas pueden aumentar turnos y tokens.
- Un modelo capaz puede agrupar operaciones en una sola llamada.
- Bash permite scripts, pipelines, búsquedas y ediciones coordinadas.
- El agente puede invocarse a sí mismo desde el entorno si el diseño lo permite.
- No necesariamente se requieren herramientas separadas de planificación, memoria o edición si el sistema de archivos y los scripts ya cubren esos usos.
- La calidad puede ser similar mientras el coste por tarea cambia.
- Evaluar tokens, llamadas, latencia y coste, no solo tasa de éxito.

El ponente muestra un conjunto propio de aproximadamente 350 tareas y comparaciones de harnesses. Los resultados no demuestran que Bash sea siempre mejor: son evidencia experimental de que hay que probar la complejidad real del harness.

**Decisión:** auditar las herramientas de Pi y eliminar redundancias. Mantener capacidades especializadas cuando aporten valor que Bash no ofrece, por ejemplo entrada visual de imágenes o interfaces seguras de alto nivel.

### 12. Ontologies as Guardrails for Agents — Frank Coyle, UC Berkeley

https://youtu.be/438fSpJ-FjE

Propone complementar agentes probabilísticos con estructuras lógicas y conocimiento formal.

Conceptos:
- Neurosymbolic AI: razonamiento probabilístico dentro, restricciones lógicas fuera.
- Taxonomía: vocabulario, términos y sinónimos compartidos.
- Ontología: clases, jerarquías, propiedades y relaciones.
- Knowledge Graph: entidades y hechos concretos.
- Guardrails: reglas que pueden comprobarse sobre el modelo de dominio.

Tecnologías mencionadas:
- RDF.
- RDFS.
- OWL.
- Schema.org.
- FOAF.
- SKOS.
- Knowledge Graphs.
- Provenance.

Ejemplos:
- Definir clases y subclases.
- Definir dominio y rango de relaciones.
- Propiedades transitivas e inversas.
- Identidad de entidades.
- Reglas de consistencia.

Aplicación:
- Proyectos con dominios complejos.
- Data Engineering.
- Sistemas empresariales.
- Modelos de datos, entidades, pipelines, contratos y relaciones.
- Agentes que necesitan respetar invariantes de negocio.

**Decisión:** incorporar ontologías como capacidad opcional por proyecto. No construir un grafo universal de conocimiento para todo el harness. Engram y las ontologías resuelven problemas diferentes.

### 13. 12 Rules for a Software Factory That Doesn't Ship Slop — Dex Horthy, Factory

https://youtu.be/-NFMsM2y0Vk

Presenta la Software Factory como buena ingeniería de software con agentes en el paso de construcción, no como una categoría mágica de producto.

Conceptos:
- Forward pressure: introducir trabajo en el sistema.
- Back pressure: testing, review, CI, lint y otras barreras que evitan que trabajo defectuoso avance.
- Planificar lo suficiente antes de construir.
- No sobreplanificar: hay decisiones que solo pueden resolverse al interactuar con el código.
- Mantener comprensión del sistema.
- Modelos pueden introducir degradación o patrones de baja calidad a lo largo del tiempo.
- Evaluar código más allá de si pasa los tests.
- Reglas de lint y arquitectura para bloquear patrones no deseados.
- Feature flags y experimentación controlada.
- Evals continuas.
- Unificar planes, specs, decisiones y código en un mismo entorno de trabajo.
- La revisión humana sigue teniendo valor.

**Slop Code Bench:** el video menciona un benchmark de calidad de código todavía lejos de estar saturado, con puntuaciones bajas incluso para modelos avanzados. La conclusión no es que los modelos no sirvan, sino que el éxito en tareas o tests convencionales no garantiza buen diseño, mantenibilidad o evolución de un codebase.

Las cifras y resultados del benchmark deben consultarse en su paper y versión concreta antes de utilizarlos como métrica definitiva.

### 14. Rethinking Claude Code Best Practices — Lydia Hallie, Anthropic

https://youtu.be/vlfCjWuv4es

Explica cómo cambian las prácticas cuando los modelos pueden trabajar durante más tiempo, verificar resultados y coordinar sesiones.

Principios:
- Los modelos más capaces necesitan menos instrucciones obvias.
- Las reglas permanentes deben conservar información que el agente no puede inferir del repositorio.
- Exceso de instrucciones puede distraer y empeorar el rendimiento.
- La supervisión humana puede trasladarse al modelo, al harness o al entorno.
- Los permisos no sustituyen al sandbox.
- Una herramienta autorizada puede ejecutar scripts con efectos secundarios no visibles en la llamada inicial.
- El sistema operativo debe restringir archivos, red, directorios y procesos cuando sea necesario.
- Verificar durante la ejecución, no solo al final.
- Hooks pueden ejecutar checks obligatorios.
- CI debe aplicar las mismas comprobaciones independientemente del agente que produjo el cambio.
- Un reviewer debe tener contexto fresco e independencia respecto del implementador.
- La cantidad de revisión humana depende del riesgo.
- El orquestador puede coordinar sesiones y evaluar resultados, mientras los workers implementan.

**Decisión:** reforzar el modelo de seguridad por capas: permisos, sandbox, entorno aislado, verificaciones y CI.

### 15. Why Cloudflare Became a Neolab — Michelle Chen, Cloudflare

https://youtu.be/cYcYfM9Mvwo

Presenta la combinación de modelos especializados de decisión y extracción con LLMs de razonamiento.

Conceptos:
- System 1: decisiones rápidas y tareas especializadas.
- System 2: razonamiento general y profundo.
- Decision models: seleccionar rutas, herramientas o acciones.
- Extraction models: extraer información estructurada de texto, logs y entradas desordenadas.
- Reducir la cantidad de contexto enviado al modelo principal.
- Utilizar modelos pequeños para tareas de alto volumen y baja complejidad.
- Reservar el LLM general para decisiones que realmente necesitan razonamiento.

Ejemplos del video:
- Seleccionar un subconjunto de herramientas de una lista extensa.
- Extraer identificadores y campos de un issue.
- Extraer errores relevantes de cientos de líneas de logs.
- Enviar al LLM principal solo la información importante.

**Decisión:** evaluar modelos especializados para clasificación, extracción y routing. No asumir que cualquier modelo System 1 es fiable; validar esquemas y resultados. Medir el coste adicional de las llamadas.

### 16. Build a Better Software Factory with Claude Code — ZazenCodes

https://youtu.be/RiaTyJ2POVo

Implementación demostrativa de una Software Factory con GitHub Issues, subagentes y scripts deterministas.

Pipeline:
1. Intake.
2. Spec.
3. Build.
4. Gate.
5. Review.
6. Approve.
7. PR y merge según política.

Elementos:
- Intake evalúa alcance, riesgo y si hace falta información humana.
- Spec documenta el trabajo.
- Builder implementa.
- Gate ejecuta verificaciones deterministas.
- Reviewers especializados revisan en paralelo.
- Un fallo puede regresar el trabajo al builder.
- Approver decide si necesita intervención humana.
- Scripts controlan la cola y los estados.
- Dashboard muestra progreso y evidencias.
- Se limita la concurrencia.

Lección:
- La orquestación debe tener una columna vertebral determinista.
- El LLM no debe ser el único responsable de recordar el orden de los pasos.
- Observabilidad por trabajo ayuda a depurar el sistema.
- Un reviewer de menor capacidad puede generar falsos positivos y más iteraciones.
- La aprobación técnica y la autorización para fusionar deben ser decisiones distintas.

---

# 3. Repositorios, herramientas y documentación técnica

## 3.1. Repositorio del proyecto del usuario

**Prim / harness**

https://github.com/bit-crew/prim/tree/main/harness

Este es el repositorio de trabajo compartido por el usuario para contextualizar la investigación.

Durante la revisión actual se pudo recuperar el README raíz de `bit-crew/prim`, cuyo objetivo general describe Prim como un núcleo operativo self-service, soberano y provisionado en cuentas propias, con datos, servicios, identidad, permisos y una capa de IA.

La consulta de archivos `harness/README.md`, `harness/AGENTS.md` y `harness/package.json` en la rama por defecto devolvió 404. Por tanto, esta investigación no debe interpretarse como una auditoría del código interno actual de `harness`. La ruta compartida debe inspeccionarse de nuevo en el repositorio y ref correctos antes de implementar.

README raíz:
https://github.com/bit-crew/prim/blob/main/README.md

## 3.2. Gentle AI, Gentle Shell y Engram

### Gentleman Programming

https://gentlemanprogramming.com/

Proyecto y ecosistema del que forman parte Gentle AI, Gentle Shell y Engram.

### Gentle AI

https://github.com/Gentleman-Programming/gentle-ai

Configuración, políticas, integración y distribución de componentes para agentes de programación.

Documentación útil:
- README: https://github.com/Gentleman-Programming/gentle-ai/blob/main/README.md
- Usage / ODD: https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/usage.md
- Organic RDD: https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/architecture/organic-rdd.md
- Review integration: https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/review-integration.md

### Gentle Shell

https://github.com/Gentleman-Programming/gentle-shell

Runtime/workspace Pi-native. Integra sesiones, agentes paralelos, tareas, diffs, permisos, review y workflow ODD.

Referencias técnicas:
- README: https://github.com/Gentleman-Programming/gentle-shell
- ODD y referencia técnica: revisar directorio `docs/` y `odd/`.
- Delegated verification: https://github.com/Gentleman-Programming/gentle-shell/blob/main/docs/delegated-verification.md
- Orchestrator verification: https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator-verification.md
- Orchestrator: https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator.md

### Engram

https://github.com/Gentleman-Programming/engram

Sistema de memoria persistente para agentes de desarrollo. Go, SQLite y FTS5; expone capacidades por CLI, MCP, HTTP API y TUI.

Documentación:
- README: https://github.com/Gentleman-Programming/engram
- Technical reference: https://github.com/Gentleman-Programming/engram/blob/main/DOCS.md
- Pi plugin: https://github.com/Gentleman-Programming/engram/blob/main/plugin/pi/README.md

### Pi

https://github.com/badlogic/pi-mono

Runtime/orquestador que el proyecto considera como base.

### Herdr

Herramienta de gestión de sesiones y agentes mencionada en la investigación y utilizada por el usuario. Aparece también en el video de Fazt sobre repositorios de agentes. Debe conservarse mientras aporte gestión remota/visual sin duplicar las responsabilidades de Pi o Gentle Shell.

No se fija aquí una URL de repositorio porque no se estableció una referencia canónica en las fuentes compartidas.

## 3.3. ECC — Everything Claude Code

Repositorio compartido:

https://github.com/affaan-m/ecc

ECC es un conjunto amplio de componentes para harnesses:
- Agents.
- Skills.
- Hooks.
- Rules.
- Commands.
- Scripts.
- Continuous Learning.
- Instincts.
- Memory.
- Security.
- Evals.
- Subagent orchestration.
- Parallelization.

Conceptos que interesan:
- Continuous Learning: extraer patrones de sesiones.
- Instincts: observaciones pequeñas con confianza/madurez.
- Promoción de patrones a reglas o skills cuando exista evidencia.
- Hooks para operaciones deterministas.
- Memory Vault.
- Progressive Disclosure.
- Iterative Retrieval.
- Seguridad y sanitización.
- Evaluación de agentes y skills.
- Git worktrees para paralelismo.

ECC debe utilizarse como catálogo de patrones, no como pack que se instala completo sin análisis.

## 3.4. P Stack

Videos y análisis compartidos:
- https://youtu.be/4wBVuj2an8E
- https://youtu.be/O_zcc6Xl12g
- https://youtu.be/PXd2KzUhDUc
- https://youtu.be/MN9dGgmLyso

La referencia original se presenta como plugin/workflows de Lauren Tan para Cursor. Las copias o ports de terceros no deben confundirse con el repositorio original. Si se estudia una implementación, verificar su procedencia, licencia y diferencias respecto del upstream.

## 3.5. Proyectos adyacentes

Mencionados en videos o conversaciones:
- Archify: diagramas y mapas visuales del código.
- Omniroute: routing de modelos/proveedores.
- Orca: visualización/gestión de agentes.
- OpenClaw: agentes persistentes y automatización.
- Gentleman.Dots: configuración de entorno.
- Zed: editor.
- WezTerm: terminal.
- Obsidian: notas/documentación.
- Control Glass: automatización de UI.
- Slop Code Bench: benchmark de calidad de código.
- Bombadil: property-based UI testing mencionado en el contexto de la charla de Lauren.

Estos elementos no son requisitos de la arquitectura. Su adopción debe justificarse por una capacidad concreta que no esté resuelta.

---

# 4. Análisis de Gentle: el fundamento conceptual

Gentle es la referencia más importante para la filosofía operativa del harness. No debe resumirse como “Pi con memoria y subagentes”.

Sus tres fundamentos son:

1. Engram: continuidad del conocimiento.
2. ODD: continuidad y estructura adaptativa del trabajo.
3. RDD: confianza basada en evidencia sobre un candidato concreto.

## 4.1. Engram: memoria con protocolo de escritura y recuperación

Engram no debe utilizarse como un almacén indiscriminado de transcripciones.

Su modelo es memoria curada, persistente, indexada y recuperable por proyecto.

### Arquitectura técnica

- Go.
- SQLite.
- FTS5 para búsqueda full-text.
- Índices y metadatos.
- CLI.
- MCP.
- HTTP API.
- TUI.
- Integración con varios agentes, incluido Pi.

### Búsqueda textual

La búsqueda primaria documentada es FTS5, no una dependencia obligatoria de embeddings vectoriales.

La documentación técnica describe:
- Búsqueda sobre título, contenido, nombre de herramienta, tipo y proyecto.
- Filtros por proyecto, scope y tipo.
- Modo `all` o `any`.
- Normalización que permite coincidencias sin distinguir acentos.
- Trigram matching para coincidencias parciales a partir de tres caracteres.
- Fallback para consultas cortas.
- Formato compacto de respuesta.
- Recuperación completa por ID.

No asumir un algoritmo concreto de ranking como BM25 sin verificar la implementación exacta de la versión instalada. FTS5 es el mecanismo de búsqueda documentado; la configuración de ranking puede variar.

### Política de recuperación

Patrón progresivo:

1. `mem_current_project`: confirmar proyecto y origen de resolución.
2. `mem_context`: recuperar contexto reciente de sesión.
3. `mem_search`: encontrar observaciones relevantes.
4. `mem_timeline`: recuperar contexto cronológico alrededor de una observación.
5. `mem_get_observation`: recuperar el contenido completo.

No cargar todas las memorias al iniciar cada tarea.

### Política de escritura

Guardar conocimiento duradero:
- Decisiones.
- Bugs resueltos.
- Descubrimientos.
- Convenciones.
- Configuraciones.
- Preferencias persistentes.
- Restricciones del usuario.
- Soluciones que probablemente se reutilizarán.
- Handoffs de sesión.

No guardar:
- Cada turno.
- Dumps de herramientas.
- Logs completos sin síntesis.
- Información redundante con el repositorio.
- Hipótesis como hechos.
- Datos sensibles que no deban persistir.

Formato de observación útil:

```text
What:
Qué se descubrió o cambió.

Why:
Por qué importa.

Where:
Archivos, componentes o partes del sistema afectados.

Learned:
Qué debe recordar el agente para la próxima ocasión.
```

### Topics estables

Para conocimiento evolutivo, reutilizar `topic_key` estable, por ejemplo:
- `architecture/auth-model`
- `data/pipeline-recovery`
- `agent/memory-policy`

Actualizar la memoria existente cuando se trata del mismo tema, en vez de generar recuerdos contradictorios.

### Ciclo de sesión

Al terminar trabajo relevante:
- Guardar decisiones y descubrimientos.
- Guardar un resumen de sesión con objetivo, instrucciones, descubrimientos, trabajo realizado, próximos pasos y archivos relevantes.
- Tras compactación, persistir primero el handoff y después recuperar el contexto reciente.
- Revisar memorias obsoletas o contradictorias cuando corresponda.

### Compact retrieval

El formato `compact` devuelve resumen, previews y metadatos, sin contenido completo. Después se recupera el detalle de los candidatos relevantes.

Esto reduce el contexto y evita que una búsqueda inicial introduzca grandes bloques de memoria.

### Relaciones y lifecycle

La documentación actual también contempla:
- Estados de memoria como `active` y `needs_review`.
- `review_after`.
- Relaciones entre observaciones.
- Detección de conflictos.
- Revisión y juicio de memorias.

Esto refuerza que la memoria necesita mantenimiento y evaluación, no solo inserción y búsqueda.

### FTS5 frente a vectores

Ventajas de FTS5:
- Simple.
- Local.
- Económico.
- Determinista en su índice.
- Sin servicio de embeddings obligatorio.
- Fácil de inspeccionar y operar.
- Bueno para nombres de archivos, símbolos, conceptos y términos técnicos.

Limitaciones:
- No entiende automáticamente equivalencia semántica entre expresiones muy distintas.
- Puede fallar si la consulta no comparte vocabulario con la memoria.
- La expansión de consulta puede ser necesaria.

Mejora posible:
1. Buscar con los términos originales.
2. Reformular con sinónimos y nombres técnicos si el resultado es pobre.
3. Probar `any` cuando `all` sea restrictivo.
4. Recuperar compactos.
5. Abrir los recuerdos relevantes.
6. Utilizar vectores solo si las evaluaciones demuestran una brecha real de recall.

No introducir embeddings solo por tendencia.

## 4.2. ODD: Organic Driven Development

ODD define cómo debe trabajar el agente de forma adaptativa.

No es simplemente “hacer un plan”.

Principios:
- Se aplica como workflow por defecto.
- Primero determina si el usuario autorizó cambios.
- Las consultas, explicaciones, investigaciones y propuestas permanecen en modo read-only.
- Explora el código y los requisitos antes de modificar.
- Resuelve incertidumbres reales, no inventa preguntas.
- La investigación se adapta a incertidumbre y consecuencias.
- El trabajo pequeño y entendido permanece pequeño.
- El trabajo sustancial y autorizado recibe un documento de feature recuperable.
- Ese documento concentra intención, tareas, decisiones, progreso y evidencia.
- El estado se refleja en memoria cuando Engram está disponible.
- El desarrollo test-first se aplica cuando hay un test ejecutable y un resultado esperado claro.
- El agente implementa unidades revisables y conserva el contexto para reanudar.

### Resume test

Una tarea es pequeña cuando:
- El resultado se entiende.
- No queda una decisión de producto/diseño abierta.
- El cambio está acotado.
- Si la sesión se interrumpe, otra persona puede continuar con la solicitud original y el diff.

Una tarea es grande cuando el estado no puede recuperarse de la solicitud y el diff, o cuando hay dependencias, esperas externas, varios entregables o riesgo de perder requisitos.

El tamaño no debe decidirse por:
- Cantidad de archivos.
- Número de líneas.
- Cantidad de comandos.
- Que el usuario pida una lista de tareas.

### Workflow

1. Autorizar.
2. Explorar.
3. Resolver incertidumbre.
4. Diseñar o especificar si la tarea lo necesita.
5. Implementar por unidades.
6. Ejecutar verificaciones proporcionadas.
7. Actualizar estado y evidencia.
8. Dejar handoff recuperable.

### Por qué es importante

ODD evita dos extremos:
- Improvisar cambios grandes sin entender el sistema.
- Convertir cada tarea pequeña en una burocracia de PRD, plan, tickets y subagentes.

El proceso se adapta al riesgo y a la incertidumbre.

## 4.3. RDD: Receipt-Driven Development

RDD aporta una arquitectura de revisión basada en un candidato exacto.

Su principio esencial:
- La implementación termina antes de revisar.
- El sistema identifica y congela el candidato.
- La revisión se ejecuta sobre ese candidato.
- Las evidencias pertenecen a esa versión.
- La autoridad de revisión no puede reutilizarse para otro cambio.
- La entrega sigue bajo la política del repositorio y la autoridad humana.

### Separación de responsabilidades

- El runtime transporta solicitudes y resultados.
- La capa nativa controla el lifecycle de review.
- El sistema determina riesgo y alcance.
- Los revisores aportan hallazgos.
- El sistema aplica límites de corrección y consumo de autoridad.
- El usuario conserva el control de delivery.

### Lo que RDD no significa

Una aprobación técnica no autoriza automáticamente:
- Commit.
- Push.
- Pull request.
- Merge.
- Deploy.
- Cambios de infraestructura.
- Acciones externas irreversibles.

### Importancia del candidato inmutable

Si el código cambia después de la revisión, la aprobación anterior no debe considerarse válida para el nuevo candidato.

La evidencia debe identificar qué versión fue revisada.

### Verificación y review no son equivalentes

Tests y verificación funcional comprueban comportamiento.
Review analiza diseño, errores, riesgos y calidad.
Ambos pueden ser necesarios.

Una revisión de código no sustituye:
- Tests.
- Build.
- Verificación UI.
- Validación de requisitos.
- Verificación independiente en casos de alto riesgo.

### Aplicación al harness

Adoptar la filosofía de RDD incluso si no se reutiliza literalmente toda la implementación:
- Identificador del candidato.
- Diff o tree congelado.
- Riesgo.
- Lentes de revisión.
- Hallazgos.
- Evidencia.
- Correcciones acotadas.
- Estado terminal.
- Autoridad no reutilizable.

---

# 5. P Stack, Software Factory y confianza

## 5.1. P Stack: ingeniería por etapas

P Stack ofrece un repertorio de workflows para tareas de ingeniería reales.

No debe imponerse completo a cada tarea.

### Investigación

- Aprender cómo funciona el sistema.
- Aprender por qué está diseñado así.
- Identificar dependencias y contratos.
- Investigar el impacto de un cambio.
- Entender el dominio antes de tocar código.

### Diseño

- Proponer alternativas.
- Comparar modelos o enfoques cuando la decisión sea importante.
- Interrogar las propuestas.
- Consolidar una solución.
- Registrar decisiones relevantes.

### Build

- Implementar en unidades pequeñas.
- Usar TDD cuando sea apropiado.
- Respetar arquitectura y estándares del proyecto.
- Evitar generar más código del necesario.

### Test

- Ejecutar tests.
- Levantar el entorno real.
- Verificar flujos E2E.
- Capturar evidencia.
- Reproducir bugs.
- Corregir hasta cumplir criterios.

### Review

- Revisar diff.
- Detectar complejidad innecesaria.
- Comprobar restricciones arquitectónicas.
- Evaluar calidad, seguridad y mantenibilidad.

### Ship

- Preparar cambios y PR.
- CI.
- Revisión.
- Entrega según permisos.

La secuencia es una caja de herramientas, no una ceremonia obligatoria.

## 5.2. Trust Ladder

Autonomía progresiva:

1. Asistencia.
2. Ejecución verificada.
3. Revisión independiente.
4. Entrega autónoma reversible.
5. Operación autónoma monitorizada.

La confianza debe ganarse con evidencia.

No todos los proyectos ni acciones deben alcanzar el mismo nivel.

## 5.3. Inner loop

Trabajo dentro del repositorio:
- Investigar.
- Diseñar.
- Implementar.
- Probar.
- Corregir.
- Revisar.
- Entregar.

## 5.4. Outer loop

Captura de eventos externos:
- Issues.
- Bugs.
- CI.
- Mensajes.
- Solicitudes.
- Cambios externos.
- Alertas.

El outer loop transforma eventos en trabajo estructurado y puede activar workflows. Es una fase posterior, no requisito inicial.

## 5.5. Work queue y coordinator

El coordinador no debe ser un agente permanente que haga todo.

Debe:
- Agrupar tareas relacionadas.
- Detectar dependencias.
- Evitar duplicaciones.
- Delegar tareas independientes.
- Supervisar resultados.
- Mantener un backlog de observaciones.
- Decidir cuándo es útil paralelizar.

La work queue permite agrupar smells, errores y oportunidades de mejora para resolver causas raíz en lugar de tratar cada síntoma aisladamente.

---

# 6. Calidad: de instrucciones a restricciones deterministas

La idea transversal de Lauren Tan, Dex Horthy y Lydia Hallie es que las instrucciones no son el mecanismo más fiable para garantizar calidad.

Jerarquía recomendada:

1. Diseño de arquitectura y límites de módulos.
2. APIs, tipos e invariantes.
3. Lint y análisis estático.
4. Tests y CI.
5. Verificación runtime/E2E.
6. Revisión independiente.
7. Instrucciones, skills y documentación para aquello que necesita juicio.

Ejemplo:
- Si un agente importa repetidamente desde una capa prohibida, crear una regla de lint.
- Si repite un bug de serialización, añadir un test.
- Si usa un patrón arquitectónico incorrecto, corregir la estructura o introducir una restricción.
- Si olvida un workflow no determinista, crear una skill o hook apropiado.

No convertir cada corrección en una nueva línea de `AGENTS.md`.

## 6.1. Correctness no es quality

Un test verde demuestra que se cumplieron los casos comprobados. No demuestra automáticamente:
- Buen diseño.
- Mantenibilidad.
- Eficiencia.
- Arquitectura adecuada.
- Buenas interfaces.
- Ausencia de deuda.
- Seguridad completa.

Por eso la evaluación debe tener varias dimensiones.

## 6.2. Feature maps

Mapa de:
- Funcionalidades.
- Ubicación en el repositorio.
- Dependencias.
- Interfaces.
- Flujos.
- Datos.
- Cómo ejecutar o reproducir cada funcionalidad.

Permite que el agente investigue bugs y funcionalidades sin explorar todo el sistema desde cero.

## 6.3. Feedback loop

Ciclo:
1. Implementar.
2. Ejecutar.
3. Observar.
4. Comparar con la intención.
5. Diagnosticar.
6. Corregir.
7. Repetir.

Debe tener límite de intentos, presupuesto y condiciones de parada.

## 6.4. Agent evals

Una skill no se considera buena porque esté bien redactada.

Debe evaluarse con tareas reales:
- Tarea de referencia.
- Resultado esperado.
- Métricas.
- Ejecuciones repetidas.
- Comparación antes/después.
- Coste y latencia.
- Regresiones.

---

# 7. Simplificación del harness: Philipp Schmid y Ponytail

## 7.1. Herramientas mínimas

El experimento de Philipp Schmid sugiere que las herramientas especializadas pueden generar overhead cuando el modelo ya puede realizar operaciones equivalentes mediante Bash.

Ejemplo:
- Leer varios archivos en llamadas separadas.
- Buscar símbolos con herramientas específicas.
- Editar cada archivo con una llamada independiente.

Un modelo capaz puede ejecutar una búsqueda y escribir un script que realice varias modificaciones coordinadas.

### Propuesta

Auditar todas las herramientas:
- ¿Aporta capacidad nueva?
- ¿Es más segura?
- ¿Es más eficiente?
- ¿Reduce errores?
- ¿Mejora la observabilidad?
- ¿Evita una limitación real de Bash?

Si no aporta nada, eliminarla.

No asumir que Bash es siempre la mejor interfaz. Herramientas específicas pueden ser necesarias para:
- Imágenes y contenido multimodal.
- Operaciones con schemas estrictos.
- APIs externas.
- Permisos granulares.
- Acciones con side effects controlados.
- Interfaz de usuario.
- Operaciones difíciles de auditar desde comandos genéricos.

## 7.2. CLI antes que MCP redundante

Si MCP solo envuelve una CLI:
- Preferir CLI cuando sea suficiente.
- Usar MCP cuando aporte una integración real, estado estructurado o capacidad que no exista en CLI.

## 7.3. Simplify

Antes de añadir código:
- ¿Hace falta?
- ¿Ya existe?
- ¿Se puede reutilizar?
- ¿La librería estándar lo resuelve?
- ¿Una dependencia existente lo resuelve?
- ¿Se está creando una abstracción sin valor?
- ¿La interfaz necesita esa complejidad?

Auditar:
- Dead code.
- Feature flags abandonadas.
- Factories innecesarias.
- Interfaces con una sola implementación.
- Servicios y capas redundantes.
- Dependencias que no se justifican.

---

# 8. Ontologías y conocimiento formal

Frank Coyle propone un enfoque neurosimbólico:

- LLM para interpretar, generalizar y razonar.
- Ontología para definir el dominio.
- Reglas para restringir.
- Knowledge Graph para representar hechos y relaciones.

## 8.1. Diferencias

**Taxonomía**
Clasificación jerárquica de términos.

**Ontología**
Definición formal de entidades, propiedades y relaciones.

**Knowledge Graph**
Instancias y hechos concretos conectados por relaciones.

**Reglas**
Restricciones e inferencias verificables.

## 8.2. Cuándo usarlo

Aporta valor si:
- Hay vocabulario ambiguo.
- Hay muchas entidades y relaciones.
- Existen reglas de negocio estrictas.
- El agente debe razonar sobre dependencias.
- Hay requisitos de trazabilidad.
- El dominio cambia y las reglas deben compartirse entre agentes.

No aporta suficiente valor para:
- Tareas triviales.
- Repositorios pequeños sin dominio complejo.
- Proyectos donde el esquema de tipos y documentación ya es suficiente.

## 8.3. Complementariedad con Engram

Engram conserva experiencias, decisiones y conocimiento recuperable.
La ontología define qué conceptos existen y qué relaciones/reglas son válidas.

No son sustitutos.

La memoria puede guardar:
- “Este pipeline falló porque el dataset se publicó antes de completar la carga”.

La ontología puede definir:
- Un pipeline produce un dataset.
- Un dataset solo se publica cuando su estado es `validated`.
- Un job de publicación requiere un dataset validado.

La primera es experiencia; la segunda es una regla de dominio.

---

# 9. Modelos especializados: System 1 y System 2

El video de Cloudflare propone reservar el LLM general para razonamiento complejo y delegar tareas repetitivas a modelos especializados.

## 9.1. System 1

- Clasificación.
- Routing.
- Extracción.
- Normalización.
- Selección de herramientas.
- Detección de intención.
- Transformación de logs a estructuras.

## 9.2. System 2

- Planificación.
- Arquitectura.
- Debugging complejo.
- Decisiones con tradeoffs.
- Implementación difícil.
- Revisión crítica.

## 9.3. Flujo combinado

1. Modelo especializado filtra o extrae.
2. Script/API realiza operaciones deterministas.
3. LLM principal recibe contexto reducido.
4. LLM razona y ejecuta.
5. Validación determinista comprueba la salida.

## 9.4. Casos en el harness

- Clasificar complejidad de tareas.
- Extraer errores relevantes de logs.
- Clasificar memorias antes de guardarlas.
- Extraer criterios de aceptación.
- Seleccionar herramientas.
- Normalizar solicitudes.
- Filtrar resultados de búsqueda.

No introducir un segundo modelo por defecto. El coste total debe ser inferior al ahorro conseguido.

---

# 10. Seguridad y autonomía

Lydia Hallie aporta una distinción esencial:

**Permisos no equivalen a sandbox.**

Una regla puede bloquear una llamada, pero una llamada autorizada puede ejecutar scripts o dependencias con efectos secundarios.

## 10.1. Tres niveles

### Bajo riesgo
- Lectura.
- Búsqueda.
- Análisis.
- Tests.
- Inspección.

Autonomía alta.

### Riesgo medio
- Edición de código.
- Configuración local.
- Dependencias.
- Refactors.

Autonomía condicionada por alcance, Git, tests y rollback.

### Alto riesgo
- Borrado.
- Secretos.
- Infraestructura.
- Deploy.
- Acciones externas irreversibles.
- Modificación de datos de producción.

Aprobación explícita o control equivalente.

## 10.2. Capas de seguridad

- Deny rules para operaciones prohibidas.
- Permisos mínimos.
- Sandbox de filesystem y red.
- Aislamiento de procesos hijos.
- Secretos fuera del contexto del modelo.
- Entorno efímero para tareas no confiables.
- Registro de acciones.
- Checkpoints y rollback.
- CI y validación antes de publicar.

La seguridad debe imponerse desde el entorno y el sistema operativo, no solo mediante texto.

## 10.3. Acciones externas

La aprobación de un cambio no debe implicar automáticamente autorización para:
- Commit.
- Push.
- Merge.
- Deploy.
- Enviar mensajes.
- Modificar sistemas externos.

La autoridad debe estar separada.

---

# 11. Software Factory: pipeline propuesto

Combinar Gentle, P Stack, Dex Horthy, Lydia Hallie y ZazenCodes.

## 11.1. Pipeline lógico

```text
Input / Issue / Request
        |
        v
Intake: intención, autorización, alcance y riesgo
        |
        v
Explore: código, memoria, dependencias y evidencia
        |
        v
Decision: directo, planificado o complejo
        |
        +---- tarea pequeña -------------------+
        |                                      |
        v                                      |
Spec / Feature Document (si hace falta)        |
        |                                      |
        v                                      |
Build / Implement                              |
        |                                      |
        v                                      |
Deterministic Gate: lint, types, tests, build  |
        |                                      |
        v                                      |
Functional Verification                       |
        |                                      |
        v                                      |
Independent Review / RDD                       |
        |                                      |
        +---- corrección acotada ---------------+
        |
        v
Evidence + Candidate State
        |
        v
Delivery decision (separada)
        |
        v
Handoff + Engram + Learning
```

## 11.2. Intake

Determinar:
- ¿Qué quiere el usuario?
- ¿Autorizó cambios?
- ¿Qué resultado espera?
- ¿Qué restricciones existen?
- ¿Qué riesgo tiene?
- ¿Qué información falta?
- ¿Vale la pena implementarlo?

## 11.3. Spec

Solo para tareas sustanciales.

Debe contener:
- Objetivo.
- Alcance.
- No objetivos.
- Restricciones.
- Criterios de aceptación.
- Plan por unidades.
- Dependencias.
- Riesgos.
- Evidencia esperada.
- Estado y siguientes pasos.

Mantener una fuente única de verdad, no varios documentos que se contradigan.

## 11.4. Build

- Implementación por unidades.
- TDD cuando exista prueba determinista aplicable.
- Límites claros para subagentes.
- Scripts para cambios repetitivos.
- Evitar cambios fuera del alcance autorizado.

## 11.5. Gate

Comprobaciones baratas primero:
- Format.
- Lint.
- Typecheck.
- Tests focalizados.
- Tests de regresión.
- Build.

Si falla, volver al implementador con el error concreto.

## 11.6. Verification

Según el tipo de cambio:
- Tests.
- E2E.
- Browser.
- UI.
- Screenshots.
- Logs.
- Reproducción de bug.
- Verificación de rendimiento.
- Contratos y schemas.

## 11.7. Review

- Review independiente.
- Contexto fresco.
- Reviewer suficientemente capaz.
- Riesgo proporcional.
- Hallazgos concretos y reproducibles.
- No repetir reviews sin razón.
- No aceptar hallazgos especulativos como bugs.

## 11.8. Approve y delivery

Separar:
- Resultado técnicamente correcto.
- Candidato revisado.
- Autorización para commit.
- Autorización para push.
- Autorización para PR.
- Autorización para merge.
- Autorización para deploy.

---

# 12. Arquitectura objetivo para el proyecto

## 12.1. Pi: orquestador principal

Responsabilidades:
- Interpretar intención.
- Elegir modo de trabajo.
- Recuperar contexto.
- Seleccionar modelo.
- Elegir herramientas.
- Delegar si conviene.
- Supervisar verificación.
- Mantener responsabilidad final.

No crear varios orquestadores permanentes que compitan.

## 12.2. Herdr: interfaz y gestión de sesiones

Conservar como capa de gestión/observabilidad de sesiones y agentes mientras no duplique innecesariamente capacidades de Pi o Gentle Shell.

## 12.3. Context Engine

- Engram.
- Memoria de sesión.
- Resúmenes.
- Handoffs.
- Instincts.
- Feature maps.
- ADRs.
- Recuperación contextual.
- Caché.

## 12.4. Workflow Engine

Skills compactas, bajo demanda:
- `clarify`
- `plan`
- `research`
- `debug`
- `simplify`
- `verify`
- `review`
- `attack`
- `learn`
- `recall`
- `design`

No todas deben estar siempre activas.

## 12.5. Execution Engine

- Bash.
- CLI.
- Scripts.
- APIs.
- Pi tools.
- Subagentes.
- Git worktrees.
- Playwright/CDP.
- Automatización gráfica cuando no exista interfaz más determinista.

Orden de automatización:
1. API.
2. CLI.
3. DOM/CDP/Playwright.
4. Computer Use / clicks.

## 12.6. Trust Engine

- RDD.
- Guardrails.
- Sandbox.
- Lint.
- Tipos.
- Tests.
- E2E.
- Review.
- CI.
- Evidencias.
- Rollback.

## 12.7. Learning & Evaluation Engine

- Instincts.
- Extracción de patrones.
- Evals.
- Evaluación de skills.
- Quality sampling.
- Benchmark de modelos y harnesses.
- Promoción controlada de patrones a reglas.

## 12.8. Cost & Performance transversal

- Selección de modelos.
- Contexto selectivo.
- Caching.
- Batch operations.
- Límites de tokens.
- Límites de tiempo.
- Límites de coste.
- Concurrencia.
- Reintentos acotados.
- Medición del coste por tarea.

---

# 13. Modos adaptativos

## Modo 1: Directo

Para tareas claras, pequeñas y de bajo riesgo.

1. Entender.
2. Recuperar contexto mínimo.
3. Inspeccionar.
4. Implementar.
5. Verificar.
6. Entregar.

Sin plan formal ni subagentes obligatorios.

## Modo 2: Planificado

Para features y cambios con incertidumbre moderada.

1. Clarificar.
2. Explorar.
3. Recuperar memoria.
4. Identificar dependencias.
5. Diseñar.
6. Definir criterios.
7. Crear feature document.
8. Implementar por unidades.
9. Verificar.
10. Revisar.
11. Guardar handoff.

## Modo 3: Autónomo complejo

Para refactors, debugging difícil o tareas paralelizables.

1. Coordinator temporal.
2. Exploración paralela.
3. Especificación.
4. Delegación acotada.
5. Worktrees independientes.
6. Implementación.
7. Gate.
8. Verificación independiente.
9. Review adversarial cuando aplique.
10. Consolidación.
11. Evidencias.
12. Delivery bajo autoridad definida.

No usar concurrencia si las tareas comparten archivos, decisiones o estado.

---

# 14. Subagentes

Roles temporales:
- Explorer.
- Researcher.
- Implementer.
- Tester.
- Reviewer.
- Security Reviewer.
- Coordinator.

Cada delegación debe incluir:
- Objetivo.
- Contexto mínimo.
- Archivos permitidos.
- Restricciones.
- Criterios de aceptación.
- Permisos.
- Presupuesto.
- Formato de salida.
- Evidencia requerida.

El agente principal conserva la responsabilidad final.

Comenzar con un máximo de dos subagentes simultáneos y aumentar solo si las evaluaciones muestran beneficio.

Evitar:
- Swarms sin necesidad.
- Duplicación de implementaciones.
- Múltiples agentes modificando el mismo archivo.
- Agentes permanentes que consumen contexto y recursos.
- Delegación sin verificación.

---

# 15. Memoria y aprendizaje continuo

Separar claramente:

| Tipo | Contenido | Duración |
|---|---|---|
| Caché | Resultados reproducibles | Temporal |
| Sesión | Objetivo y estado actual | Sesión |
| Episódica | Experiencias y soluciones | Persistente |
| Semántica | Hechos y preferencias | Persistente |
| Procedimental | Skills | Versionada |
| Instincts | Patrones candidatos | Revisable |
| ADR | Decisiones de arquitectura | Proyecto |

Ciclo:

```text
Error / corrección / descubrimiento
            |
            v
       Observación
            |
            v
   Clasificación y evidencia
            |
            v
 ¿Memoria, test, regla, skill o ADR?
            |
            v
       Evaluación
            |
            v
     Promoción versionada
            |
            v
     Evals y regresiones
```

No auto-modificar políticas críticas sin validación.

---

# 16. Evaluación experimental

No asumir que el harness más completo es mejor.

Comparar variantes:

1. Pi directo.
2. Pi + instrucciones mínimas.
3. Pi + Engram.
4. Pi + Engram + ODD/skills.
5. Pi + verificación/RDD.
6. Pi + subagentes.
7. Harness completo.

## 16.1. Dataset de evaluación

Construir un conjunto propio de tareas:
- Bug sencillo.
- Bug complejo.
- Feature pequeña.
- Feature grande.
- Refactor.
- Cambio arquitectónico.
- Investigación read-only.
- Cambio UI con E2E.
- Tarea de documentación.
- Recuperación de decisión anterior.
- Tarea con restricciones de seguridad.
- Tarea que exige delegación.

Cada tarea debe tener:
- Estado inicial del repo.
- Solicitud.
- Criterios de aceptación.
- Tests o verificador.
- Estándar de calidad.
- Riesgo.
- Resultado esperado.

## 16.2. Métricas

| Métrica | Qué mide |
|---|---|
| Task success | Resultado correcto |
| Quality score | Calidad según estándar del proyecto |
| Cost per success | Coste por tarea correcta |
| Latency | Tiempo total |
| Tool calls | Overhead de herramientas |
| Model calls | Número de interacciones |
| Tokens | Contexto y generación |
| Rework | Iteraciones de corrección |
| Human interventions | Intervenciones necesarias |
| Regression rate | Daños introducidos |
| Security violations | Violaciones de permisos |
| Memory retrieval | Recuperación correcta de contexto |
| Skill uplift | Mejora atribuible a una skill |
| Reviewer precision | Hallazgos válidos frente a falsos positivos |

Ejecutar cada tarea varias veces si el modelo tiene variabilidad. Una sola ejecución no permite separar señal de ruido.

## 16.3. Comparación de modelos

No elegir modelos solo por benchmarks públicos o precio por millón de tokens.

Medir:
- Coste total por tarea.
- Calidad.
- Iteraciones.
- Velocidad.
- Cache hit.
- Capacidad de seguir restricciones.
- Calidad de edición.
- Capacidad de debugging.
- Calidad de review.

Usar modelos baratos para tareas acotadas y modelos fuertes para arquitectura, debugging complejo y review crítico, pero validarlo con pruebas propias.

---

# 17. Decisiones recomendadas

## Adoptar como fundamentos

1. Engram con sus políticas de escritura y recuperación.
2. ODD como workflow adaptativo.
3. RDD como referencia de verificación y autoridad.
4. Pi como orquestador principal.
5. Herdr como gestor de sesiones mientras aporte valor.
6. Guardrails deterministas.
7. Evals reales de agentes y skills.
8. Contexto selectivo y Progressive Disclosure.
9. Coste por resultado correcto como métrica principal.

## Adoptar de forma selectiva

- P Stack: workflows de investigación, diseño, build, test y review.
- ECC: hooks, instincts, memory patterns, evals y seguridad.
- Ponytail: simplificación y auditoría.
- Software Factory: intake, gate, review y observabilidad.
- Lydia Hallie: sandbox, permisos y verificación incremental.
- Philipp Schmid: reducir herramientas redundantes y agrupar operaciones.
- Ontologías: solo para dominios que las necesiten.
- System 1: clasificación y extracción cuando reduzcan coste real.

## No adoptar automáticamente

- Instalar todos los packs de skills.
- Construir un swarm permanente.
- Crear un coordinador para cada tarea.
- Usar vectores para toda memoria.
- Crear un Knowledge Graph universal.
- Crear MCPs que solo envuelvan CLIs.
- Añadir un modelo de routing para cada llamada.
- Automatizar deploy o merge sin evidencia y autorización.
- Convertir cada corrección en una instrucción permanente.
- Planificar formalmente cada tarea pequeña.

---

# 18. Roadmap de implementación

## Fase 0 — Auditoría del entorno

- Inspeccionar Pi y configuración.
- Inspeccionar Gentle AI, Gentle Shell, Engram y RDD.
- Revisar Herdr y las herramientas actuales.
- Identificar duplicaciones.
- Definir estándar personal de calidad.
- Confirmar versiones y compatibilidad.
- Recuperar la ruta correcta del directorio `harness` del repositorio Prim.

Entregable: mapa de capacidades existentes y faltantes.

## Fase 1 — Memoria

- Integrar Engram.
- Aplicar protocolo de escritura.
- Aplicar protocolo de recuperación.
- Confirmar resolución de proyecto.
- Usar búsqueda compacta y recuperación progresiva.
- Implementar resúmenes y handoffs.
- Evaluar calidad de recuperación.

## Fase 2 — ODD y workflows

- Implementar autorización y read-only.
- Implementar clasificación adaptativa.
- Crear ruta directa y ruta sustancial.
- Añadir feature document cuando corresponda.
- Implementar resume test.
- Incorporar test-first cuando aplique.
- Crear skills esenciales.

## Fase 3 — Verificación y seguridad

- Checks deterministas.
- RDD o lifecycle equivalente.
- Candidato identificable.
- Evidencias asociadas.
- Reviewer independiente.
- Sandbox.
- Permisos por riesgo.
- Rollback.
- CI.

## Fase 4 — Simplificación y coste

- Auditar herramientas.
- Comparar Bash frente a herramientas específicas.
- Reducir llamadas redundantes.
- Añadir scripts deterministas.
- Medir tokens y coste por tarea.
- Probar modelos económicos y fuertes.

## Fase 5 — Subagentes

- Delegación acotada.
- Roles temporales.
- Worktrees.
- Límite de concurrencia.
- Coordinator para tareas complejas.
- Evaluar coste/beneficio.

## Fase 6 — Learning y evals

- Registrar correcciones.
- Extraer instincts.
- Evaluar skills.
- Promover patrones validados.
- Quality sampling.
- Comparación de variantes.

## Fase 7 — Capacidades avanzadas

- Modelos System 1.
- Ontologías.
- Feature maps.
- Outer loop.
- GitHub Issues/CI.
- Software Factory multi-job.

---

# 19. Riesgos y tensiones que deben resolverse

## 19.1. Minimalismo frente a especialización

Bash reduce llamadas y herramientas, pero herramientas específicas pueden ser más seguras o expresar mejor una operación.

Resolución: interfaz mínima por defecto; herramientas especializadas solo con beneficio demostrado.

## 19.2. Autonomía frente a control

Más autonomía reduce intervención, pero aumenta impacto de errores.

Resolución: autonomía por riesgo y reversibilidad, con sandbox y verificación.

## 19.3. Memoria frente a contaminación

Más memoria no equivale a mejor memoria.

Resolución: escritura selectiva, retrieval progresivo, revisión de vigencia y separación de scopes.

## 19.4. Skills frente a capacidad del modelo

Una skill que antes ayudaba puede convertirse en ruido con modelos nuevos.

Resolución: evaluar skills por modelo y tarea; retirar instrucciones redundantes.

## 19.5. Paralelismo frente a coordinación

Más agentes no garantizan más velocidad.

Resolución: paralelizar solo tareas independientes y medir overhead.

## 19.6. Tests frente a calidad

Los tests pueden validar un comportamiento limitado y no detectar mal diseño.

Resolución: combinar correctness, arquitectura, maintainability, seguridad y revisión.

## 19.7. Review frente a autoridad

Una revisión aprobada no equivale a permiso de entrega.

Resolución: separar aprobación técnica y acciones externas.

## 19.8. Ontologías frente a complejidad

Las ontologías pueden formalizar dominios, pero mantenerlas tiene coste.

Resolución: introducirlas cuando existan relaciones y reglas cuyo valor supere el coste de modelarlas.

---

# 20. Glosario

- **Harness:** entorno y mecanismos que permiten al modelo trabajar con herramientas, contexto, reglas y verificaciones.
- **Agent loop:** ciclo de razonamiento, herramienta, resultado y nuevo razonamiento.
- **ODD:** Organic Driven Development; workflow adaptativo de desarrollo.
- **RDD:** Receipt-Driven Development; revisión de un candidato exacto con evidencia y autoridad delimitada.
- **Engram:** sistema de memoria persistente.
- **FTS5:** motor full-text search de SQLite.
- **Progressive Disclosure:** recuperar primero una vista compacta y ampliar solo cuando se necesita.
- **Instinct:** observación candidata sobre un patrón de comportamiento.
- **Skill:** procedimiento reutilizable y parametrizado.
- **Hook:** ejecución determinista asociada a un evento.
- **Guardrail:** restricción que evita acciones o patrones no permitidos.
- **Feature map:** mapa de funcionalidades, dependencias y formas de probarlas.
- **Trust Ladder:** progresión de autonomía según evidencia.
- **Inner loop:** ciclo de desarrollo dentro del repositorio.
- **Outer loop:** captura y procesamiento de eventos externos.
- **Software Factory:** pipeline de ingeniería donde agentes realizan parte del trabajo, pero el sistema conserva controles de calidad.
- **System 1:** modelo rápido/especializado para clasificación o extracción.
- **System 2:** modelo de razonamiento general y profundo.
- **Ontology:** modelo formal de conceptos y relaciones de un dominio.
- **Knowledge Graph:** entidades y hechos conectados.
- **Candidate:** versión exacta del cambio que se somete a revisión.
- **Evidence / Receipt:** resultado verificable asociado a una operación o candidato.
- **Quality sampling:** revisión rigurosa de muestras para detectar fallos sistémicos.
- **Resume test:** criterio para determinar si una tarea puede retomarse con la solicitud y el diff o necesita un artefacto de continuidad.

---

# 21. Bibliografía y enlaces

## Videos

1. [Pstack: How a Cursor Engineer Ships Code With AI](https://youtu.be/4wBVuj2an8E)
2. [All Code Is Slop (Except Mine) — Lauren Tan](https://youtu.be/O_zcc6Xl12g)
3. [Así usa la IA una ingeniera de SpaceX — ConquerAI](https://youtu.be/PXd2KzUhDUc)
4. [LIVE: Poteto on shipping 1,000's of PR's a month — Matt Pocock](https://youtu.be/MN9dGgmLyso)
5. [Pocock vs Pstack vs Osmani](https://youtu.be/sU9MW8Ycq2M)
6. [Claude Code Cuts Token Usage by 94% — Ponytail](https://youtu.be/UvVVATGIm7k)
7. [Así creo skills de IA que realmente uso todos los días — Fazt](https://youtu.be/oZTXrgHRi-k)
8. [MiniMax M3.1 Flash](https://youtu.be/pJ92bxQj36A)
9. [5 herramientas open source que cambiarán tu flujo de trabajo — Fazt](https://youtu.be/pDN4zR8blwM)
10. [Dejé de pagar 4 suscripciones de IA por ESTOS repos — Fazt](https://youtu.be/5JJgfcJxyyg)
11. [I deleted 90% of my harness — Philipp Schmid](https://youtu.be/AnUH-wLTizU)
12. [Ontologies as Guardrails for Agents — Frank Coyle](https://youtu.be/438fSpJ-FjE)
13. [12 Rules for a Software Factory That Doesn't Ship Slop — Dex Horthy](https://youtu.be/-NFMsM2y0Vk)
14. [Rethinking Claude Code Best Practices — Lydia Hallie](https://youtu.be/vlfCjWuv4es)
15. [Why Cloudflare Became a Neolab — Michelle Chen](https://youtu.be/cYcYfM9Mvwo)
16. [Build a Better Software Factory with Claude Code — ZazenCodes](https://youtu.be/RiaTyJ2POVo)

## Repositorios

- [Prim / harness](https://github.com/bit-crew/prim/tree/main/harness)
- [Prim README](https://github.com/bit-crew/prim/blob/main/README.md)
- [Everything Claude Code (ECC)](https://github.com/affaan-m/ecc)
- [Gentle AI](https://github.com/Gentleman-Programming/gentle-ai)
- [Gentle Shell](https://github.com/Gentleman-Programming/gentle-shell)
- [Engram](https://github.com/Gentleman-Programming/engram)
- [Pi](https://github.com/badlogic/pi-mono)

## Documentación técnica

- [Engram — Technical Reference](https://github.com/Gentleman-Programming/engram/blob/main/DOCS.md)
- [Engram — Pi Plugin](https://github.com/Gentleman-Programming/engram/blob/main/plugin/pi/README.md)
- [Gentle AI — Usage / ODD](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/usage.md)
- [Gentle AI — Organic RDD](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/architecture/organic-rdd.md)
- [Gentle AI — Review Integration](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/review-integration.md)
- [Gentle Shell — Delegated Verification](https://github.com/Gentleman-Programming/gentle-shell/blob/main/docs/delegated-verification.md)
- [Gentle Shell — Orchestrator Verification](https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator-verification.md)
- [Gentle Shell — Orchestrator](https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator.md)
- [Gentleman Programming](https://gentlemanprogramming.com/)

## Fuentes complementarias mencionadas

- [P Stack overview / working copy](https://github.com/JoshueOsuna/pstack) — copia de trabajo, no asumir que es el upstream original.
- [P Stack port for Claude Code](https://github.com/adjohn/pstack) — port no oficial.
- [Everything Claude Code — documentación y guías](https://github.com/affaan-m/ecc)

---

# 22. Conclusión final

La arquitectura recomendada no es “Gentle + ECC + P Stack + muchos agentes”. Es una síntesis de sus mejores principios:

1. **Engram** conserva el conocimiento útil, con políticas de escritura y recuperación.
2. **ODD** decide cuánto proceso necesita cada tarea.
3. **RDD** establece cómo demostrar que un candidato concreto fue revisado.
4. **Pi** orquesta sin multiplicar capas de control.
5. **Bash, CLI y scripts** cubren la mayoría de operaciones; las herramientas especializadas se justifican por valor real.
6. **Skills** contienen workflows reutilizables, pequeños y evaluados.
7. **Subagentes** se utilizan temporalmente cuando existe paralelismo o especialización.
8. **Guardrails, sandbox, tests y CI** hacen cumplir restricciones que no deben depender de la memoria del modelo.
9. **Ontologías** formalizan dominios complejos cuando se necesita consistencia semántica y lógica.
10. **Modelos especializados** reducen coste en clasificación y extracción, dejando el razonamiento profundo al modelo principal.
11. **Evals** deciden qué componentes se conservan, modifican o eliminan.
12. **La autonomía** crece únicamente donde el resultado es verificable y las acciones son reversibles o están autorizadas.

La regla que debe gobernar el diseño:

> **Construir el harness mínimo que permita alcanzar el resultado esperado con la calidad requerida, conservar el conocimiento que evita repetir trabajo y demostrar con evidencia que el resultado es correcto.**

No optimizar para tener más agentes, más skills, más memoria, más herramientas o más automatización. Optimizar para producir mejores resultados con menos coste, menos complejidad y menos intervención innecesaria.
"""

path = Path("/mnt/data/investigacion_harness_agentes.md")
path.write_text(content, encoding="utf-8")
print(f"Creado: {path}\nTamaño: {path.stat().st_size:,} bytes\nPalabras: {len(content.split()):,}")
from pathlib import Path

p = Path("/mnt/data/investigacion_harness_agentes.md")
part = r"""# Investigación consolidada: arquitectura de harness para agentes de desarrollo

**Documento de investigación y decisiones — 10 de diciembre de 2026**

## Propósito y alcance

Este documento consolida las fuentes compartidas y revisadas durante la investigación sobre harnesses de agentes de desarrollo, memoria persistente, workflows, software factories, subagentes, verificación, autonomía y optimización de costes.

Sirve como:
- Registro de fuentes y referencias.
- Revisión crítica de ideas, conceptos y evidencias.
- Base para diseñar un harness propio sobre Pi.
- Contexto transferible a otro agente para continuar la investigación o implementar el sistema.

No es una especificación cerrada ni una orden para instalar todas las herramientas mencionadas. Las propuestas deben validarse en el entorno real y con tareas representativas.

## 1. Resumen ejecutivo

La conclusión general es que un harness eficaz no se construye acumulando herramientas, prompts, agentes y automatizaciones. Se construye haciendo que el agente pueda:

1. Entender correctamente la intención y el estado del proyecto.
2. Recuperar el conocimiento necesario sin cargar todo el historial.
3. Elegir el proceso mínimo adecuado para la tarea.
4. Ejecutar con herramientas suficientes, pero sin interfaces redundantes.
5. Verificar el resultado mediante evidencia independiente y reproducible.
6. Respetar límites de seguridad, permisos y autoridad.
7. Aprender de errores y correcciones sin contaminar el contexto.
8. Medir si cada componente mejora realmente el coste por resultado correcto.

La investigación converge en cinco grandes principios:

- **Gentle (Engram, ODD y RDD):** continuidad del conocimiento, desarrollo adaptativo y revisión basada en evidencia.
- **Lauren Tan / P Stack / Software Factory:** entorno de ingeniería confiable, feedback loops, guardrails deterministas y autonomía progresiva.
- **Philipp Schmid:** simplificar el harness y reducir el coste operativo de las interacciones con el modelo.
- **Lydia Hallie y Dex Horthy:** trasladar responsabilidades desde la supervisión humana hacia el modelo, el harness y el entorno, manteniendo controles deterministas.
- **Frank Coyle:** complementar el razonamiento probabilístico con vocabularios, ontologías, relaciones y restricciones formales cuando el dominio lo exige.

La arquitectura objetivo no debería ser una mega-plataforma ni un swarm permanente. Debería ser un sistema adaptativo, con Pi como orquestador principal, Engram como memoria persistente, workflows inspirados en ODD, verificación inspirada en RDD, herramientas mínimas y capacidades especializadas activadas bajo demanda.

### Prioridades del proyecto

Orden estricto definido por el usuario:

1. Alcanzar el resultado esperado.
2. Producir código de calidad adaptado al estándar personal del usuario, no necesariamente a la convención más común.
3. Minimizar el coste.
4. Maximizar la velocidad.
5. Mantener la seguridad.
6. Aumentar la autonomía.
7. Aprender y mejorar progresivamente, sin llenar o contaminar el contexto.

Métrica principal:

> **Coste total por tarea correctamente terminada, verificada y conforme al estándar de calidad esperado.**

No optimizar tokens, velocidad o cantidad de PRs de forma aislada.

---

# 2. Inventario de fuentes compartidas

Se distinguen tres categorías:
- **Fuente primaria:** repositorio, documentación oficial o charla del autor.
- **Análisis secundario:** video o artículo que explica, compara o interpreta una herramienta o filosofía.
- **Referencia contextual:** proyecto o herramienta mencionado en una fuente, pero no investigado en profundidad.

## 2.1. Videos iniciales: workflows, skills y filosofía de ingeniería

### 1. Pstack: How a Cursor Engineer Ships Code With AI — Eric Tech
https://youtu.be/4wBVuj2an8E

Explica workflows y skills de Lauren Tan / P Stack. Organiza el trabajo en etapas: planificación, diseño, construcción, testing, entrega y mantenimiento.

Ideas:
- Investigar primero el código existente (brownfield).
- Separar entender cómo funciona algo de entender por qué funciona así.
- Usar investigación y diseño antes de cambios complejos.
- Comparar alternativas con varios modelos cuando exista incertidumbre relevante.
- Implementar con TDD y prácticas de ingeniería.
- Verificar el comportamiento real mediante E2E.
- Revisar y limpiar el diff antes de entregar.
- Utilizar skills para procedimientos recurrentes, no como instrucciones genéricas permanentes.

Es una explicación secundaria de P Stack, no la fuente canónica de cada skill.

### 2. All Code Is Slop (Except Mine) — Lauren Tan
https://youtu.be/O_zcc6Xl12g

Charla de Lauren Tan en AI Engineer CODE 2026.

Tesis: el trabajo del ingeniero es mantener o mejorar la calidad del código mientras aumenta drásticamente la productividad con agentes. El camino no es confiar ciegamente en el modelo, sino mejorar el entorno en el que trabaja.

Ideas:
- Pirámide invertida de confianza.
- Arquitectura, APIs, tipos y restricciones como controles deterministas.
- Lint, compilador y tests para impedir patrones incorrectos.
- Verificación de runtime y formal.
- Skills, instrucciones y comentarios solo para aspectos que requieren juicio.
- El código existente es uno de los inputs más importantes del agente.
- La deuda técnica y los antipatrones se replican porque el modelo los interpreta como patrones establecidos.
- Convertir correcciones recurrentes en reglas ejecutables, no añadir siempre más texto a `AGENTS.md`.

Las cifras de throughput y calidad mencionadas son resultados de un entorno concreto, no una garantía general.

### 3. Así usa la IA una ingeniera de SpaceX — ConquerAI
https://youtu.be/PXd2KzUhDUc

Resumen de una entrevista con Lauren Tan.

Tres mecanismos:
- **Feedback loops:** implementar, ejecutar tests o interactuar con la aplicación, observar el resultado, corregir y repetir.
- **Agent evals:** analizar errores y correcciones, convertir patrones repetidos en skills, tests o controles y evaluar si mejoran el resultado.
- **Guardrails:** restricciones que el agente no puede eludir mediante otra instrucción.

También presenta Control Glass para automatización gráfica, feature maps para localizar funcionalidades y reproducir bugs, y la diferencia entre código correcto y código de calidad.

### 4. LIVE: Poteto (creator of pstack) on shipping 1,000's of PR's a month at SpaceX — Matt Pocock
https://www.youtube.com/live/MN9dGgmLyso

Entrevista extensa entre Matt Pocock y Lauren Tan.

Conceptos:
- Trust Ladder.
- Inner loop y Outer loop.
- Coordinadores y agentes especializados.
- Work queues.
- Captura y agrupación de observaciones.
- Contexto suficiente para trabajar sin microgestión.
- Verificación como condición para escalar autonomía.
- Quality sampling.
- Recuperación de contexto entre sesiones.
- Aprendizaje a partir de intervenciones y correcciones.

La entrevista es importante para comprender que una software factory no consiste simplemente en ejecutar muchos agentes en paralelo. Necesita coordinación, límites, memoria de trabajo y verificación.

### 5. Pocock vs Pstack vs Osmani: Which Skill Pack Wins? — Rob Shocks
https://youtu.be/sU9MW8Ycq2M

Comparación secundaria:
- Matt Pocock: clarificación, Grill Me, vocabulario, planificación y contexto.
- Lauren Tan / P Stack: investigación, diseño, paralelismo, construcción y verificación.
- Addy Osmani: ciclo SDLC: define, plan, build, verify, review, ship.

Conclusión:
- Los packs resuelven problemas diferentes.
- No conviene instalar todos en todos los proyectos.
- Las skills son procesos y criterio destilados en Markdown.
- El workflow debe seleccionarse según la tarea.

### 6. Claude Code Cuts Token Usage by 94% | Here's Why — Ponytail / Eric Tech
https://youtu.be/UvVVATGIm7k

Explica la filosofía de simplificación asociada a Ponytail:
- ¿Realmente hace falta construir esta funcionalidad?
- ¿Ya existe algo equivalente?
- ¿Podemos reutilizar componentes?
- ¿Existe una función nativa o una librería ya instalada?
- ¿Estamos creando abstracciones innecesarias?
- ¿Podemos resolverlo con menos código y dependencias?

Incluye auditorías de simplificación y refactorización.

**Límite de evidencia:** el porcentaje del título es una afirmación del video, no un benchmark independiente ni una garantía universal.

### 7. Así creo skills de IA que realmente uso todos los días (7 tips) — Fazt
https://youtu.be/oZTXrgHRi-k

Ideas:
- Skills pequeñas y reutilizables.
- Una responsabilidad por skill.
- Instrucciones concretas y parametrizadas.
- Procedimientos repetibles.
- Scripts para operaciones deterministas.
- Evitar skills gigantes con responsabilidades mezcladas.
- Reutilizar workflows en distintos modelos y herramientas.

El video también contiene promoción de servicios externos; esa parte no es evidencia sobre diseño de harness.

### 8. MiniMax M3.1 Flash — análisis de modelo y plan de código
https://youtu.be/pJ92bxQj36A

Video sobre MiniMax M3.1 Flash y su uso para programación con agentes.

Ideas:
- Un agente realiza múltiples llamadas por tarea: lectura, edición, comandos, tests y correcciones.
- El caching de contexto puede cambiar mucho el coste real.
- Evaluar modelos en repositorios existentes, no solo en generación aislada.
- Un modelo económico puede servir para trabajo repetitivo y tareas acotadas.

**Límite:** precios, planes, cuotas y benchmarks del video son históricos. Verificar antes de tomar decisiones comerciales.

### 9. 5 herramientas open source que cambiarán tu flujo de trabajo — Fazt
https://youtu.be/pDN4zR8blwM

Menciona Zed, WezTerm, Obsidian, Raspberry Pi y OpenClaw.

Lecciones:
- Priorizar herramientas abiertas, configurables y adaptables.
- No cambiar editor o terminal por moda.
- Obsidian puede ser interfaz de documentación, pero no debe duplicar innecesariamente la memoria persistente.
- OpenClaw representa otro tipo de agente persistente, no un reemplazo automático de Pi.
- Mantener el entorno ligero.

### 10. Dejé de pagar 4 suscripciones de IA por ESTOS repos — Fazt
https://youtu.be/5JJgfcJxyyg

Menciona proyectos como Archify, Omniroute, Herdr, Orca y herramientas para agentes.

Aplicación:
- Herdr ya forma parte del entorno del usuario y debe evaluarse como gestor de sesiones, no sustituirse sin motivo.
- Archify puede ayudar con documentación visual y arquitectura.
- Omniroute tiene sentido si routing multi-provider aporta ahorro o resiliencia medible.
- No añadir una segunda capa de observabilidad si Herdr y Pi ya resuelven la necesidad.
- Revisar compatibilidad, mantenimiento y seguridad antes de instalar.

## 2.2. Videos añadidos posteriormente: harness y software factories

### 11. I deleted 90% of my harness (And It Got Better) — Philipp Schmid, Google DeepMind
https://youtu.be/AnUH-wLTizU

Experimento que compara harnesses con herramientas especializadas frente a un agente con una herramienta principal Bash.

Ideas:
- Las herramientas finas pueden aumentar turnos y tokens.
- Un modelo capaz puede agrupar operaciones en una sola llamada.
- Bash permite scripts, pipelines, búsquedas y ediciones coordinadas.
- El agente puede invocarse a sí mismo desde el entorno si el diseño lo permite.
- No necesariamente se requieren herramientas separadas de planificación, memoria o edición si el filesystem y los scripts ya cubren esos usos.
- La calidad puede ser similar mientras el coste por tarea cambia.
- Evaluar tokens, llamadas, latencia y coste, no solo tasa de éxito.

El ponente muestra un conjunto propio de aproximadamente 350 tareas y comparaciones de harnesses. Esto no demuestra que Bash sea siempre mejor: demuestra que hay que medir el overhead del harness.

**Decisión:** auditar las herramientas de Pi y eliminar redundancias. Mantener herramientas especializadas cuando aporten valor que Bash no ofrece, por ejemplo entrada visual de imágenes o interfaces seguras de alto nivel.

### 12. Ontologies as Guardrails for Agents — Frank Coyle, UC Berkeley
https://youtu.be/438fSpJ-FjE

Propone complementar agentes probabilísticos con estructuras lógicas y conocimiento formal.

Conceptos:
- Neurosymbolic AI: razonamiento probabilístico dentro, restricciones lógicas fuera.
- Taxonomía: vocabulario, términos y sinónimos compartidos.
- Ontología: clases, jerarquías, propiedades y relaciones.
- Knowledge Graph: entidades y hechos concretos.
- Guardrails: reglas que pueden comprobarse sobre el modelo de dominio.

Tecnologías mencionadas:
- RDF.
- RDFS.
- OWL.
- Schema.org.
- FOAF.
- SKOS.
- Knowledge Graphs.
- Provenance.

Ejemplos:
- Clases y subclases.
- Dominio y rango de relaciones.
- Propiedades transitivas e inversas.
- Identidad de entidades.
- Reglas de consistencia.

Aplicación:
- Data Engineering.
- Sistemas empresariales.
- Modelos de datos.
- Contratos y relaciones.
- Agentes que deben respetar invariantes de negocio.

**Decisión:** ontologías como capacidad opcional por proyecto. No construir un grafo universal. Engram y las ontologías resuelven problemas diferentes.

### 13. 12 Rules for a Software Factory That Doesn't Ship Slop — Dex Horthy, Factory
https://youtu.be/-NFMsM2y0Vk

Presenta Software Factory como buena ingeniería con agentes en el paso de construcción, no como una categoría mágica de producto.

Conceptos:
- Forward pressure: introducir trabajo en el sistema.
- Back pressure: testing, review, CI, lint y barreras que evitan que trabajo defectuoso avance.
- Planificar lo suficiente antes de construir.
- No sobreplanificar: hay decisiones que solo pueden resolverse al interactuar con el código.
- Mantener comprensión del sistema.
- Los modelos pueden introducir degradación o patrones de baja calidad a lo largo del tiempo.
- Evaluar código más allá de si pasa tests.
- Reglas de lint y arquitectura para bloquear patrones no deseados.
- Feature flags y experimentación controlada.
- Evals continuas.
- Unificar planes, specs, decisiones y código.
- La revisión humana sigue teniendo valor.

**Slop Code Bench:** el video menciona un benchmark de calidad de código todavía lejos de estar saturado, con puntuaciones bajas incluso para modelos avanzados. El éxito en tareas o tests convencionales no garantiza buen diseño, mantenibilidad o evolución de un codebase. Consultar el paper y su versión concreta antes de usar cifras como métrica definitiva.

### 14. Rethinking Claude Code Best Practices — Lydia Hallie, Anthropic
https://youtu.be/vlfCjWuv4es

Explica cómo cambian las prácticas cuando los modelos pueden trabajar durante más tiempo, verificar resultados y coordinar sesiones.

Principios:
- Los modelos más capaces necesitan menos instrucciones obvias.
- Las reglas permanentes deben conservar información que el agente no puede inferir del repositorio.
- Exceso de instrucciones puede distraer y empeorar rendimiento.
- La supervisión humana puede trasladarse al modelo, al harness o al entorno.
- Los permisos no sustituyen al sandbox.
- Una herramienta autorizada puede ejecutar scripts con efectos secundarios no visibles en la llamada inicial.
- El sistema operativo debe restringir archivos, red, directorios y procesos cuando sea necesario.
- Verificar durante la ejecución, no solo al final.
- Hooks pueden ejecutar checks obligatorios.
- CI debe aplicar las mismas comprobaciones independientemente del agente que produjo el cambio.
- Reviewer con contexto fresco e independencia del implementador.
- La cantidad de revisión humana depende del riesgo.
- El orquestador puede coordinar sesiones y evaluar resultados mientras workers implementan.

**Decisión:** reforzar seguridad por capas: permisos, sandbox, entorno aislado, verificaciones y CI.

### 15. Why Cloudflare Became a Neolab — Michelle Chen, Cloudflare
https://youtu.be/cYcYfM9Mvwo

Presenta la combinación de modelos especializados de decisión y extracción con LLMs de razonamiento.

Conceptos:
- System 1: decisiones rápidas y tareas especializadas.
- System 2: razonamiento general y profundo.
- Decision models: seleccionar rutas, herramientas o acciones.
- Extraction models: extraer información estructurada de texto, logs y entradas desordenadas.
- Reducir la cantidad de contexto enviado al modelo principal.
- Utilizar modelos pequeños para tareas de alto volumen y baja complejidad.
- Reservar el LLM general para decisiones que necesitan razonamiento.

Ejemplos:
- Seleccionar un subconjunto de herramientas de una lista extensa.
- Extraer identificadores y campos de un issue.
- Extraer errores relevantes de cientos de líneas de logs.
- Enviar al LLM principal solo la información importante.

**Decisión:** evaluar modelos especializados para clasificación, extracción y routing. Validar sus salidas con schemas y reglas deterministas. Medir el coste adicional de las llamadas.

### 16. Build a Better Software Factory with Claude Code — ZazenCodes
https://youtu.be/RiaTyJ2POVo

Implementación demostrativa de Software Factory con GitHub Issues, subagentes y scripts deterministas.

Pipeline:
1. Intake.
2. Spec.
3. Build.
4. Gate.
5. Review.
6. Approve.
7. PR y merge según política.

Elementos:
- Intake evalúa alcance, riesgo y si hace falta información humana.
- Spec documenta el trabajo.
- Builder implementa.
- Gate ejecuta verificaciones deterministas.
- Reviewers especializados revisan en paralelo.
- Un fallo puede regresar al builder.
- Approver decide si necesita intervención humana.
- Scripts controlan cola y estados.
- Dashboard muestra progreso y evidencias.
- Concurrencia limitada.

Lección:
- La orquestación debe tener una columna vertebral determinista.
- El LLM no debe ser el único responsable de recordar el orden de los pasos.
- Observabilidad por trabajo ayuda a depurar el sistema.
- Un reviewer débil puede generar falsos positivos y más iteraciones.
- Aprobación técnica y autorización para fusionar son decisiones distintas.

---

# 3. Repositorios y documentación técnica

## 3.1. Repositorio del proyecto del usuario

**Prim / harness:** https://github.com/bit-crew/prim/tree/main/harness

README raíz: https://github.com/bit-crew/prim/blob/main/README.md

El README raíz describe Prim como un núcleo operativo self-service y soberano, provisionado en cuentas propias, con datos, servicios, identidad, permisos y una capa de IA.

Durante la revisión actual se pudo recuperar el README raíz de `bit-crew/prim`. Las consultas de `harness/README.md`, `harness/AGENTS.md` y `harness/package.json` en la rama por defecto devolvieron 404. Por tanto, este documento no es una auditoría del código interno actual de `harness`. La ruta compartida debe inspeccionarse de nuevo en el repositorio/ref correctos antes de implementar.

## 3.2. Gentle AI, Gentle Shell y Engram

### Gentleman Programming
https://gentlemanprogramming.com/

Ecosistema del que forman parte Gentle AI, Gentle Shell y Engram.

### Gentle AI
https://github.com/Gentleman-Programming/gentle-ai

Configuración, políticas, integración y distribución de componentes para agentes.

Documentación:
- README: https://github.com/Gentleman-Programming/gentle-ai/blob/main/README.md
- Usage / ODD: https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/usage.md
- Organic RDD: https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/architecture/organic-rdd.md
- Review integration: https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/review-integration.md

### Gentle Shell
https://github.com/Gentleman-Programming/gentle-shell

Runtime/workspace Pi-native. Integra sesiones, agentes paralelos, tareas, diffs, permisos, review y workflow ODD.

Referencias:
- README: https://github.com/Gentleman-Programming/gentle-shell
- Delegated verification: https://github.com/Gentleman-Programming/gentle-shell/blob/main/docs/delegated-verification.md
- Orchestrator verification: https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator-verification.md
- Orchestrator: https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator.md
- Referencia ODD y runtime: revisar `docs/` y `odd/` del repositorio.

### Engram
https://github.com/Gentleman-Programming/engram

Sistema de memoria persistente para agentes de desarrollo. Go, SQLite y FTS5; expone capacidades por CLI, MCP, HTTP API y TUI.

Documentación:
- README: https://github.com/Gentleman-Programming/engram
- Technical reference: https://github.com/Gentleman-Programming/engram/blob/main/DOCS.md
- Pi plugin: https://github.com/Gentleman-Programming/engram/blob/main/plugin/pi/README.md

### Pi
https://github.com/badlogic/pi-mono

Runtime/orquestador que el proyecto considera como base.

### Herdr
Herramienta de gestión de sesiones y agentes mencionada en la investigación y utilizada por el usuario. Aparece también en el video de Fazt sobre repositorios de agentes. Debe conservarse mientras aporte gestión remota/visual sin duplicar responsabilidades de Pi o Gentle Shell.

No se fija aquí una URL de repositorio porque no se estableció una referencia canónica en las fuentes compartidas.

## 3.3. ECC — Everything Claude Code

Repositorio compartido:
https://github.com/affaan-m/ecc

ECC es un conjunto amplio de componentes:
- Agents.
- Skills.
- Hooks.
- Rules.
- Commands.
- Scripts.
- Continuous Learning.
- Instincts.
- Memory.
- Security.
- Evals.
- Subagent orchestration.
- Parallelization.

Conceptos:
- Continuous Learning: extraer patrones de sesiones.
- Instincts: observaciones pequeñas con confianza/madurez.
- Promoción de patrones a reglas o skills cuando exista evidencia.
- Hooks para operaciones deterministas.
- Memory Vault.
- Progressive Disclosure.
- Iterative Retrieval.
- Seguridad y sanitización.
- Evaluación de agentes y skills.
- Git worktrees para paralelismo.

ECC debe utilizarse como catálogo de patrones, no como pack que se instala completo sin análisis.

## 3.4. P Stack

Videos compartidos:
- https://youtu.be/4wBVuj2an8E
- https://youtu.be/O_zcc6Xl12g
- https://youtu.be/PXd2KzUhDUc
- https://youtu.be/MN9dGgmLyso

La referencia original se presenta como plugin/workflows de Lauren Tan para Cursor. Las copias o ports de terceros no deben confundirse con el repositorio original. Si se estudia una implementación, verificar procedencia, licencia y diferencias respecto del upstream.

## 3.5. Proyectos adyacentes

Mencionados en videos o conversaciones:
- Archify: diagramas y mapas visuales del código.
- Omniroute: routing de modelos/proveedores.
- Orca: visualización/gestión de agentes.
- OpenClaw: agentes persistentes y automatización.
- Gentleman.Dots: configuración de entorno.
- Zed: editor.
- WezTerm: terminal.
- Obsidian: notas/documentación.
- Control Glass: automatización de UI.
- Slop Code Bench: benchmark de calidad de código.
- Bombadil: property-based UI testing mencionado en el contexto de la charla de Lauren.

No son requisitos de la arquitectura. Su adopción debe justificarse por una capacidad concreta que no esté resuelta.
"""
p.write_text(part, encoding="utf-8")
print(f"Parte 1 guardada: {p.stat().st_size:,} bytes")

Parte 1 guardada: 23,126 bytes

from pathlib import Path
p = Path("/mnt/data/investigacion_harness_agentes.md")
part = r"""

---

# 4. Análisis de Gentle: el fundamento conceptual

Gentle es la referencia más importante para la filosofía operativa del harness. No debe resumirse como “Pi con memoria y subagentes”.

Sus tres fundamentos:
1. Engram: continuidad del conocimiento.
2. ODD: continuidad y estructura adaptativa del trabajo.
3. RDD: confianza basada en evidencia sobre un candidato concreto.

## 4.1. Engram: memoria con protocolo de escritura y recuperación

Engram no debe utilizarse como un almacén indiscriminado de transcripciones. Su modelo es memoria curada, persistente, indexada y recuperable por proyecto.

### Arquitectura técnica

- Go.
- SQLite.
- FTS5 para búsqueda full-text.
- Índices y metadatos.
- CLI.
- MCP.
- HTTP API.
- TUI.
- Integración con varios agentes, incluido Pi.

### Búsqueda textual

La búsqueda primaria documentada es FTS5, no una dependencia obligatoria de embeddings vectoriales.

La documentación técnica describe:
- Búsqueda sobre título, contenido, nombre de herramienta, tipo y proyecto.
- Filtros por proyecto, scope y tipo.
- Modo `all` o `any`.
- Normalización que permite coincidencias sin distinguir acentos.
- Trigram matching para coincidencias parciales a partir de tres caracteres.
- Fallback para consultas cortas.
- Formato compacto de respuesta.
- Recuperación completa por ID.

No asumir un algoritmo concreto de ranking como BM25 sin verificar la implementación exacta de la versión instalada. FTS5 es el mecanismo documentado; la configuración de ranking puede variar.

### Política de recuperación

Patrón progresivo:

1. `mem_current_project`: confirmar proyecto y origen de resolución.
2. `mem_context`: recuperar contexto reciente de sesión.
3. `mem_search`: encontrar observaciones relevantes.
4. `mem_timeline`: recuperar contexto cronológico alrededor de una observación.
5. `mem_get_observation`: recuperar contenido completo.

No cargar todas las memorias al iniciar cada tarea.

### Política de escritura

Guardar conocimiento duradero:
- Decisiones.
- Bugs resueltos.
- Descubrimientos.
- Convenciones.
- Configuraciones.
- Preferencias persistentes.
- Restricciones del usuario.
- Soluciones que probablemente se reutilizarán.
- Handoffs de sesión.

No guardar:
- Cada turno.
- Dumps de herramientas.
- Logs completos sin síntesis.
- Información redundante con el repositorio.
- Hipótesis como hechos.
- Datos sensibles que no deban persistir.

Formato de observación útil:

```text
What:
Qué se descubrió o cambió.

Why:
Por qué importa.

Where:
Archivos, componentes o partes del sistema afectados.

Learned:
Qué debe recordar el agente para la próxima ocasión.
```

### Topics estables

Para conocimiento evolutivo, reutilizar `topic_key` estable, por ejemplo:
- `architecture/auth-model`
- `data/pipeline-recovery`
- `agent/memory-policy`

Actualizar la memoria existente cuando se trata del mismo tema, en vez de generar recuerdos contradictorios.

### Ciclo de sesión

Al terminar trabajo relevante:
- Guardar decisiones y descubrimientos.
- Guardar un resumen de sesión con objetivo, instrucciones, descubrimientos, trabajo realizado, próximos pasos y archivos relevantes.
- Tras compactación, persistir primero el handoff y después recuperar el contexto reciente.
- Revisar memorias obsoletas o contradictorias cuando corresponda.

### Compact retrieval

El formato `compact` devuelve resumen, previews y metadatos, sin contenido completo. Después se recupera el detalle de los candidatos relevantes.

Esto reduce el contexto y evita que una búsqueda inicial introduzca grandes bloques de memoria.

### Relaciones y lifecycle

La documentación actual también contempla:
- Estados de memoria como `active` y `needs_review`.
- `review_after`.
- Relaciones entre observaciones.
- Detección de conflictos.
- Revisión y juicio de memorias.

Esto refuerza que la memoria necesita mantenimiento y evaluación, no solo inserción y búsqueda.

### FTS5 frente a vectores

Ventajas de FTS5:
- Simple.
- Local.
- Económico.
- Determinista en su índice.
- Sin servicio de embeddings obligatorio.
- Fácil de inspeccionar y operar.
- Bueno para nombres de archivos, símbolos, conceptos y términos técnicos.

Limitaciones:
- No entiende automáticamente equivalencia semántica entre expresiones muy distintas.
- Puede fallar si la consulta no comparte vocabulario con la memoria.
- La expansión de consulta puede ser necesaria.

Mejora posible:
1. Buscar con términos originales.
2. Reformular con sinónimos y nombres técnicos si el resultado es pobre.
3. Probar `any` cuando `all` sea restrictivo.
4. Recuperar compactos.
5. Abrir los recuerdos relevantes.
6. Utilizar vectores solo si las evaluaciones demuestran una brecha real de recall.

No introducir embeddings solo por tendencia.

## 4.2. ODD: Organic Driven Development

ODD define cómo debe trabajar el agente de forma adaptativa. No es simplemente “hacer un plan”.

Principios:
- Se aplica como workflow por defecto.
- Primero determina si el usuario autorizó cambios.
- Consultas, explicaciones, investigaciones y propuestas permanecen en modo read-only.
- Explora el código y los requisitos antes de modificar.
- Resuelve incertidumbres reales, no inventa preguntas.
- La investigación se adapta a incertidumbre y consecuencias.
- El trabajo pequeño y entendido permanece pequeño.
- El trabajo sustancial y autorizado recibe un documento de feature recuperable.
- Ese documento concentra intención, tareas, decisiones, progreso y evidencia.
- El estado se refleja en memoria cuando Engram está disponible.
- El desarrollo test-first se aplica cuando hay un test ejecutable y un resultado esperado claro.
- El agente implementa unidades revisables y conserva contexto para reanudar.

### Resume test

Una tarea es pequeña cuando:
- El resultado se entiende.
- No queda una decisión de producto/diseño abierta.
- El cambio está acotado.
- Si la sesión se interrumpe, otra persona puede continuar con la solicitud original y el diff.

Una tarea es grande cuando el estado no puede recuperarse de la solicitud y el diff, o cuando hay dependencias, esperas externas, varios entregables o riesgo de perder requisitos.

El tamaño no debe decidirse por cantidad de archivos, líneas, comandos, tests o porque el usuario pida una lista de tareas.

### Workflow

1. Autorizar.
2. Explorar.
3. Resolver incertidumbre.
4. Diseñar o especificar si la tarea lo necesita.
5. Implementar por unidades.
6. Ejecutar verificaciones proporcionadas.
7. Actualizar estado y evidencia.
8. Dejar handoff recuperable.

ODD evita dos extremos:
- Improvisar cambios grandes sin entender el sistema.
- Convertir cada tarea pequeña en una burocracia de PRD, plan, tickets y subagentes.

## 4.3. RDD: Receipt-Driven Development

RDD aporta una arquitectura de revisión basada en un candidato exacto.

Principio:
- La implementación termina antes de revisar.
- El sistema identifica y congela el candidato.
- La revisión se ejecuta sobre ese candidato.
- Las evidencias pertenecen a esa versión.
- La autoridad de revisión no puede reutilizarse para otro cambio.
- La entrega sigue bajo la política del repositorio y la autoridad humana.

### Separación de responsabilidades

- El runtime transporta solicitudes y resultados.
- La capa nativa controla el lifecycle de review.
- El sistema determina riesgo y alcance.
- Los revisores aportan hallazgos.
- El sistema aplica límites de corrección y consumo de autoridad.
- El usuario conserva el control de delivery.

### Lo que RDD no significa

Una aprobación técnica no autoriza automáticamente:
- Commit.
- Push.
- Pull request.
- Merge.
- Deploy.
- Cambios de infraestructura.
- Acciones externas irreversibles.

### Importancia del candidato inmutable

Si el código cambia después de la revisión, la aprobación anterior no debe considerarse válida para el nuevo candidato. La evidencia debe identificar qué versión fue revisada.

### Verificación y review no son equivalentes

Tests y verificación funcional comprueban comportamiento. Review analiza diseño, errores, riesgos y calidad. Ambos pueden ser necesarios.

Una revisión de código no sustituye tests, build, verificación UI, validación de requisitos ni verificación independiente en casos de alto riesgo.

### Aplicación al harness

Adoptar la filosofía de RDD incluso si no se reutiliza literalmente toda la implementación:
- Identificador del candidato.
- Diff o tree congelado.
- Riesgo.
- Lentes de revisión.
- Hallazgos.
- Evidencia.
- Correcciones acotadas.
- Estado terminal.
- Autoridad no reutilizable.

---

# 5. P Stack, Software Factory y confianza

## 5.1. P Stack: ingeniería por etapas

P Stack ofrece un repertorio de workflows para tareas de ingeniería reales. No debe imponerse completo a cada tarea.

### Investigación
- Aprender cómo funciona el sistema.
- Aprender por qué está diseñado así.
- Identificar dependencias y contratos.
- Investigar el impacto de un cambio.
- Entender el dominio antes de tocar código.

### Diseño
- Proponer alternativas.
- Comparar modelos o enfoques cuando la decisión sea importante.
- Interrogar las propuestas.
- Consolidar una solución.
- Registrar decisiones relevantes.

### Build
- Implementar en unidades pequeñas.
- Usar TDD cuando sea apropiado.
- Respetar arquitectura y estándares del proyecto.
- Evitar generar más código del necesario.

### Test
- Ejecutar tests.
- Levantar el entorno real.
- Verificar flujos E2E.
- Capturar evidencia.
- Reproducir bugs.
- Corregir hasta cumplir criterios.

### Review
- Revisar diff.
- Detectar complejidad innecesaria.
- Comprobar restricciones arquitectónicas.
- Evaluar calidad, seguridad y mantenibilidad.

### Ship
- Preparar cambios y PR.
- CI.
- Revisión.
- Entrega según permisos.

La secuencia es una caja de herramientas, no una ceremonia obligatoria.

## 5.2. Trust Ladder

Autonomía progresiva:
1. Asistencia.
2. Ejecución verificada.
3. Revisión independiente.
4. Entrega autónoma reversible.
5. Operación autónoma monitorizada.

La confianza debe ganarse con evidencia. No todos los proyectos ni acciones deben alcanzar el mismo nivel.

## 5.3. Inner loop

Trabajo dentro del repositorio:
- Investigar.
- Diseñar.
- Implementar.
- Probar.
- Corregir.
- Revisar.
- Entregar.

## 5.4. Outer loop

Captura de eventos externos:
- Issues.
- Bugs.
- CI.
- Mensajes.
- Solicitudes.
- Cambios externos.
- Alertas.

El outer loop transforma eventos en trabajo estructurado y puede activar workflows. Es una fase posterior, no requisito inicial.

## 5.5. Work queue y coordinator

El coordinador no debe ser un agente permanente que haga todo.

Debe:
- Agrupar tareas relacionadas.
- Detectar dependencias.
- Evitar duplicaciones.
- Delegar tareas independientes.
- Supervisar resultados.
- Mantener un backlog de observaciones.
- Decidir cuándo es útil paralelizar.

La work queue permite agrupar smells, errores y oportunidades de mejora para resolver causas raíz en lugar de tratar cada síntoma aisladamente.

---

# 6. Calidad: de instrucciones a restricciones deterministas

La idea transversal de Lauren Tan, Dex Horthy y Lydia Hallie es que las instrucciones no son el mecanismo más fiable para garantizar calidad.

Jerarquía recomendada:

1. Diseño de arquitectura y límites de módulos.
2. APIs, tipos e invariantes.
3. Lint y análisis estático.
4. Tests y CI.
5. Verificación runtime/E2E.
6. Revisión independiente.
7. Instrucciones, skills y documentación para aquello que necesita juicio.

Ejemplos:
- Si un agente importa repetidamente desde una capa prohibida, crear una regla de lint.
- Si repite un bug de serialización, añadir un test.
- Si usa un patrón arquitectónico incorrecto, corregir la estructura o introducir una restricción.
- Si olvida un workflow no determinista, crear una skill o hook apropiado.

No convertir cada corrección en una nueva línea de `AGENTS.md`.

## 6.1. Correctness no es quality

Un test verde demuestra que se cumplieron los casos comprobados. No demuestra automáticamente buen diseño, mantenibilidad, eficiencia, arquitectura adecuada, ausencia de deuda o seguridad completa.

La evaluación debe tener varias dimensiones.

## 6.2. Feature maps

Mapa de:
- Funcionalidades.
- Ubicación en el repositorio.
- Dependencias.
- Interfaces.
- Flujos.
- Datos.
- Cómo ejecutar o reproducir cada funcionalidad.

Permite que el agente investigue bugs y funcionalidades sin explorar todo el sistema desde cero.

## 6.3. Feedback loop

Ciclo:
1. Implementar.
2. Ejecutar.
3. Observar.
4. Comparar con la intención.
5. Diagnosticar.
6. Corregir.
7. Repetir.

Debe tener límite de intentos, presupuesto y condiciones de parada.

## 6.4. Agent evals

Una skill no se considera buena porque esté bien redactada.

Debe evaluarse con tareas reales:
- Tarea de referencia.
- Resultado esperado.
- Métricas.
- Ejecuciones repetidas.
- Comparación antes/después.
- Coste y latencia.
- Regresiones.

---

# 7. Simplificación del harness: Philipp Schmid y Ponytail

## 7.1. Herramientas mínimas

El experimento de Philipp Schmid sugiere que las herramientas especializadas pueden generar overhead cuando el modelo ya puede realizar operaciones equivalentes mediante Bash.

Ejemplo:
- Leer varios archivos en llamadas separadas.
- Buscar símbolos con herramientas específicas.
- Editar cada archivo con una llamada independiente.

Un modelo capaz puede ejecutar una búsqueda y escribir un script que realice varias modificaciones coordinadas.

### Propuesta

Auditar todas las herramientas:
- ¿Aporta capacidad nueva?
- ¿Es más segura?
- ¿Es más eficiente?
- ¿Reduce errores?
- ¿Mejora la observabilidad?
- ¿Evita una limitación real de Bash?

Si no aporta nada, eliminarla.

No asumir que Bash es siempre la mejor interfaz. Herramientas específicas pueden ser necesarias para imágenes y contenido multimodal, APIs externas, schemas estrictos, permisos granulares, side effects controlados o interfaces difíciles de auditar desde comandos genéricos.

## 7.2. CLI antes que MCP redundante

Si MCP solo envuelve una CLI, preferir CLI cuando sea suficiente. Usar MCP cuando aporte integración real, estado estructurado o capacidad que no exista en CLI.

## 7.3. Simplify

Antes de añadir código:
- ¿Hace falta?
- ¿Ya existe?
- ¿Se puede reutilizar?
- ¿La librería estándar lo resuelve?
- ¿Una dependencia existente lo resuelve?
- ¿Se está creando una abstracción sin valor?
- ¿La interfaz necesita esa complejidad?

Auditar dead code, feature flags abandonadas, factories innecesarias, interfaces con una sola implementación, servicios y capas redundantes y dependencias injustificadas.

"""
with p.open("a", encoding="utf-8") as f:
    f.write(part)
print(f"Parte 2 añadida. Tamaño acumulado: {p.stat().st_size:,} bytes")

Parte 2 añadida. Tamaño acumulado: 37,847 bytes

from pathlib import Path
p = Path("/mnt/data/investigacion_harness_agentes.md")
part = r"""

---

# 8. Ontologías y conocimiento formal

Frank Coyle propone un enfoque neurosimbólico:
- LLM para interpretar, generalizar y razonar.
- Ontología para definir el dominio.
- Reglas para restringir.
- Knowledge Graph para representar hechos y relaciones.

## 8.1. Diferencias

**Taxonomía:** clasificación jerárquica de términos.

**Ontología:** definición formal de entidades, propiedades y relaciones.

**Knowledge Graph:** instancias y hechos concretos conectados por relaciones.

**Reglas:** restricciones e inferencias verificables.

## 8.2. Cuándo usarlo

Aporta valor si:
- Hay vocabulario ambiguo.
- Hay muchas entidades y relaciones.
- Existen reglas de negocio estrictas.
- El agente debe razonar sobre dependencias.
- Hay requisitos de trazabilidad.
- El dominio cambia y las reglas deben compartirse entre agentes.

No aporta suficiente valor para tareas triviales, repositorios pequeños sin dominio complejo o proyectos donde el esquema de tipos y la documentación ya sean suficientes.

## 8.3. Complementariedad con Engram

Engram conserva experiencias, decisiones y conocimiento recuperable. La ontología define qué conceptos existen y qué relaciones/reglas son válidas.

Ejemplo:
- Memoria: “Este pipeline falló porque el dataset se publicó antes de completar la carga”.
- Ontología: “Un pipeline produce un dataset; un dataset solo se publica cuando su estado es `validated`; un job de publicación requiere un dataset validado”.

La primera es experiencia; la segunda es una regla de dominio.

---

# 9. Modelos especializados: System 1 y System 2

El video de Cloudflare propone reservar el LLM general para razonamiento complejo y delegar tareas repetitivas a modelos especializados.

## 9.1. System 1
- Clasificación.
- Routing.
- Extracción.
- Normalización.
- Selección de herramientas.
- Detección de intención.
- Transformación de logs a estructuras.

## 9.2. System 2
- Planificación.
- Arquitectura.
- Debugging complejo.
- Decisiones con tradeoffs.
- Implementación difícil.
- Revisión crítica.

## 9.3. Flujo combinado

1. Modelo especializado filtra o extrae.
2. Script/API realiza operaciones deterministas.
3. LLM principal recibe contexto reducido.
4. LLM razona y ejecuta.
5. Validación determinista comprueba la salida.

## 9.4. Casos en el harness

- Clasificar complejidad de tareas.
- Extraer errores relevantes de logs.
- Clasificar memorias antes de guardarlas.
- Extraer criterios de aceptación.
- Seleccionar herramientas.
- Normalizar solicitudes.
- Filtrar resultados de búsqueda.

No introducir un segundo modelo por defecto. El coste total debe ser inferior al ahorro conseguido.

---

# 10. Seguridad y autonomía

Lydia Hallie aporta una distinción esencial:

> **Permisos no equivalen a sandbox.**

Una regla puede bloquear una llamada, pero una llamada autorizada puede ejecutar scripts o dependencias con efectos secundarios.

## 10.1. Tres niveles

### Bajo riesgo
- Lectura.
- Búsqueda.
- Análisis.
- Tests.
- Inspección.

Autonomía alta.

### Riesgo medio
- Edición de código.
- Configuración local.
- Dependencias.
- Refactors.

Autonomía condicionada por alcance, Git, tests y rollback.

### Alto riesgo
- Borrado.
- Secretos.
- Infraestructura.
- Deploy.
- Acciones externas irreversibles.
- Modificación de datos de producción.

Aprobación explícita o control equivalente.

## 10.2. Capas de seguridad

- Deny rules para operaciones prohibidas.
- Permisos mínimos.
- Sandbox de filesystem y red.
- Aislamiento de procesos hijos.
- Secretos fuera del contexto del modelo.
- Entorno efímero para tareas no confiables.
- Registro de acciones.
- Checkpoints y rollback.
- CI y validación antes de publicar.

La seguridad debe imponerse desde el entorno y el sistema operativo, no solo mediante texto.

## 10.3. Acciones externas

La aprobación de un cambio no debe implicar automáticamente autorización para commit, push, merge, deploy, enviar mensajes o modificar sistemas externos. La autoridad debe estar separada.

---

# 11. Software Factory: pipeline propuesto

Combinar Gentle, P Stack, Dex Horthy, Lydia Hallie y ZazenCodes.

## 11.1. Pipeline lógico

```text
Input / Issue / Request
        |
        v
Intake: intención, autorización, alcance y riesgo
        |
        v
Explore: código, memoria, dependencias y evidencia
        |
        v
Decision: directo, planificado o complejo
        |
        +---- tarea pequeña -------------------+
        |                                      |
        v                                      |
Spec / Feature Document (si hace falta)        |
        |                                      |
        v                                      |
Build / Implement                              |
        |                                      |
        v                                      |
Deterministic Gate: lint, types, tests, build  |
        |                                      |
        v                                      |
Functional Verification                       |
        |                                      |
        v                                      |
Independent Review / RDD                       |
        |                                      |
        +---- corrección acotada ---------------+
        |
        v
Evidence + Candidate State
        |
        v
Delivery decision (separada)
        |
        v
Handoff + Engram + Learning
```

## 11.2. Intake

Determinar:
- ¿Qué quiere el usuario?
- ¿Autorizó cambios?
- ¿Qué resultado espera?
- ¿Qué restricciones existen?
- ¿Qué riesgo tiene?
- ¿Qué información falta?
- ¿Vale la pena implementarlo?

## 11.3. Spec

Solo para tareas sustanciales.

Debe contener:
- Objetivo.
- Alcance.
- No objetivos.
- Restricciones.
- Criterios de aceptación.
- Plan por unidades.
- Dependencias.
- Riesgos.
- Evidencia esperada.
- Estado y siguientes pasos.

Mantener una fuente única de verdad, no varios documentos que se contradigan.

## 11.4. Build

- Implementación por unidades.
- TDD cuando exista prueba determinista aplicable.
- Límites claros para subagentes.
- Scripts para cambios repetitivos.
- Evitar cambios fuera del alcance autorizado.

## 11.5. Gate

Comprobaciones baratas primero:
- Format.
- Lint.
- Typecheck.
- Tests focalizados.
- Tests de regresión.
- Build.

Si falla, volver al implementador con el error concreto.

## 11.6. Verification

Según el tipo de cambio:
- Tests.
- E2E.
- Browser.
- UI.
- Screenshots.
- Logs.
- Reproducción de bug.
- Verificación de rendimiento.
- Contratos y schemas.

## 11.7. Review

- Review independiente.
- Contexto fresco.
- Reviewer suficientemente capaz.
- Riesgo proporcional.
- Hallazgos concretos y reproducibles.
- No repetir reviews sin razón.
- No aceptar hallazgos especulativos como bugs.

## 11.8. Approve y delivery

Separar:
- Resultado técnicamente correcto.
- Candidato revisado.
- Autorización para commit.
- Autorización para push.
- Autorización para PR.
- Autorización para merge.
- Autorización para deploy.

---

# 12. Arquitectura objetivo para el proyecto

## 12.1. Pi: orquestador principal

Responsabilidades:
- Interpretar intención.
- Elegir modo de trabajo.
- Recuperar contexto.
- Seleccionar modelo.
- Elegir herramientas.
- Delegar si conviene.
- Supervisar verificación.
- Mantener responsabilidad final.

No crear varios orquestadores permanentes que compitan.

## 12.2. Herdr: interfaz y gestión de sesiones

Conservar como capa de gestión/observabilidad de sesiones y agentes mientras no duplique innecesariamente capacidades de Pi o Gentle Shell.

## 12.3. Context Engine

- Engram.
- Memoria de sesión.
- Resúmenes.
- Handoffs.
- Instincts.
- Feature maps.
- ADRs.
- Recuperación contextual.
- Caché.

## 12.4. Workflow Engine

Skills compactas, bajo demanda:
- `clarify`
- `plan`
- `research`
- `debug`
- `simplify`
- `verify`
- `review`
- `attack`
- `learn`
- `recall`
- `design`

No todas deben estar siempre activas.

## 12.5. Execution Engine

- Bash.
- CLI.
- Scripts.
- APIs.
- Pi tools.
- Subagentes.
- Git worktrees.
- Playwright/CDP.
- Automatización gráfica cuando no exista interfaz más determinista.

Orden de automatización:
1. API.
2. CLI.
3. DOM/CDP/Playwright.
4. Computer Use / clicks.

## 12.6. Trust Engine

- RDD.
- Guardrails.
- Sandbox.
- Lint.
- Tipos.
- Tests.
- E2E.
- Review.
- CI.
- Evidencias.
- Rollback.

## 12.7. Learning & Evaluation Engine

- Instincts.
- Extracción de patrones.
- Evals.
- Evaluación de skills.
- Quality sampling.
- Benchmark de modelos y harnesses.
- Promoción controlada de patrones a reglas.

## 12.8. Cost & Performance transversal

- Selección de modelos.
- Contexto selectivo.
- Caching.
- Batch operations.
- Límites de tokens.
- Límites de tiempo.
- Límites de coste.
- Concurrencia.
- Reintentos acotados.
- Medición del coste por tarea.

---

# 13. Modos adaptativos

## Modo 1: Directo

Para tareas claras, pequeñas y de bajo riesgo.

1. Entender.
2. Recuperar contexto mínimo.
3. Inspeccionar.
4. Implementar.
5. Verificar.
6. Entregar.

Sin plan formal ni subagentes obligatorios.

## Modo 2: Planificado

Para features y cambios con incertidumbre moderada.

1. Clarificar.
2. Explorar.
3. Recuperar memoria.
4. Identificar dependencias.
5. Diseñar.
6. Definir criterios.
7. Crear feature document.
8. Implementar por unidades.
9. Verificar.
10. Revisar.
11. Guardar handoff.

## Modo 3: Autónomo complejo

Para refactors, debugging difícil o tareas paralelizables.

1. Coordinator temporal.
2. Exploración paralela.
3. Especificación.
4. Delegación acotada.
5. Worktrees independientes.
6. Implementación.
7. Gate.
8. Verificación independiente.
9. Review adversarial cuando aplique.
10. Consolidación.
11. Evidencias.
12. Delivery bajo autoridad definida.

No usar concurrencia si las tareas comparten archivos, decisiones o estado.

---

# 14. Subagentes

Roles temporales:
- Explorer.
- Researcher.
- Implementer.
- Tester.
- Reviewer.
- Security Reviewer.
- Coordinator.

Cada delegación debe incluir:
- Objetivo.
- Contexto mínimo.
- Archivos permitidos.
- Restricciones.
- Criterios de aceptación.
- Permisos.
- Presupuesto.
- Formato de salida.
- Evidencia requerida.

El agente principal conserva la responsabilidad final.

Comenzar con un máximo de dos subagentes simultáneos y aumentar solo si las evaluaciones muestran beneficio.

Evitar:
- Swarms sin necesidad.
- Duplicación de implementaciones.
- Múltiples agentes modificando el mismo archivo.
- Agentes permanentes que consumen contexto y recursos.
- Delegación sin verificación.

"""
with p.open("a", encoding="utf-8") as f:
    f.write(part)
print(f"Parte 3 añadida. Tamaño acumulado: {p.stat().st_size:,} bytes")

Parte 3 añadida. Tamaño acumulado: 48,486 bytes

from pathlib import Path
p = Path("/mnt/data/investigacion_harness_agentes.md")
part = r"""

---

# 15. Memoria y aprendizaje continuo

Separar claramente:

| Tipo | Contenido | Duración |
|---|---|---|
| Caché | Resultados reproducibles | Temporal |
| Sesión | Objetivo y estado actual | Sesión |
| Episódica | Experiencias y soluciones | Persistente |
| Semántica | Hechos y preferencias | Persistente |
| Procedimental | Skills | Versionada |
| Instincts | Patrones candidatos | Revisable |
| ADR | Decisiones de arquitectura | Proyecto |

Ciclo:

```text
Error / corrección / descubrimiento
            |
            v
       Observación
            |
            v
   Clasificación y evidencia
            |
            v
 ¿Memoria, test, regla, skill o ADR?
            |
            v
       Evaluación
            |
            v
     Promoción versionada
            |
            v
     Evals y regresiones
```

No auto-modificar políticas críticas sin validación.

---

# 16. Evaluación experimental

No asumir que el harness más completo es mejor.

Comparar variantes:
1. Pi directo.
2. Pi + instrucciones mínimas.
3. Pi + Engram.
4. Pi + Engram + ODD/skills.
5. Pi + verificación/RDD.
6. Pi + subagentes.
7. Harness completo.

## 16.1. Dataset de evaluación

Construir un conjunto propio de tareas:
- Bug sencillo.
- Bug complejo.
- Feature pequeña.
- Feature grande.
- Refactor.
- Cambio arquitectónico.
- Investigación read-only.
- Cambio UI con E2E.
- Tarea de documentación.
- Recuperación de decisión anterior.
- Tarea con restricciones de seguridad.
- Tarea que exige delegación.

Cada tarea debe tener:
- Estado inicial del repo.
- Solicitud.
- Criterios de aceptación.
- Tests o verificador.
- Estándar de calidad.
- Riesgo.
- Resultado esperado.

## 16.2. Métricas

| Métrica | Qué mide |
|---|---|
| Task success | Resultado correcto |
| Quality score | Calidad según estándar del proyecto |
| Cost per success | Coste por tarea correcta |
| Latency | Tiempo total |
| Tool calls | Overhead de herramientas |
| Model calls | Número de interacciones |
| Tokens | Contexto y generación |
| Rework | Iteraciones de corrección |
| Human interventions | Intervenciones necesarias |
| Regression rate | Daños introducidos |
| Security violations | Violaciones de permisos |
| Memory retrieval | Recuperación correcta de contexto |
| Skill uplift | Mejora atribuible a una skill |
| Reviewer precision | Hallazgos válidos frente a falsos positivos |

Ejecutar cada tarea varias veces si el modelo tiene variabilidad. Una sola ejecución no permite separar señal de ruido.

## 16.3. Comparación de modelos

No elegir modelos solo por benchmarks públicos o precio por millón de tokens.

Medir:
- Coste total por tarea.
- Calidad.
- Iteraciones.
- Velocidad.
- Cache hit.
- Capacidad de seguir restricciones.
- Calidad de edición.
- Capacidad de debugging.
- Calidad de review.

Usar modelos baratos para tareas acotadas y modelos fuertes para arquitectura, debugging complejo y review crítico, pero validarlo con pruebas propias.

---

# 17. Decisiones recomendadas

## Adoptar como fundamentos

1. Engram con sus políticas de escritura y recuperación.
2. ODD como workflow adaptativo.
3. RDD como referencia de verificación y autoridad.
4. Pi como orquestador principal.
5. Herdr como gestor de sesiones mientras aporte valor.
6. Guardrails deterministas.
7. Evals reales de agentes y skills.
8. Contexto selectivo y Progressive Disclosure.
9. Coste por resultado correcto como métrica principal.

## Adoptar de forma selectiva

- P Stack: workflows de investigación, diseño, build, test y review.
- ECC: hooks, instincts, memory patterns, evals y seguridad.
- Ponytail: simplificación y auditoría.
- Software Factory: intake, gate, review y observabilidad.
- Lydia Hallie: sandbox, permisos y verificación incremental.
- Philipp Schmid: reducir herramientas redundantes y agrupar operaciones.
- Ontologías: solo para dominios que las necesiten.
- System 1: clasificación y extracción cuando reduzcan coste real.

## No adoptar automáticamente

- Instalar todos los packs de skills.
- Construir un swarm permanente.
- Crear un coordinador para cada tarea.
- Usar vectores para toda memoria.
- Crear un Knowledge Graph universal.
- Crear MCPs que solo envuelvan CLIs.
- Añadir un modelo de routing para cada llamada.
- Automatizar deploy o merge sin evidencia y autorización.
- Convertir cada corrección en una instrucción permanente.
- Planificar formalmente cada tarea pequeña.

---

# 18. Roadmap de implementación

## Fase 0 — Auditoría del entorno

- Inspeccionar Pi y configuración.
- Inspeccionar Gentle AI, Gentle Shell, Engram y RDD.
- Revisar Herdr y herramientas actuales.
- Identificar duplicaciones.
- Definir estándar personal de calidad.
- Confirmar versiones y compatibilidad.
- Recuperar la ruta correcta del directorio `harness` del repositorio Prim.

**Entregable:** mapa de capacidades existentes y faltantes.

## Fase 1 — Memoria

- Integrar Engram.
- Aplicar protocolo de escritura.
- Aplicar protocolo de recuperación.
- Confirmar resolución de proyecto.
- Usar búsqueda compacta y recuperación progresiva.
- Implementar resúmenes y handoffs.
- Evaluar calidad de recuperación.

## Fase 2 — ODD y workflows

- Implementar autorización y read-only.
- Implementar clasificación adaptativa.
- Crear ruta directa y ruta sustancial.
- Añadir feature document cuando corresponda.
- Implementar resume test.
- Incorporar test-first cuando aplique.
- Crear skills esenciales.

## Fase 3 — Verificación y seguridad

- Checks deterministas.
- RDD o lifecycle equivalente.
- Candidato identificable.
- Evidencias asociadas.
- Reviewer independiente.
- Sandbox.
- Permisos por riesgo.
- Rollback.
- CI.

## Fase 4 — Simplificación y coste

- Auditar herramientas.
- Comparar Bash frente a herramientas específicas.
- Reducir llamadas redundantes.
- Añadir scripts deterministas.
- Medir tokens y coste por tarea.
- Probar modelos económicos y fuertes.

## Fase 5 — Subagentes

- Delegación acotada.
- Roles temporales.
- Worktrees.
- Límite de concurrencia.
- Coordinator para tareas complejas.
- Evaluar coste/beneficio.

## Fase 6 — Learning y evals

- Registrar correcciones.
- Extraer instincts.
- Evaluar skills.
- Promover patrones validados.
- Quality sampling.
- Comparación de variantes.

## Fase 7 — Capacidades avanzadas

- Modelos System 1.
- Ontologías.
- Feature maps.
- Outer loop.
- GitHub Issues/CI.
- Software Factory multi-job.

---

# 19. Riesgos y tensiones que deben resolverse

## 19.1. Minimalismo frente a especialización

Bash reduce llamadas y herramientas, pero herramientas específicas pueden ser más seguras o expresar mejor una operación.

**Resolución:** interfaz mínima por defecto; herramientas especializadas solo con beneficio demostrado.

## 19.2. Autonomía frente a control

Más autonomía reduce intervención, pero aumenta el impacto de errores.

**Resolución:** autonomía por riesgo y reversibilidad, con sandbox y verificación.

## 19.3. Memoria frente a contaminación

Más memoria no equivale a mejor memoria.

**Resolución:** escritura selectiva, retrieval progresivo, revisión de vigencia y separación de scopes.

## 19.4. Skills frente a capacidad del modelo

Una skill que antes ayudaba puede convertirse en ruido con modelos nuevos.

**Resolución:** evaluar skills por modelo y tarea; retirar instrucciones redundantes.

## 19.5. Paralelismo frente a coordinación

Más agentes no garantizan más velocidad.

**Resolución:** paralelizar solo tareas independientes y medir overhead.

## 19.6. Tests frente a calidad

Los tests pueden validar un comportamiento limitado y no detectar mal diseño.

**Resolución:** combinar correctness, arquitectura, maintainability, seguridad y revisión.

## 19.7. Review frente a autoridad

Una revisión aprobada no equivale a permiso de entrega.

**Resolución:** separar aprobación técnica y acciones externas.

## 19.8. Ontologías frente a complejidad

Las ontologías pueden formalizar dominios, pero mantenerlas tiene coste.

**Resolución:** introducirlas cuando existan relaciones y reglas cuyo valor supere el coste de modelarlas.

---

# 20. Glosario

- **Harness:** entorno y mecanismos que permiten al modelo trabajar con herramientas, contexto, reglas y verificaciones.
- **Agent loop:** ciclo de razonamiento, herramienta, resultado y nuevo razonamiento.
- **ODD:** Organic Driven Development; workflow adaptativo de desarrollo.
- **RDD:** Receipt-Driven Development; revisión de un candidato exacto con evidencia y autoridad delimitada.
- **Engram:** sistema de memoria persistente.
- **FTS5:** motor full-text search de SQLite.
- **Progressive Disclosure:** recuperar primero una vista compacta y ampliar solo cuando se necesita.
- **Instinct:** observación candidata sobre un patrón de comportamiento.
- **Skill:** procedimiento reutilizable y parametrizado.
- **Hook:** ejecución determinista asociada a un evento.
- **Guardrail:** restricción que evita acciones o patrones no permitidos.
- **Feature map:** mapa de funcionalidades, dependencias y formas de probarlas.
- **Trust Ladder:** progresión de autonomía según evidencia.
- **Inner loop:** ciclo de desarrollo dentro del repositorio.
- **Outer loop:** captura y procesamiento de eventos externos.
- **Software Factory:** pipeline de ingeniería donde agentes realizan parte del trabajo, pero el sistema conserva controles de calidad.
- **System 1:** modelo rápido/especializado para clasificación o extracción.
- **System 2:** modelo de razonamiento general y profundo.
- **Ontology:** modelo formal de conceptos y relaciones de un dominio.
- **Knowledge Graph:** entidades y hechos conectados.
- **Candidate:** versión exacta del cambio que se somete a revisión.
- **Evidence / Receipt:** resultado verificable asociado a una operación o candidato.
- **Quality sampling:** revisión rigurosa de muestras para detectar fallos sistémicos.
- **Resume test:** criterio para determinar si una tarea puede retomarse con la solicitud y el diff o necesita un artefacto de continuidad.

---

# 21. Bibliografía y enlaces

## Videos

1. [Pstack: How a Cursor Engineer Ships Code With AI](https://youtu.be/4wBVuj2an8E)
2. [All Code Is Slop (Except Mine) — Lauren Tan](https://youtu.be/O_zcc6Xl12g)
3. [Así usa la IA una ingeniera de SpaceX — ConquerAI](https://youtu.be/PXd2KzUhDUc)
4. [LIVE: Poteto on shipping 1,000's of PR's a month — Matt Pocock](https://youtu.be/MN9dGgmLyso)
5. [Pocock vs Pstack vs Osmani](https://youtu.be/sU9MW8Ycq2M)
6. [Claude Code Cuts Token Usage by 94% — Ponytail](https://youtu.be/UvVVATGIm7k)
7. [Así creo skills de IA que realmente uso todos los días — Fazt](https://youtu.be/oZTXrgHRi-k)
8. [MiniMax M3.1 Flash](https://youtu.be/pJ92bxQj36A)
9. [5 herramientas open source que cambiarán tu flujo de trabajo — Fazt](https://youtu.be/pDN4zR8blwM)
10. [Dejé de pagar 4 suscripciones de IA por ESTOS repos — Fazt](https://youtu.be/5JJgfcJxyyg)
11. [I deleted 90% of my harness — Philipp Schmid](https://youtu.be/AnUH-wLTizU)
12. [Ontologies as Guardrails for Agents — Frank Coyle](https://youtu.be/438fSpJ-FjE)
13. [12 Rules for a Software Factory That Doesn't Ship Slop — Dex Horthy](https://youtu.be/-NFMsM2y0Vk)
14. [Rethinking Claude Code Best Practices — Lydia Hallie](https://youtu.be/vlfCjWuv4es)
15. [Why Cloudflare Became a Neolab — Michelle Chen](https://youtu.be/cYcYfM9Mvwo)
16. [Build a Better Software Factory with Claude Code — ZazenCodes](https://youtu.be/RiaTyJ2POVo)

## Repositorios

- [Prim / harness](https://github.com/bit-crew/prim/tree/main/harness)
- [Prim README](https://github.com/bit-crew/prim/blob/main/README.md)
- [Everything Claude Code (ECC)](https://github.com/affaan-m/ecc)
- [Gentle AI](https://github.com/Gentleman-Programming/gentle-ai)
- [Gentle Shell](https://github.com/Gentleman-Programming/gentle-shell)
- [Engram](https://github.com/Gentleman-Programming/engram)
- [Pi](https://github.com/badlogic/pi-mono)

## Documentación técnica

- [Engram — Technical Reference](https://github.com/Gentleman-Programming/engram/blob/main/DOCS.md)
- [Engram — Pi Plugin](https://github.com/Gentleman-Programming/engram/blob/main/plugin/pi/README.md)
- [Gentle AI — Usage / ODD](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/usage.md)
- [Gentle AI — Organic RDD](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/architecture/organic-rdd.md)
- [Gentle AI — Review Integration](https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/review-integration.md)
- [Gentle Shell — Delegated Verification](https://github.com/Gentleman-Programming/gentle-shell/blob/main/docs/delegated-verification.md)
- [Gentle Shell — Orchestrator Verification](https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator-verification.md)
- [Gentle Shell — Orchestrator](https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator.md)
- [Gentleman Programming](https://gentlemanprogramming.com/)

## Fuentes complementarias mencionadas

- [P Stack overview / working copy](https://github.com/JoshueOsuna/pstack) — copia de trabajo; no asumir que es upstream original.
- [P Stack port for Claude Code](https://github.com/adjohn/pstack) — port no oficial.
- [Everything Claude Code — documentación y guías](https://github.com/affaan-m/ecc)

---

# 22. Conclusión final

La arquitectura recomendada no es “Gentle + ECC + P Stack + muchos agentes”. Es una síntesis de sus mejores principios:

1. **Engram** conserva conocimiento útil, con políticas de escritura y recuperación.
2. **ODD** decide cuánto proceso necesita cada tarea.
3. **RDD** establece cómo demostrar que un candidato concreto fue revisado.
4. **Pi** orquesta sin multiplicar capas de control.
5. **Bash, CLI y scripts** cubren la mayoría de operaciones; las herramientas especializadas se justifican por valor real.
6. **Skills** contienen workflows reutilizables, pequeños y evaluados.
7. **Subagentes** se utilizan temporalmente cuando existe paralelismo o especialización.
8. **Guardrails, sandbox, tests y CI** hacen cumplir restricciones que no deben depender de la memoria del modelo.
9. **Ontologías** formalizan dominios complejos cuando se necesita consistencia semántica y lógica.
10. **Modelos especializados** reducen coste en clasificación y extracción, dejando el razonamiento profundo al modelo principal.
11. **Evals** deciden qué componentes se conservan, modifican o eliminan.
12. **La autonomía** crece únicamente donde el resultado es verificable y las acciones son reversibles o están autorizadas.

Regla que debe gobernar el diseño:

> **Construir el harness mínimo que permita alcanzar el resultado esperado con la calidad requerida, conservar el conocimiento que evita repetir trabajo y demostrar con evidencia que el resultado es correcto.**

No optimizar para tener más agentes, más skills, más memoria, más herramientas o más automatización. Optimizar para producir mejores resultados con menos coste, menos complejidad y menos intervención innecesaria.
"""
with p.open("a", encoding="utf-8") as f:
    f.write(part)
print(f"Documento completado: {p.stat().st_size:,} bytes; {len(p.read_text(encoding='utf-8').split()):,} palabras")

Documento completado: 63,674 bytes; 8,729 palabras

He consolidado la investigación en un documento Markdown de aproximadamente 8.700 palabras y 64 KB.

Investigación completa del harness

Markdown · 22 secciones · 16 videos
Listo

Descargar investigacion_harness_agentes.md⁠
Qué contiene

    Las 16 fuentes de YouTube que compartiste, con enlaces y análisis individual.

    Repositorios de Prim, Gentle AI, Gentle Shell, Engram, ECC y Pi.

    Análisis profundo de Engram, sus políticas de escritura y recuperación, ODD y RDD.

    P Stack, Software Factory, Trust Ladder y feedback loops.

    Ontologías, Knowledge Graphs y modelos System 1/System 2.

    Minimalismo del harness, Bash, CLI, skills y subagentes.

    Seguridad, sandbox, permisos y verificación.

    Arquitectura propuesta, roadmap, métricas, experimentos y decisiones recomendadas.

    Bibliografía completa y glosario.

He contrastado especialmente la documentación técnica de Engram y Gentle: FTS5, recuperación progresiva, lifecycle de memoria, ODD y revisión de candidatos mediante RDD. 
GitHub+4

Una limitación importante: pude revisar el README raíz de Prim, pero la ruta harness/ que habías compartido devolvió 404 al intentar recuperar sus archivos en la rama actual. Lo he dejado documentado para no presentar como auditado un código que no pude inspeccionar.

Mi recomendación es conservar este archivo como documento maestro de investigación y usarlo como contexto para que Pi diseñe la implementación, sin empezar instalando todos los componentes.
investigacion_harness_agentes.mdDocument
Investigación consolidada: arquitectura de harness para agentes de desarrollo

Documento de investigación y decisiones — 10 de diciembre de 2026
Propósito y alcance

Este documento consolida las fuentes compartidas y revisadas durante la investigación sobre harnesses de agentes de desarrollo, memoria persistente, workflows, software factories, subagentes, verificación, autonomía y optimización de costes.

Sirve como:

    Registro de fuentes y referencias.
    Revisión crítica de ideas, conceptos y evidencias.
    Base para diseñar un harness propio sobre Pi.
    Contexto transferible a otro agente para continuar la investigación o implementar el sistema.

No es una especificación cerrada ni una orden para instalar todas las herramientas mencionadas. Las propuestas deben validarse en el entorno real y con tareas representativas.
1. Resumen ejecutivo

La conclusión general es que un harness eficaz no se construye acumulando herramientas, prompts, agentes y automatizaciones. Se construye haciendo que el agente pueda:

    Entender correctamente la intención y el estado del proyecto.
    Recuperar el conocimiento necesario sin cargar todo el historial.
    Elegir el proceso mínimo adecuado para la tarea.
    Ejecutar con herramientas suficientes, pero sin interfaces redundantes.
    Verificar el resultado mediante evidencia independiente y reproducible.
    Respetar límites de seguridad, permisos y autoridad.
    Aprender de errores y correcciones sin contaminar el contexto.
    Medir si cada componente mejora realmente el coste por resultado correcto.

La investigación converge en cinco grandes principios:

    Gentle (Engram, ODD y RDD): continuidad del conocimiento, desarrollo adaptativo y revisión basada en evidencia.
    Lauren Tan / P Stack / Software Factory: entorno de ingeniería confiable, feedback loops, guardrails deterministas y autonomía progresiva.
    Philipp Schmid: simplificar el harness y reducir el coste operativo de las interacciones con el modelo.
    Lydia Hallie y Dex Horthy: trasladar responsabilidades desde la supervisión humana hacia el modelo, el harness y el entorno, manteniendo controles deterministas.
    Frank Coyle: complementar el razonamiento probabilístico con vocabularios, ontologías, relaciones y restricciones formales cuando el dominio lo exige.

La arquitectura objetivo no debería ser una mega-plataforma ni un swarm permanente. Debería ser un sistema adaptativo, con Pi como orquestador principal, Engram como memoria persistente, workflows inspirados en ODD, verificación inspirada en RDD, herramientas mínimas y capacidades especializadas activadas bajo demanda.
Prioridades del proyecto

Orden estricto definido por el usuario:

    Alcanzar el resultado esperado.
    Producir código de calidad adaptado al estándar personal del usuario, no necesariamente a la convención más común.
    Minimizar el coste.
    Maximizar la velocidad.
    Mantener la seguridad.
    Aumentar la autonomía.
    Aprender y mejorar progresivamente, sin llenar o contaminar el contexto.

Métrica principal:

    Coste total por tarea correctamente terminada, verificada y conforme al estándar de calidad esperado.

No optimizar tokens, velocidad o cantidad de PRs de forma aislada.
2. Inventario de fuentes compartidas

Se distinguen tres categorías:

    Fuente primaria: repositorio, documentación oficial o charla del autor.
    Análisis secundario: video o artículo que explica, compara o interpreta una herramienta o filosofía.
    Referencia contextual: proyecto o herramienta mencionado en una fuente, pero no investigado en profundidad.

2.1. Videos iniciales: workflows, skills y filosofía de ingeniería
1. Pstack: How a Cursor Engineer Ships Code With AI — Eric Tech

https://youtu.be/4wBVuj2an8E

Explica workflows y skills de Lauren Tan / P Stack. Organiza el trabajo en etapas: planificación, diseño, construcción, testing, entrega y mantenimiento.

Ideas:

    Investigar primero el código existente (brownfield).
    Separar entender cómo funciona algo de entender por qué funciona así.
    Usar investigación y diseño antes de cambios complejos.
    Comparar alternativas con varios modelos cuando exista incertidumbre relevante.
    Implementar con TDD y prácticas de ingeniería.
    Verificar el comportamiento real mediante E2E.
    Revisar y limpiar el diff antes de entregar.
    Utilizar skills para procedimientos recurrentes, no como instrucciones genéricas permanentes.

Es una explicación secundaria de P Stack, no la fuente canónica de cada skill.
2. All Code Is Slop (Except Mine) — Lauren Tan

https://youtu.be/O_zcc6Xl12g

Charla de Lauren Tan en AI Engineer CODE 2026.

Tesis: el trabajo del ingeniero es mantener o mejorar la calidad del código mientras aumenta drásticamente la productividad con agentes. El camino no es confiar ciegamente en el modelo, sino mejorar el entorno en el que trabaja.

Ideas:

    Pirámide invertida de confianza.
    Arquitectura, APIs, tipos y restricciones como controles deterministas.
    Lint, compilador y tests para impedir patrones incorrectos.
    Verificación de runtime y formal.
    Skills, instrucciones y comentarios solo para aspectos que requieren juicio.
    El código existente es uno de los inputs más importantes del agente.
    La deuda técnica y los antipatrones se replican porque el modelo los interpreta como patrones establecidos.
    Convertir correcciones recurrentes en reglas ejecutables, no añadir siempre más texto a AGENTS.md.

Las cifras de throughput y calidad mencionadas son resultados de un entorno concreto, no una garantía general.
3. Así usa la IA una ingeniera de SpaceX — ConquerAI

https://youtu.be/PXd2KzUhDUc

Resumen de una entrevista con Lauren Tan.

Tres mecanismos:

    Feedback loops: implementar, ejecutar tests o interactuar con la aplicación, observar el resultado, corregir y repetir.
    Agent evals: analizar errores y correcciones, convertir patrones repetidos en skills, tests o controles y evaluar si mejoran el resultado.
    Guardrails: restricciones que el agente no puede eludir mediante otra instrucción.

También presenta Control Glass para automatización gráfica, feature maps para localizar funcionalidades y reproducir bugs, y la diferencia entre código correcto y código de calidad.
4. LIVE: Poteto (creator of pstack) on shipping 1,000's of PR's a month at SpaceX — Matt Pocock

https://www.youtube.com/live/MN9dGgmLyso

Entrevista extensa entre Matt Pocock y Lauren Tan.

Conceptos:

    Trust Ladder.
    Inner loop y Outer loop.
    Coordinadores y agentes especializados.
    Work queues.
    Captura y agrupación de observaciones.
    Contexto suficiente para trabajar sin microgestión.
    Verificación como condición para escalar autonomía.
    Quality sampling.
    Recuperación de contexto entre sesiones.
    Aprendizaje a partir de intervenciones y correcciones.

La entrevista es importante para comprender que una software factory no consiste simplemente en ejecutar muchos agentes en paralelo. Necesita coordinación, límites, memoria de trabajo y verificación.
5. Pocock vs Pstack vs Osmani: Which Skill Pack Wins? — Rob Shocks

https://youtu.be/sU9MW8Ycq2M

Comparación secundaria:

    Matt Pocock: clarificación, Grill Me, vocabulario, planificación y contexto.
    Lauren Tan / P Stack: investigación, diseño, paralelismo, construcción y verificación.
    Addy Osmani: ciclo SDLC: define, plan, build, verify, review, ship.

Conclusión:

    Los packs resuelven problemas diferentes.
    No conviene instalar todos en todos los proyectos.
    Las skills son procesos y criterio destilados en Markdown.
    El workflow debe seleccionarse según la tarea.

6. Claude Code Cuts Token Usage by 94% | Here's Why — Ponytail / Eric Tech

https://youtu.be/UvVVATGIm7k

Explica la filosofía de simplificación asociada a Ponytail:

    ¿Realmente hace falta construir esta funcionalidad?
    ¿Ya existe algo equivalente?
    ¿Podemos reutilizar componentes?
    ¿Existe una función nativa o una librería ya instalada?
    ¿Estamos creando abstracciones innecesarias?
    ¿Podemos resolverlo con menos código y dependencias?

Incluye auditorías de simplificación y refactorización.

Límite de evidencia: el porcentaje del título es una afirmación del video, no un benchmark independiente ni una garantía universal.
7. Así creo skills de IA que realmente uso todos los días (7 tips) — Fazt

https://youtu.be/oZTXrgHRi-k

Ideas:

    Skills pequeñas y reutilizables.
    Una responsabilidad por skill.
    Instrucciones concretas y parametrizadas.
    Procedimientos repetibles.
    Scripts para operaciones deterministas.
    Evitar skills gigantes con responsabilidades mezcladas.
    Reutilizar workflows en distintos modelos y herramientas.

El video también contiene promoción de servicios externos; esa parte no es evidencia sobre diseño de harness.
8. MiniMax M3.1 Flash — análisis de modelo y plan de código

https://youtu.be/pJ92bxQj36A

Video sobre MiniMax M3.1 Flash y su uso para programación con agentes.

Ideas:

    Un agente realiza múltiples llamadas por tarea: lectura, edición, comandos, tests y correcciones.
    El caching de contexto puede cambiar mucho el coste real.
    Evaluar modelos en repositorios existentes, no solo en generación aislada.
    Un modelo económico puede servir para trabajo repetitivo y tareas acotadas.

Límite: precios, planes, cuotas y benchmarks del video son históricos. Verificar antes de tomar decisiones comerciales.
9. 5 herramientas open source que cambiarán tu flujo de trabajo — Fazt

https://youtu.be/pDN4zR8blwM

Menciona Zed, WezTerm, Obsidian, Raspberry Pi y OpenClaw.

Lecciones:

    Priorizar herramientas abiertas, configurables y adaptables.
    No cambiar editor o terminal por moda.
    Obsidian puede ser interfaz de documentación, pero no debe duplicar innecesariamente la memoria persistente.
    OpenClaw representa otro tipo de agente persistente, no un reemplazo automático de Pi.
    Mantener el entorno ligero.

10. Dejé de pagar 4 suscripciones de IA por ESTOS repos — Fazt

https://youtu.be/5JJgfcJxyyg

Menciona proyectos como Archify, Omniroute, Herdr, Orca y herramientas para agentes.

Aplicación:

    Herdr ya forma parte del entorno del usuario y debe evaluarse como gestor de sesiones, no sustituirse sin motivo.
    Archify puede ayudar con documentación visual y arquitectura.
    Omniroute tiene sentido si routing multi-provider aporta ahorro o resiliencia medible.
    No añadir una segunda capa de observabilidad si Herdr y Pi ya resuelven la necesidad.
    Revisar compatibilidad, mantenimiento y seguridad antes de instalar.

2.2. Videos añadidos posteriormente: harness y software factories
11. I deleted 90% of my harness (And It Got Better) — Philipp Schmid, Google DeepMind

https://youtu.be/AnUH-wLTizU

Experimento que compara harnesses con herramientas especializadas frente a un agente con una herramienta principal Bash.

Ideas:

    Las herramientas finas pueden aumentar turnos y tokens.
    Un modelo capaz puede agrupar operaciones en una sola llamada.
    Bash permite scripts, pipelines, búsquedas y ediciones coordinadas.
    El agente puede invocarse a sí mismo desde el entorno si el diseño lo permite.
    No necesariamente se requieren herramientas separadas de planificación, memoria o edición si el filesystem y los scripts ya cubren esos usos.
    La calidad puede ser similar mientras el coste por tarea cambia.
    Evaluar tokens, llamadas, latencia y coste, no solo tasa de éxito.

El ponente muestra un conjunto propio de aproximadamente 350 tareas y comparaciones de harnesses. Esto no demuestra que Bash sea siempre mejor: demuestra que hay que medir el overhead del harness.

Decisión: auditar las herramientas de Pi y eliminar redundancias. Mantener herramientas especializadas cuando aporten valor que Bash no ofrece, por ejemplo entrada visual de imágenes o interfaces seguras de alto nivel.
12. Ontologies as Guardrails for Agents — Frank Coyle, UC Berkeley

https://youtu.be/438fSpJ-FjE

Propone complementar agentes probabilísticos con estructuras lógicas y conocimiento formal.

Conceptos:

    Neurosymbolic AI: razonamiento probabilístico dentro, restricciones lógicas fuera.
    Taxonomía: vocabulario, términos y sinónimos compartidos.
    Ontología: clases, jerarquías, propiedades y relaciones.
    Knowledge Graph: entidades y hechos concretos.
    Guardrails: reglas que pueden comprobarse sobre el modelo de dominio.

Tecnologías mencionadas:

    RDF.
    RDFS.
    OWL.
    Schema.org.
    FOAF.
    SKOS.
    Knowledge Graphs.
    Provenance.

Ejemplos:

    Clases y subclases.
    Dominio y rango de relaciones.
    Propiedades transitivas e inversas.
    Identidad de entidades.
    Reglas de consistencia.

Aplicación:

    Data Engineering.
    Sistemas empresariales.
    Modelos de datos.
    Contratos y relaciones.
    Agentes que deben respetar invariantes de negocio.

Decisión: ontologías como capacidad opcional por proyecto. No construir un grafo universal. Engram y las ontologías resuelven problemas diferentes.
13. 12 Rules for a Software Factory That Doesn't Ship Slop — Dex Horthy, Factory

https://youtu.be/-NFMsM2y0Vk

Presenta Software Factory como buena ingeniería con agentes en el paso de construcción, no como una categoría mágica de producto.

Conceptos:

    Forward pressure: introducir trabajo en el sistema.
    Back pressure: testing, review, CI, lint y barreras que evitan que trabajo defectuoso avance.
    Planificar lo suficiente antes de construir.
    No sobreplanificar: hay decisiones que solo pueden resolverse al interactuar con el código.
    Mantener comprensión del sistema.
    Los modelos pueden introducir degradación o patrones de baja calidad a lo largo del tiempo.
    Evaluar código más allá de si pasa tests.
    Reglas de lint y arquitectura para bloquear patrones no deseados.
    Feature flags y experimentación controlada.
    Evals continuas.
    Unificar planes, specs, decisiones y código.
    La revisión humana sigue teniendo valor.

Slop Code Bench: el video menciona un benchmark de calidad de código todavía lejos de estar saturado, con puntuaciones bajas incluso para modelos avanzados. El éxito en tareas o tests convencionales no garantiza buen diseño, mantenibilidad o evolución de un codebase. Consultar el paper y su versión concreta antes de usar cifras como métrica definitiva.
14. Rethinking Claude Code Best Practices — Lydia Hallie, Anthropic

https://youtu.be/vlfCjWuv4es

Explica cómo cambian las prácticas cuando los modelos pueden trabajar durante más tiempo, verificar resultados y coordinar sesiones.

Principios:

    Los modelos más capaces necesitan menos instrucciones obvias.
    Las reglas permanentes deben conservar información que el agente no puede inferir del repositorio.
    Exceso de instrucciones puede distraer y empeorar rendimiento.
    La supervisión humana puede trasladarse al modelo, al harness o al entorno.
    Los permisos no sustituyen al sandbox.
    Una herramienta autorizada puede ejecutar scripts con efectos secundarios no visibles en la llamada inicial.
    El sistema operativo debe restringir archivos, red, directorios y procesos cuando sea necesario.
    Verificar durante la ejecución, no solo al final.
    Hooks pueden ejecutar checks obligatorios.
    CI debe aplicar las mismas comprobaciones independientemente del agente que produjo el cambio.
    Reviewer con contexto fresco e independencia del implementador.
    La cantidad de revisión humana depende del riesgo.
    El orquestador puede coordinar sesiones y evaluar resultados mientras workers implementan.

Decisión: reforzar seguridad por capas: permisos, sandbox, entorno aislado, verificaciones y CI.
15. Why Cloudflare Became a Neolab — Michelle Chen, Cloudflare

https://youtu.be/cYcYfM9Mvwo

Presenta la combinación de modelos especializados de decisión y extracción con LLMs de razonamiento.

Conceptos:

    System 1: decisiones rápidas y tareas especializadas.
    System 2: razonamiento general y profundo.
    Decision models: seleccionar rutas, herramientas o acciones.
    Extraction models: extraer información estructurada de texto, logs y entradas desordenadas.
    Reducir la cantidad de contexto enviado al modelo principal.
    Utilizar modelos pequeños para tareas de alto volumen y baja complejidad.
    Reservar el LLM general para decisiones que necesitan razonamiento.

Ejemplos:

    Seleccionar un subconjunto de herramientas de una lista extensa.
    Extraer identificadores y campos de un issue.
    Extraer errores relevantes de cientos de líneas de logs.
    Enviar al LLM principal solo la información importante.

Decisión: evaluar modelos especializados para clasificación, extracción y routing. Validar sus salidas con schemas y reglas deterministas. Medir el coste adicional de las llamadas.
16. Build a Better Software Factory with Claude Code — ZazenCodes

https://youtu.be/RiaTyJ2POVo

Implementación demostrativa de Software Factory con GitHub Issues, subagentes y scripts deterministas.

Pipeline:

    Intake.
    Spec.
    Build.
    Gate.
    Review.
    Approve.
    PR y merge según política.

Elementos:

    Intake evalúa alcance, riesgo y si hace falta información humana.
    Spec documenta el trabajo.
    Builder implementa.
    Gate ejecuta verificaciones deterministas.
    Reviewers especializados revisan en paralelo.
    Un fallo puede regresar al builder.
    Approver decide si necesita intervención humana.
    Scripts controlan cola y estados.
    Dashboard muestra progreso y evidencias.
    Concurrencia limitada.

Lección:

    La orquestación debe tener una columna vertebral determinista.
    El LLM no debe ser el único responsable de recordar el orden de los pasos.
    Observabilidad por trabajo ayuda a depurar el sistema.
    Un reviewer débil puede generar falsos positivos y más iteraciones.
    Aprobación técnica y autorización para fusionar son decisiones distintas.

3. Repositorios y documentación técnica
3.1. Repositorio del proyecto del usuario

Prim / harness:
https://github.com/bit-crew/prim/tree/main/harness

README raíz:
https://github.com/bit-crew/prim/blob/main/README.md

El README raíz describe Prim como un núcleo operativo self-service y soberano, provisionado en cuentas propias, con datos, servicios, identidad, permisos y una capa de IA.

Durante la revisión actual se pudo recuperar el README raíz de bit-crew/prim. Las consultas de harness/README.md, harness/AGENTS.md y harness/package.json en la rama por defecto devolvieron 404. Por tanto, este documento no es una auditoría del código interno actual de harness. La ruta compartida debe inspeccionarse de nuevo en el repositorio/ref correctos antes de implementar.
3.2. Gentle AI, Gentle Shell y Engram
Gentleman Programming

https://gentlemanprogramming.com/

Ecosistema del que forman parte Gentle AI, Gentle Shell y Engram.
Gentle AI

https://github.com/Gentleman-Programming/gentle-ai

Configuración, políticas, integración y distribución de componentes para agentes.

Documentación:

    README:
    https://github.com/Gentleman-Programming/gentle-ai/blob/main/README.md
    Usage / ODD:
    https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/usage.md
    Organic RDD:
    https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/architecture/organic-rdd.md
    Review integration:
    https://github.com/Gentleman-Programming/gentle-ai/blob/main/docs/review-integration.md

Gentle Shell

https://github.com/Gentleman-Programming/gentle-shell

Runtime/workspace Pi-native. Integra sesiones, agentes paralelos, tareas, diffs, permisos, review y workflow ODD.

Referencias:

    README:
    https://github.com/Gentleman-Programming/gentle-shell
    Delegated verification:
    https://github.com/Gentleman-Programming/gentle-shell/blob/main/docs/delegated-verification.md
    Orchestrator verification:
    https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator-verification.md
    Orchestrator:
    https://github.com/Gentleman-Programming/gentle-shell/blob/main/assets/orchestrator.md
    Referencia ODD y runtime: revisar docs/ y odd/ del repositorio.

Engram

https://github.com/Gentleman-Programming/engram

Sistema de memoria persistente para agentes de desarrollo. Go, SQLite y FTS5; expone capacidades por CLI, MCP, HTTP API y TUI.

Documentación:

    README:
    https://github.com/Gentleman-Programming/engram
    Technical reference:
    https://github.com/Gentleman-Programming/engram/blob/main/DOCS.md
    Pi plugin:
    https://github.com/Gentleman-Programming/engram/blob/main/plugin/pi/README.md

Pi

https://github.com/badlogic/pi-mono

Runtime/orquestador que el proyecto considera como base.
Herdr

Herramienta de gestión de sesiones y agentes mencionada en la investigación y utilizada por el usuario. Aparece también en el video de Fazt sobre repositorios de agentes. Debe conservarse mientras aporte gestión remota/visual sin duplicar responsabilidades de Pi o Gentle Shell.

No se fija aquí una URL de repositorio porque no se estableció una referencia canónica en las fuentes compartidas.
3.3. ECC — Everything Claude Code

Repositorio compartido:
https://github.com/affaan-m/ecc

ECC es un conjunto amplio de componentes:

    Agents.
    Skills.
    Hooks.
    Rules.
    Commands.
    Scripts.
    Continuous Learning.
    Instincts.
    Memory.
    Security.
    Evals.
    Subagent orchestration.
    Parallelization.

Conceptos:

    Continuous Learning: extraer patrones de sesiones.
    Instincts: observaciones pequeñas con confianza/madurez.
    Promoción de patrones a reglas o skills cuando exista evidencia.
    Hooks para operaciones deterministas.
    Memory Vault.
    Progressive Disclosure.
    Iterative Retrieval.
    Seguridad y sanitización.
    Evaluación de agentes y skills.
    Git worktrees para paralelismo.

ECC debe utilizarse como catálogo de patrones, no como pack que se instala completo sin análisis.
3.4. P Stack

Videos compartidos:

    https://youtu.be/4wBVuj2an8E
    https://youtu.be/O_zcc6Xl12g
    https://youtu.be/PXd2KzUhDUc
    https://youtu.be/MN9dGgmLyso

La referencia original se presenta como plugin/workflows de Lauren Tan para Cursor. Las copias o ports de terceros no deben confundirse con el repositorio original. Si se estudia una implementación, verificar procedencia, licencia y diferencias respecto del upstream.
3.5. Proyectos adyacentes

Mencionados en videos o conversaciones:

    Archify: diagramas y mapas visuales del código.
    Omniroute: routing de modelos/proveedores.
    Orca: visualización/gestión de agentes.
    OpenClaw: agentes persistentes y automatización.
    Gentleman.Dots: configuración de entorno.
    Zed: editor.
    WezTerm: terminal.
    Obsidian: notas/documentación.
    Control Glass: automatización de UI.
    Slop Code Bench: benchmark de calidad de código.
    Bombadil: property-based UI testing mencionado en el contexto de la charla de Lauren.

No son requisitos de la arquitectura. Su adopción debe justificarse por una capacidad concreta que no esté resuelta.
4. Análisis de Gentle: el fundamento conceptual

Gentle es la referencia más importante para la filosofía operativa del harness. No debe resumirse como “Pi con memoria y subagentes”.

Sus tres fundamentos:

    Engram: continuidad del conocimiento.
    ODD: continuidad y estructura adaptativa del trabajo.
    RDD: confianza basada en evidencia sobre un candidato concreto.

4.1. Engram: memoria con protocolo de escritura y recuperación

Engram no debe utilizarse como un almacén indiscriminado de transcripciones. Su modelo es memoria curada, persistente, indexada y recuperable por proyecto.
Arquitectura técnica

    Go.
    SQLite.
    FTS5 para búsqueda full-text.
    Índices y metadatos.
    CLI.
    MCP.
    HTTP API.
    TUI.
    Integración con varios agentes, incluido Pi.

Búsqueda textual

La búsqueda primaria documentada es FTS5, no una dependencia obligatoria de embeddings vectoriales.

La documentación técnica describe:

    Búsqueda sobre título, contenido, nombre de herramienta, tipo y proyecto.
    Filtros por proyecto, scope y tipo.
    Modo all o any.
    Normalización que permite coincidencias sin distinguir acentos.
    Trigram matching para coincidencias parciales a partir de tres caracteres.
    Fallback para consultas cortas.
    Formato compacto de respuesta.
    Recuperación completa por ID.

No asumir un algoritmo concreto de ranking como BM25 sin verificar la implementación exacta de la versión instalada. FTS5 es el mecanismo documentado; la configuración de ranking puede variar.
Política de recuperación

Patrón progresivo:

    mem_current_project: confirmar proyecto y origen de resolución.
    mem_context: recuperar contexto reciente de sesión.
    mem_search: encontrar observaciones relevantes.
    mem_timeline: recuperar contexto cronológico alrededor de una observación.
    mem_get_observation: recuperar contenido completo.

No cargar todas las memorias al iniciar cada tarea.
Política de escritura

Guardar conocimiento duradero:

    Decisiones.
    Bugs resueltos.
    Descubrimientos.
    Convenciones.
    Configuraciones.
    Preferencias persistentes.
    Restricciones del usuario.
    Soluciones que probablemente se reutilizarán.
    Handoffs de sesión.

No guardar:

    Cada turno.
    Dumps de herramientas.
    Logs completos sin síntesis.
    Información redundante con el repositorio.
    Hipótesis como hechos.
    Datos sensibles que no deban persistir.

Formato de observación útil:
What:
Qué se descubrió o cambió.

Why:
Por qué importa.

Where:
Archivos, componentes o partes del sistema afectados.

Learned:
Qué debe recordar el agente para la próxima ocasión.
Topics estables

Para conocimiento evolutivo, reutilizar topic_key estable, por ejemplo:

    architecture/auth-model
    data/pipeline-recovery
    agent/memory-policy

Actualizar la memoria existente cuando se trata del mismo tema, en vez de generar recuerdos contradictorios.
Ciclo de sesión

Al terminar trabajo relevante:

    Guardar decisiones y descubrimientos.
    Guardar un resumen de sesión con objetivo, instrucciones, descubrimientos, trabajo realizado, próximos pasos y archivos relevantes.
    Tras compactación, persistir primero el handoff y después recuperar el contexto reciente.
    Revisar memorias obsoletas o contradictorias cuando corresponda.

Compact retrieval

El formato compact devuelve resumen, previews y metadatos, sin contenido completo. Después se recupera el detalle de los candidatos relevantes.

Esto reduce el contexto y evita que una búsqueda inicial introduzca grandes bloques de memoria.
Relaciones y lifecycle

La documentación actual también contempla:

    Estados de memoria como active y needs_review.
    review_after.
    Relaciones entre observaciones.
    Detección de conflictos.
    Revisión y juicio de memorias.

Esto refuerza que la memoria necesita mantenimiento y evaluación, no solo inserción y búsqueda.
FTS5 frente a vectores

Ventajas de FTS5:

    Simple.
    Local.
    Económico.
    Determinista en su índice.
    Sin servicio de embeddings obligatorio.
    Fácil de inspeccionar y operar.
    Bueno para nombres de archivos, símbolos, conceptos y términos técnicos.

Limitaciones:

    No entiende automáticamente equivalencia semántica entre expresiones muy distintas.
    Puede fallar si la consulta no comparte vocabulario con la memoria.
    La expansión de consulta puede ser necesaria.

Mejora posible:

    Buscar con términos originales.
    Reformular con sinónimos y nombres técnicos si el resultado es pobre.
    Probar any cuando all sea restrictivo.
    Recuperar compactos.
    Abrir los recuerdos relevantes.
    Utilizar vectores solo si las evaluaciones demuestran una brecha real de recall.

No introducir embeddings solo por tendencia.
4.2. ODD: Organic Driven Development

ODD define cómo debe trabajar el agente de forma adaptativa. No es simplemente “hacer un plan”.

Principios:

    Se aplica como workflow por defecto.
    Primero determina si el usuario autorizó cambios.
    Consultas, explicaciones, investigaciones y propuestas permanecen en modo read-only.
    Explora el código y los requisitos antes de modificar.
    Resuelve incertidumbres reales, no inventa preguntas.
    La investigación se adapta a incertidumbre y consecuencias.
    El trabajo pequeño y entendido permanece pequeño.
    El trabajo sustancial y autorizado recibe un documento de feature recuperable.
    Ese documento concentra intención, tareas, decisiones, progreso y evidencia.
    El estado se refleja en memoria cuando Engram está disponible.
    El desarrollo test-first se aplica cuando hay un test ejecutable y un resultado esperado claro.
    El agente implementa unidades revisables y conserva contexto para reanudar.

Resume test

Una tarea es pequeña cuando:

    El resultado se entiende.
    No queda una decisión de producto/diseño abierta.
    El cambio está acotado.
    Si la sesión se interrumpe, otra persona puede continuar con la solicitud original y el diff.

Una tarea es grande cuando el estado no puede recuperarse de la solicitud y el diff, o cuando hay dependencias, esperas externas, varios entregables o riesgo de perder requisitos.

El tamaño no debe decidirse por cantidad de archivos, líneas, comandos, tests o porque el usuario pida una lista de tareas.
Workflow

    Autorizar.
    Explorar.
    Resolver incertidumbre.
    Diseñar o especificar si la tarea lo necesita.
    Implementar por unidades.
    Ejecutar verificaciones proporcionadas.
    Actualizar estado y evidencia.
    Dejar handoff recuperable.

ODD evita dos extremos:

    Improvisar cambios grandes sin entender el sistema.
    Convertir cada tarea pequeña en una burocracia de PRD, plan, tickets y subagentes.

4.3. RDD: Receipt-Driven Development

RDD aporta una arquitectura de revisión basada en un candidato exacto.

Principio:

    La implementación termina antes de revisar.
    El sistema identifica y congela el candidato.
    La revisión se ejecuta sobre ese candidato.
    Las evidencias pertenecen a esa versión.
    La autoridad de revisión no puede reutilizarse para otro cambio.
    La entrega sigue bajo la política del repositorio y la autoridad humana.

Separación de responsabilidades

    El runtime transporta solicitudes y resultados.
    La capa nativa controla el lifecycle de review.
    El sistema determina riesgo y alcance.
    Los revisores aportan hallazgos.
    El sistema aplica límites de corrección y consumo de autoridad.
    El usuario conserva el control de delivery.

Lo que RDD no significa

Una aprobación técnica no autoriza automáticamente:

    Commit.
    Push.
    Pull request.
    Merge.
    Deploy.
    Cambios de infraestructura.
    Acciones externas irreversibles.

Importancia del candidato inmutable

Si el código cambia después de la revisión, la aprobación anterior no debe considerarse válida para el nuevo candidato. La evidencia debe identificar qué versión fue revisada.
Verificación y review no son equivalentes

Tests y verificación funcional comprueban comportamiento. Review analiza diseño, errores, riesgos y calidad. Ambos pueden ser necesarios.

Una revisión de código no sustituye tests, build, verificación UI, validación de requisitos ni verificación independiente en casos de alto riesgo.
Aplicación al harness

Adoptar la filosofía de RDD incluso si no se reutiliza literalmente toda la implementación:

    Identificador del candidato.
    Diff o tree congelado.
    Riesgo.
    Lentes de revisión.
    Hallazgos.
    Evidencia.
    Correcciones acotadas.
    Estado terminal.
    Autoridad no reutilizable.

5. P Stack, Software Factory y confianza
5.1. P Stack: ingeniería por etapas

P Stack ofrece un repertorio de workflows para tareas de ingeniería reales. No debe imponerse completo a cada tarea.
Investigación

    Aprender cómo funciona el sistema.
    Aprender por qué está diseñado así.
    Identificar dependencias y contratos.
    Investigar el impacto de un cambio.
    Entender el dominio antes de tocar código.

Diseño

    Proponer alternativas.
    Comparar modelos o enfoques cuando la decisión sea importante.
    Interrogar las propuestas.
    Consolidar una solución.
    Registrar decisiones relevantes.

Build

    Implementar en unidades pequeñas.
    Usar TDD cuando sea apropiado.
    Respetar arquitectura y estándares del proyecto.
    Evitar generar más código del necesario.

Test

    Ejecutar tests.
    Levantar el entorno real.
    Verificar flujos E2E.
    Capturar evidencia.
    Reproducir bugs.
    Corregir hasta cumplir criterios.

Review

    Revisar diff.
    Detectar complejidad innecesaria.
    Comprobar restricciones arquitectónicas.
    Evaluar calidad, seguridad y mantenibilidad.

Ship

    Preparar cambios y PR.
    CI.
    Revisión.
    Entrega según permisos.

La secuencia es una caja de herramientas, no una ceremonia obligatoria.
5.2. Trust Ladder

Autonomía progresiva:

    Asistencia.
    Ejecución verificada.
    Revisión independiente.
    Entrega autónoma reversible.
    Operación autónoma monitorizada.

La confianza debe ganarse con evidencia. No todos los proyectos ni acciones deben alcanzar el mismo nivel.
5.3. Inner loop

Trabajo dentro del repositorio:

    Investigar.
    Diseñar.
    Implementar.
    Probar.
    Corregir.
    Revisar.
    Entregar.

5.4. Outer loop

Captura de eventos externos:

    Issues.
    Bugs.
    CI.
    Mensajes.
    Solicitudes.
    Cambios externos.
    Alertas.

El outer loop transforma eventos en trabajo estructurado y puede activar workflows. Es una fase posterior, no requisito inicial.
5.5. Work queue y coordinator

El coordinador no debe ser un agente permanente que haga todo.

Debe:

    Agrupar tareas relacionadas.
    Detectar dependencias.
    Evitar duplicaciones.
    Delegar tareas independientes.
    Supervisar resultados.
    Mantener un backlog de observaciones.
    Decidir cuándo es útil paralelizar.

La work queue permite agrupar smells, errores y oportunidades de mejora para resolver causas raíz en lugar de tratar cada síntoma aisladamente.
6. Calidad: de instrucciones a restricciones deterministas

La idea transversal de Lauren Tan, Dex Horthy y Lydia Hallie es que las instrucciones no son el mecanismo más fiable para garantizar calidad.

Jerarquía recomendada:

    Diseño de arquitectura y límites de módulos.
    APIs, tipos e invariantes.
    Lint y análisis estático.
    Tests y CI.
    Verificación runtime/E2E.
    Revisión independiente.
    Instrucciones, skills y documentación para aquello que necesita juicio.

Ejemplos:

    Si un agente importa repetidamente desde una capa prohibida, crear una regla de lint.
    Si repite un bug de serialización, añadir un test.
    Si usa un patrón arquitectónico incorrecto, corregir la estructura o introducir una restricción.
    Si olvida un workflow no determinista, crear una skill o hook apropiado.

No convertir cada corrección en una nueva línea de AGENTS.md.
6.1. Correctness no es quality

Un test verde demuestra que se cumplieron los casos comprobados. No demuestra automáticamente buen diseño, mantenibilidad, eficiencia, arquitectura adecuada, ausencia de deuda o seguridad completa.

La evaluación debe tener varias dimensiones.
6.2. Feature maps

Mapa de:

    Funcionalidades.
    Ubicación en el repositorio.
    Dependencias.
    Interfaces.
    Flujos.
    Datos.
    Cómo ejecutar o reproducir cada funcionalidad.

Permite que el agente investigue bugs y funcionalidades sin explorar todo el sistema desde cero.
6.3. Feedback loop

Ciclo:

    Implementar.
    Ejecutar.
    Observar.
    Comparar con la intención.
    Diagnosticar.
    Corregir.
    Repetir.

Debe tener límite de intentos, presupuesto y condiciones de parada.
6.4. Agent evals

Una skill no se considera buena porque esté bien redactada.

Debe evaluarse con tareas reales:

    Tarea de referencia.
    Resultado esperado.
    Métricas.
    Ejecuciones repetidas.
    Comparación antes/después.
    Coste y latencia.
    Regresiones.

7. Simplificación del harness: Philipp Schmid y Ponytail
7.1. Herramientas mínimas

El experimento de Philipp Schmid sugiere que las herramientas especializadas pueden generar overhead cuando el modelo ya puede realizar operaciones equivalentes mediante Bash.

Ejemplo:

    Leer varios archivos en llamadas separadas.
    Buscar símbolos con herramientas específicas.
    Editar cada archivo con una llamada independiente.

Un modelo capaz puede ejecutar una búsqueda y escribir un script que realice varias modificaciones coordinadas.
Propuesta

Auditar todas las herramientas:

    ¿Aporta capacidad nueva?
    ¿Es más segura?
    ¿Es más eficiente?
    ¿Reduce errores?
    ¿Mejora la observabilidad?
    ¿Evita una limitación real de Bash?

Si no aporta nada, eliminarla.

No asumir que Bash es siempre la mejor interfaz. Herramientas específicas pueden ser necesarias para imágenes y contenido multimodal, APIs externas, schemas estrictos, permisos granulares, side effects controlados o interfaces difíciles de auditar desde comandos genéricos.
7.2. CLI antes que MCP redundante

Si MCP solo envuelve una CLI, preferir CLI cuando sea suficiente. Usar MCP cuando aporte integración real, estado estructurado o capacidad que no exista en CLI.
7.3. Simplify

Antes de añadir código:

    ¿Hace falta?
    ¿Ya existe?
    ¿Se puede reutilizar?
    ¿La librería estándar lo resuelve?
    ¿Una dependencia existente lo resuelve?
    ¿Se está creando una abstracción sin valor?
    ¿La interfaz necesita esa complejidad?

Auditar dead code, feature flags abandonadas, factories innecesarias, interfaces con una sola implementación, servicios y capas redundantes y dependencias injustificadas.
8. Ontologías y conocimiento formal

Frank Coyle propone un enfoque neurosimbólico:

    LLM para interpretar, generalizar y razonar.
    Ontología para definir el dominio.
    Reglas para restringir.
    Knowledge Graph para representar hechos y relaciones.

8.1. Diferencias

Taxonomía: clasificación jerárquica de términos.

Ontología: definición formal de entidades, propiedades y relaciones.

Knowledge Graph: instancias y hechos concretos conectados por relaciones.

Reglas: restricciones e inferencias verificables.
8.2. Cuándo usarlo

Aporta valor si:

    Hay vocabulario ambiguo.
    Hay muchas entidades y relaciones.
    Existen reglas de negocio estrictas.
    El agente debe razonar sobre dependencias.
    Hay requisitos de trazabilidad.
    El dominio cambia y las reglas deben compartirse entre agentes.

No aporta suficiente valor para tareas triviales, repositorios pequeños sin dominio complejo o proyectos donde el esquema de tipos y la documentación ya sean suficientes.
8.3. Complementariedad con Engram

Engram conserva experiencias, decisiones y conocimiento recuperable. La ontología define qué conceptos existen y qué relaciones/reglas son válidas.

Ejemplo:

    Memoria: “Este pipeline falló porque el dataset se publicó antes de completar la carga”.
    Ontología: “Un pipeline produce un dataset; un dataset solo se publica cuando su estado es validated; un job de publicación requiere un dataset validado”.

La primera es experiencia; la segunda es una regla de dominio.
9. Modelos especializados: System 1 y System 2

El video de Cloudflare propone reservar el LLM general para razonamiento complejo y delegar tareas repetitivas a modelos especializados.
9.1. System 1

    Clasificación.
    Routing.
    Extracción.
    Normalización.
    Selección de herramientas.
    Detección de intención.
    Transformación de logs a estructuras.

9.2. System 2

    Planificación.
    Arquitectura.
    Debugging complejo.
    Decisiones con tradeoffs.
    Implementación difícil.
    Revisión crítica.

9.3. Flujo combinado

    Modelo especializado filtra o extrae.
    Script/API realiza operaciones deterministas.
    LLM principal recibe contexto reducido.
    LLM razona y ejecuta.
    Validación determinista comprueba la salida.

9.4. Casos en el harness

    Clasificar complejidad de tareas.
    Extraer errores relevantes de logs.
    Clasificar memorias antes de guardarlas.
    Extraer criterios de aceptación.
    Seleccionar herramientas.
    Normalizar solicitudes.
    Filtrar resultados de búsqueda.

No introducir un segundo modelo por defecto. El coste total debe ser inferior al ahorro conseguido.
10. Seguridad y autonomía

Lydia Hallie aporta una distinción esencial:

    Permisos no equivalen a sandbox.

Una regla puede bloquear una llamada, pero una llamada autorizada puede ejecutar scripts o dependencias con efectos secundarios.
10.1. Tres niveles
Bajo riesgo

    Lectura.
    Búsqueda.
    Análisis.
    Tests.
    Inspección.

Autonomía alta.
Riesgo medio

    Edición de código.
    Configuración local.
    Dependencias.
    Refactors.

Autonomía condicionada por alcance, Git, tests y rollback.
Alto riesgo

    Borrado.
    Secretos.
    Infraestructura.
    Deploy.
    Acciones externas irreversibles.
    Modificación de datos de producción.

Aprobación explícita o control equivalente.
10.2. Capas de seguridad

    Deny rules para operaciones prohibidas.
    Permisos mínimos.
    Sandbox de filesystem y red.
    Aislamiento de procesos hijos.
    Secretos fuera del contexto del modelo.
    Entorno efímero para tareas no confiables.
    Registro de acciones.
    Checkpoints y rollback.
    CI y validación antes de publicar.

La seguridad debe imponerse desde el entorno y el sistema operativo, no solo mediante texto.
10.3. Acciones externas

La aprobación de un cambio no debe implicar automáticamente autorización para commit, push, merge, deploy, enviar mensajes o modificar sistemas externos. La autoridad debe estar separada.
11. Software Factory: pipeline propuesto

Combinar Gentle, P Stack, Dex Horthy, Lydia Hallie y ZazenCodes.
11.1. Pipeline lógico
Input / Issue / Request
        |
        v
Intake: intención, autorización, alcance y riesgo
        |
        v
Explore: código, memoria, dependencias y evidencia
        |
        v
Decision: directo, planificado o complejo
        |
        +---- tarea pequeña -------------------+
        |                                      |
        v                                      |
Spec / Feature Document (si hace falta)        |
        |                                      |
        v                                      |
Build / Implement                              |
        |                                      |
        v                                      |
Deterministic Gate: lint, types, tests, build  |
        |                                      |
        v                                      |
Functional Verification                       |
        |                                      |
        v                                      |
Independent Review / RDD                       |
        |                                      |
        +---- corrección acotada ---------------+
        |
        v
Evidence + Candidate State
        |
        v
Delivery decision (separada)
        |
        v
Handoff + Engram + Learning
11.2. Intake

Determinar:

    ¿Qué quiere el usuario?
    ¿Autorizó cambios?
    ¿Qué resultado espera?
    ¿Qué restricciones existen?
    ¿Qué riesgo tiene?
    ¿Qué información falta?
    ¿Vale la pena implementarlo?

11.3. Spec

Solo para tareas sustanciales.

Debe contener:

    Objetivo.
    Alcance.
    No objetivos.
    Restricciones.
    Criterios de aceptación.
    Plan por unidades.
    Dependencias.
    Riesgos.
    Evidencia esperada.
    Estado y siguientes pasos.

Mantener una fuente única de verdad, no varios documentos que se contradigan.
11.4. Build

    Implementación por unidades.
    TDD cuando exista prueba determinista aplicable.
    Límites claros para subagentes.
    Scripts para cambios repetitivos.
    Evitar cambios fuera del alcance autorizado.

11.5. Gate

Comprobaciones baratas primero:

    Format.
    Lint.
    Typecheck.
    Tests focalizados.
    Tests de regresión.
    Build.

Si falla, volver al implementador con el error concreto.
11.6. Verification

Según el tipo de cambio:

    Tests.
    E2E.
    Browser.
    UI.
    Screenshots.
    Logs.
    Reproducción de bug.
    Verificación de rendimiento.
    Contratos y schemas.

11.7. Review

    Review independiente.
    Contexto fresco.
    Reviewer suficientemente capaz.
    Riesgo proporcional.
    Hallazgos concretos y reproducibles.
    No repetir reviews sin razón.
    No aceptar hallazgos especulativos como bugs.

11.8. Approve y delivery

Separar:

    Resultado técnicamente correcto.
    Candidato revisado.
    Autorización para commit.
    Autorización para push.
    Autorización para PR.
    Autorización para merge.
    Autorización para deploy.

12. Arquitectura objetivo para el proyecto
12.1. Pi: orquestador principal

Responsabilidades:

    Interpretar intención.
    Elegir modo de trabajo.
    Recuperar contexto.
    Seleccionar modelo.
    Elegir herramientas.
    Delegar si conviene.
    Supervisar verificación.
    Mantener responsabilidad final.

No crear varios orquestadores permanentes que compitan.
12.2. Herdr: interfaz y gestión de sesiones

Conservar como capa de gestión/observabilidad de sesiones y agentes mientras no duplique innecesariamente capacidades de Pi o Gentle Shell.
12.3. Context Engine

    Engram.
    Memoria de sesión.
    Resúmenes.
    Handoffs.
    Instincts.
    Feature maps.
    ADRs.
    Recuperación contextual.
    Caché.

12.4. Workflow Engine

Skills compactas, bajo demanda:

    clarify
    plan
    research
    debug
    simplify
    verify
    review
    attack
    learn
    recall
    design

No todas deben estar siempre activas.
12.5. Execution Engine

    Bash.
    CLI.
    Scripts.
    APIs.
    Pi tools.
    Subagentes.
    Git worktrees.
    Playwright/CDP.
    Automatización gráfica cuando no exista interfaz más determinista.

Orden de automatización:

    API.
    CLI.
    DOM/CDP/Playwright.
    Computer Use / clicks.

12.6. Trust Engine

    RDD.
    Guardrails.
    Sandbox.
    Lint.
    Tipos.
    Tests.
    E2E.
    Review.
    CI.
    Evidencias.
    Rollback.

12.7. Learning & Evaluation Engine

    Instincts.
    Extracción de patrones.
    Evals.
    Evaluación de skills.
    Quality sampling.
    Benchmark de modelos y harnesses.
    Promoción controlada de patrones a reglas.

12.8. Cost & Performance transversal

    Selección de modelos.
    Contexto selectivo.
    Caching.
    Batch operations.
    Límites de tokens.
    Límites de tiempo.
    Límites de coste.
    Concurrencia.
    Reintentos acotados.
    Medición del coste por tarea.

13. Modos adaptativos
Modo 1: Directo

Para tareas claras, pequeñas y de bajo riesgo.

    Entender.
    Recuperar contexto mínimo.
    Inspeccionar.
    Implementar.
    Verificar.
    Entregar.

Sin plan formal ni subagentes obligatorios.
Modo 2: Planificado

Para features y cambios con incertidumbre moderada.

    Clarificar.
    Explorar.
    Recuperar memoria.
    Identificar dependencias.
    Diseñar.
    Definir criterios.
    Crear feature document.
    Implementar por unidades.
    Verificar.
    Revisar.
    Guardar handoff.

Modo 3: Autónomo complejo

Para refactors, debugging difícil o tareas paralelizables.

    Coordinator temporal.
    Exploración paralela.
    Especificación.
    Delegación acotada.
    Worktrees independientes.
    Implementación.
    Gate.
    Verificación independiente.
    Review adversarial cuando aplique.
    Consolidación.
    Evidencias.
    Delivery bajo autoridad definida.

No usar concurrencia si las tareas comparten archivos, decisiones o estado.
14. Subagentes

Roles temporales:

    Explorer.
    Researcher.
    Implementer.
    Tester.
    Reviewer.
    Security Reviewer.
    Coordinator.

Cada delegación debe incluir:

    Objetivo.
    Contexto mínimo.
    Archivos permitidos.
    Restricciones.
    Criterios de aceptación.
    Permisos.
    Presupuesto.
    Formato de salida.
    Evidencia requerida.

El agente principal conserva la responsabilidad final.

Comenzar con un máximo de dos subagentes simultáneos y aumentar solo si las evaluaciones muestran beneficio.

Evitar:

    Swarms sin necesidad.
    Duplicación de implementaciones.
    Múltiples agentes modificando el mismo archivo.
    Agentes permanentes que consumen contexto y recursos.
    Delegación sin verificación.

15. Memoria y aprendizaje continuo

Separar claramente:
Tipo	Contenido	Duración
Caché	Resultados reproducibles	Temporal
Sesión	Objetivo y estado actual	Sesión
Episódica	Experiencias y soluciones	Persistente
Semántica	Hechos y preferencias	Persistente
Procedimental	Skills	Versionada
Instincts	Patrones candidatos	Revisable
ADR	Decisiones de arquitectura	Proyecto

Ciclo:
Error / corrección / descubrimiento
            |
            v
       Observación
            |
            v
   Clasificación y evidencia
            |
            v
 ¿Memoria, test, regla, skill o ADR?
            |
            v
       Evaluación
            |
            v
     Promoción versionada
            |
            v
     Evals y regresiones

No auto-modificar políticas críticas sin validación.
16. Evaluación experimental

No asumir que el harness más completo es mejor.

Comparar variantes:

    Pi directo.
    Pi + instrucciones mínimas.
    Pi + Engram.
    Pi + Engram + ODD/skills.
    Pi + verificación/RDD.
    Pi + subagentes.
    Harness completo.

16.1. Dataset de evaluación

Construir un conjunto propio de tareas:

    Bug sencillo.
    Bug complejo.
    Feature pequeña.
    Feature grande.
    Refactor.
    Cambio arquitectónico.
    Investigación read-only.
    Cambio UI con E2E.
    Tarea de documentación.
    Recuperación de decisión anterior.
    Tarea con restricciones de seguridad.
    Tarea que exige delegación.

Cada tarea debe tener:

    Estado inicial del repo.
    Solicitud.
    Criterios de aceptación.
    Tests o verificador.
    Estándar de calidad.
    Riesgo.
    Resultado esperado.

16.2. Métricas
Métrica	Qué mide
Task success	Resultado correcto
Quality score	Calidad según estándar del proyecto
Cost per success	Coste por tarea correcta
Latency	Tiempo total
Tool calls	Overhead de herramientas
Model calls	Número de interacciones
Tokens	Contexto y generación
Rework	Iteraciones de corrección
Human interventions	Intervenciones necesarias
Regression rate	Daños introducidos
Security violations	Violaciones de permisos
Memory retrieval	Recuperación correcta de contexto
Skill uplift	Mejora atribuible a una skill
Reviewer precision	Hallazgos válidos frente a falsos positivos

Ejecutar cada tarea varias veces si el modelo tiene variabilidad. Una sola ejecución no permite separar señal de ruido.
16.3. Comparación de modelos

No elegir modelos solo por benchmarks públicos o precio por millón de tokens.

Medir:

    Coste total por tarea.
    Calidad.
    Iteraciones.
    Velocidad.
    Cache hit.
    Capacidad de seguir restricciones.
    Calidad de edición.
    Capacidad de debugging.
    Calidad de review.

Usar modelos baratos para tareas acotadas y modelos fuertes para arquitectura, debugging complejo y review crítico, pero validarlo con pruebas propias.
17. Decisiones recomendadas
Adoptar como fundamentos

    Engram con sus políticas de escritura y recuperación.
    ODD como workflow adaptativo.
    RDD como referencia de verificación y autoridad.
    Pi como orquestador principal.
    Herdr como gestor de sesiones mientras aporte valor.
    Guardrails deterministas.
    Evals reales de agentes y skills.
    Contexto selectivo y Progressive Disclosure.
    Coste por resultado correcto como métrica principal.

Adoptar de forma selectiva

    P Stack: workflows de investigación, diseño, build, test y review.
    ECC: hooks, instincts, memory patterns, evals y seguridad.
    Ponytail: simplificación y auditoría.
    Software Factory: intake, gate, review y observabilidad.
    Lydia Hallie: sandbox, permisos y verificación incremental.
    Philipp Schmid: reducir herramientas redundantes y agrupar operaciones.
    Ontologías: solo para dominios que las necesiten.
    System 1: clasificación y extracción cuando reduzcan coste real.

No adoptar automáticamente

    Instalar todos los packs de skills.
    Construir un swarm permanente.
    Crear un coordinador para cada tarea.
    Usar vectores para toda memoria.
    Crear un Knowledge Graph universal.
    Crear MCPs que solo envuelvan CLIs.
    Añadir un modelo de routing para cada llamada.
    Automatizar deploy o merge sin evidencia y autorización.
    Convertir cada corrección en una instrucción permanente.
    Planificar formalmente cada tarea pequeña.

18. Roadmap de implementación
Fase 0 — Auditoría del entorno

    Inspeccionar Pi y configuración.
    Inspeccionar Gentle AI, Gentle Shell, Engram y RDD.
    Revisar Herdr y herramientas actuales.
    Identificar duplicaciones.
    Definir estándar personal de calidad.
    Confirmar versiones y compatibilidad.
    Recuperar la ruta correcta del directorio harness del repositorio Prim.

Entregable: mapa de capacidades existentes y faltantes.
Fase 1 — Memoria

    Integrar Engram.
    Aplicar protocolo de escritura.
    Aplicar protocolo de recuperación.
    Confirmar resolución de proyecto.
    Usar búsqueda compacta y recuperación progresiva.
    Implementar resúmenes y handoffs.
    Evaluar calidad de recuperación.

Fase 2 — ODD y workflows

    Implementar autorización y read-only.
    Implementar clasificación adaptativa.
    Crear ruta directa y ruta sustancial.
    Añadir feature document cuando corresponda.
    Implementar resume test.
    Incorporar test-first cuando aplique.
    Crear skills esenciales.

Fase 3 — Verificación y seguridad

    Checks deterministas.
    RDD o lifecycle equivalente.
    Candidato identificable.
    Evidencias asociadas.
    Reviewer independiente.
    Sandbox.
    Permisos por riesgo.
    Rollback.
    CI.

Fase 4 — Simplificación y coste

    Auditar herramientas.
    Comparar Bash frente a herramientas específicas.
    Reducir llamadas redundantes.
    Añadir scripts deterministas.
    Medir tokens y coste por tarea.
    Probar modelos económicos y fuertes.

Fase 5 — Subagentes

    Delegación acotada.
    Roles temporales.
    Worktrees.
    Límite de concurrencia.
    Coordinator para tareas complejas.
    Evaluar coste/beneficio.

Fase 6 — Learning y evals

    Registrar correcciones.
    Extraer instincts.
    Evaluar skills.
    Promover patrones validados.
    Quality sampling.
    Comparación de variantes.

Fase 7 — Capacidades avanzadas

    Modelos System 1.
    Ontologías.
    Feature maps.
    Outer loop.
    GitHub Issues/CI.
    Software Factory multi-job.

19. Riesgos y tensiones que deben resolverse
19.1. Minimalismo frente a especialización

Bash reduce llamadas y herramientas, pero herramientas específicas pueden ser más seguras o expresar mejor una operación.

Resolución: interfaz mínima por defecto; herramientas especializadas solo con beneficio demostrado.
19.2. Autonomía frente a control

Más autonomía reduce intervención, pero aumenta el impacto de errores.

Resolución: autonomía por riesgo y reversibilidad, con sandbox y verificación.
19.3. Memoria frente a contaminación

Más memoria no equivale a mejor memoria.

Resolución: escritura selectiva, retrieval progresivo, revisión de vigencia y separación de scopes.
19.4. Skills frente a capacidad del modelo

Una skill que antes ayudaba puede convertirse en ruido con modelos nuevos.

Resolución: evaluar skills por modelo y tarea; retirar instrucciones redundantes.
19.5. Paralelismo frente a coordinación

Más agentes no garantizan más velocidad.

Resolución: paralelizar solo tareas independientes y medir overhead.
19.6. Tests frente a calidad

Los tests pueden validar un comportamiento limitado y no detectar mal diseño.

Resolución: combinar correctness, arquitectura, maintainability, seguridad y revisión.
19.7. Review frente a autoridad

Una revisión aprobada no equivale a permiso de entrega.

Resolución: separar aprobación técnica y acciones externas.
19.8. Ontologías frente a complejidad

Las ontologías pueden formalizar dominios, pero mantenerlas tiene coste.

Resolución: introducirlas cuando existan relaciones y reglas cuyo valor supere el coste de modelarlas.
20. Glosario

    Harness: entorno y mecanismos que permiten al modelo trabajar con herramientas, contexto, reglas y verificaciones.
    Agent loop: ciclo de razonamiento, herramienta, resultado y nuevo razonamiento.
    ODD: Organic Driven Development; workflow adaptativo de desarrollo.
    RDD: Receipt-Driven Development; revisión de un candidato exacto con evidencia y autoridad delimitada.
    Engram: sistema de memoria persistente.
    FTS5: motor full-text search de SQLite.
    Progressive Disclosure: recuperar primero una vista compacta y ampliar solo cuando se necesita.
    Instinct: observación candidata sobre un patrón de comportamiento.
    Skill: procedimiento reutilizable y parametrizado.
    Hook: ejecución determinista asociada a un evento.
    Guardrail: restricción que evita acciones o patrones no permitidos.
    Feature map: mapa de funcionalidades, dependencias y formas de probarlas.
    Trust Ladder: progresión de autonomía según evidencia.
    Inner loop: ciclo de desarrollo dentro del repositorio.
    Outer loop: captura y procesamiento de eventos externos.
    Software Factory: pipeline de ingeniería donde agentes realizan parte del trabajo, pero el sistema conserva controles de calidad.
    System 1: modelo rápido/especializado para clasificación o extracción.
    System 2: modelo de razonamiento general y profundo.
    Ontology: modelo formal de conceptos y relaciones de un dominio.
    Knowledge Graph: entidades y hechos conectados.
    Candidate: versión exacta del cambio que se somete a revisión.
    Evidence / Receipt: resultado verificable asociado a una operación o candidato.
    Quality sampling: revisión rigurosa de muestras para detectar fallos sistémicos.
    Resume test: criterio para determinar si una tarea puede retomarse con la solicitud y el diff o necesita un artefacto de continuidad.

21. Bibliografía y enlaces
Videos

    Pstack: How a Cursor Engineer Ships Code With AI
    All Code Is Slop (Except Mine) — Lauren Tan
    Así usa la IA una ingeniera de SpaceX — ConquerAI
    LIVE: Poteto on shipping 1,000's of PR's a month — Matt Pocock
    Pocock vs Pstack vs Osmani
    Claude Code Cuts Token Usage by 94% — Ponytail
    Así creo skills de IA que realmente uso todos los días — Fazt
    MiniMax M3.1 Flash
    5 herramientas open source que cambiarán tu flujo de trabajo — Fazt
    Dejé de pagar 4 suscripciones de IA por ESTOS repos — Fazt
    I deleted 90% of my harness — Philipp Schmid
    Ontologies as Guardrails for Agents — Frank Coyle
    12 Rules for a Software Factory That Doesn't Ship Slop — Dex Horthy
    Rethinking Claude Code Best Practices — Lydia Hallie
    Why Cloudflare Became a Neolab — Michelle Chen
    Build a Better Software Factory with Claude Code — ZazenCodes

Repositorios

    Prim / harness
    Prim README
    Everything Claude Code (ECC)
    Gentle AI
    Gentle Shell
    Engram
    Pi

Documentación técnica

    Engram — Technical Reference
    Engram — Pi Plugin
    Gentle AI — Usage / ODD
    Gentle AI — Organic RDD
    Gentle AI — Review Integration
    Gentle Shell — Delegated Verification
    Gentle Shell — Orchestrator Verification
    Gentle Shell — Orchestrator
    Gentleman Programming

Fuentes complementarias mencionadas

    P Stack overview / working copy — copia de trabajo; no asumir que es upstream original.
    P Stack port for Claude Code — port no oficial.
    Everything Claude Code — documentación y guías

22. Conclusión final

La arquitectura recomendada no es “Gentle + ECC + P Stack + muchos agentes”. Es una síntesis de sus mejores principios:

    Engram conserva conocimiento útil, con políticas de escritura y recuperación.
    ODD decide cuánto proceso necesita cada tarea.
    RDD establece cómo demostrar que un candidato concreto fue revisado.
    Pi orquesta sin multiplicar capas de control.
    Bash, CLI y scripts cubren la mayoría de operaciones; las herramientas especializadas se justifican por valor real.
    Skills contienen workflows reutilizables, pequeños y evaluados.
    Subagentes se utilizan temporalmente cuando existe paralelismo o especialización.
    Guardrails, sandbox, tests y CI hacen cumplir restricciones que no deben depender de la memoria del modelo.
    Ontologías formalizan dominios complejos cuando se necesita consistencia semántica y lógica.
    Modelos especializados reducen coste en clasificación y extracción, dejando el razonamiento profundo al modelo principal.
    Evals deciden qué componentes se conservan, modifican o eliminan.
    La autonomía crece únicamente donde el resultado es verificable y las acciones son reversibles o están autorizadas.

Regla que debe gobernar el diseño:

    Construir el harness mínimo que permita alcanzar el resultado esperado con la calidad requerida, conservar el conocimiento que evita repetir trabajo y demostrar con evidencia que el resultado es correcto.

No optimizar para tener más agentes, más skills, más memoria, más herramientas o más automatización. Optimizar para producir mejores resultados con menos coste, menos complejidad y menos intervención innecesaria.



