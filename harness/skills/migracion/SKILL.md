---
name: migracion
description: "Playbook de migracion: como encarar un trabajo de migracion (de pipelines, de datos o de plataforma) con el mapeo antes del codigo, la ventana minima antes de la completa y el rollback declarado. Cargar cuando el trabajo es mover algo de un lado a otro."
tags: [playbook, migracion]
---

# Migración

Una migración mueve algo de un lado a otro: un pipeline, un esquema, una
plataforma. El trabajo no es escribir el código nuevo: es **conocer el
original y el destino antes de escribir una línea**, y poder volver atrás.

El orden es estricto y no se negocia: análisis, verificación en destino,
diseño, alineación con los estándares, implementación, validación, ajuste de
recursos.

## Antes de tocar

- Leé el trabajo original **completo**: el script, el job, el notebook. No un
  fragmento.
- Identificá **todas** las fuentes con sus identificadores completos
  (`schema.tabla`, `topic`, `bucket/path`, `base.tabla`) y las columnas que
  usa cada una (joins, filtros, agregaciones).
- Documentá la lógica de negocio: transformaciones, filtros, reglas,
  enriquecimientos.
- Identificá el **destino** y el esquema que espera: columnas, tipos,
  particionado, formato.
- Anotá las dependencias externas: catálogos, UDFs, secretos, configuraciones.
- Escribí el **rollback** antes de migrar. Si no lo podés escribir, todavía
  no es una migración: es un experimento.

## El procedimiento

1. **Análisis del original**: lo del punto anterior, en el documento de
   trabajo.
2. **Verificación de las fuentes en el destino**: para cada fuente, ubicá la
   equivalente real (si no existe con el mismo nombre, buscá el singular, el
   plural, los prefijos, los alias). De cada una: identificador completo en el
   destino, estructura de campos, una muestra de 3 a 5 registros y volumen
   aproximado. Dejá el **mapeo** escrito: `nombre_viejo → nombre_nuevo →
   campos_disponibles`. Sin mapeo completo no se escribe código.
3. **Diseño del pipeline migrado**: el esquema de salida, cada relación del
   original mapeada a fuentes reales, la decisión para cada campo que falta o
   cambió de nombre, la estrategia de particionado y la ventana de proceso, y
   las transformaciones que hubo que adaptar (UDFs, funciones propietarias,
   dialectos SQL).
4. **Alineación con los estándares** del destino: columnas de auditoría
   obligatorias, convenciones de nombres, gestión de secretos (nunca
   hardcodeados), optimizaciones de lectura y escritura propias del destino,
   restricciones sobre UDFs o funciones no aprobadas, permisos y roles.
5. **Implementación**: código según el diseño del punto 3. Las fuentes
   opcionales o faltantes se manejan con caída a `NULL`: nunca se asumen.
   Un artefacto por pipeline completo, salvo que el volumen diga otra cosa.
   Los recursos, con el volumen estimado.
6. **Validación**: primero una ventana mínima (un día o una muestra). Contá
   los registros contra el origen, compará la distribución por las dimensiones
   clave (fecha, canal, tipo), verificá que los campos de enriquecimiento no
   sean todos `NULL`, y compará una muestra con el resultado viejo si existe.
   Después escalá gradualmente: mínimo → semana → mes → ventana completa.
7. **Ajuste de recursos**: medí el volumen real por periodo y ajustá memoria,
   paralelismo y particiones. Si la memoria o el disco no dan, procesá por
   lotes (día por día, mes por mes). Mirá el plan de ejecución para detectar
   shuffles o sesgos que no hacen falta, y verificá que los broadcasts y
   lookups no superen los límites del motor.

## Las decisiones

Las decide el agente, y se anotan en el documento de trabajo:

- Qué pasa con cada campo que falta o cambió de tipo: `NULL`, derivarlo o
  quitarlo.
- Qué transformaciones se adaptan y cómo.
- La ventana de validación y el orden de escalamiento.
- La estrategia de particionado y la de recursos.

Las pregunta a la persona, porque cambian el resultado y hay más de una
respuesta válida:

- El destino y su esquema esperado.
- El volumen y la ventana que hay que cubrir.
- Qué se abandona a propósito (un campo, una fuente, una regla).
- Si la migración corre en paralelo con el original o lo reemplaza.

## Las skills

- `estandar-codigo`: el estándar de código del destino, antes de escribir.
- `code-navigation`: para encontrar el original y sus dependencias sin leer
  todo.
- `testing`: los tests del pipeline, contra el patrón de la skill.
- `runtime-verification`: la ejecución mínima, con su recibo.
- `task-doc`: si la migración es grande, el documento con el rollback.
- `delegar`: si el volumen de lectura no entra en un lote, delegá la
  exploración.

## Las verificaciones

- [ ] Todas las fuentes verificadas y anotadas con su nombre en el destino.
- [ ] Todos los joins usan campos que existen de verdad.
- [ ] Los tipos son compatibles en las condiciones de join.
- [ ] Las optimizaciones de lectura aplicadas (pushdown, broadcast).
- [ ] La expresión de particionado genera el formato correcto.
- [ ] Los recursos están calculados para el volumen estimado.
- [ ] La ventana mínima pasó antes de escalar.
- [ ] Las columnas de auditoría están.
- [ ] Ningún secreto hardcodeado.
- [ ] Las diferencias con el original están documentadas.

## Lo que vuelve a Entry

- El **mapeo** de cada fuente y campo: `nombre_viejo → nombre_nuevo → campos`.
- Las **diferencias** con el original, una por una, con su motivo:
  - Fuente o tabla: `nombre_viejo` → `nombre_nuevo`.
  - Campos quitados: `campo` — motivo.
  - Campos nuevos: `campo` — origen.
  - Campos renombrados: `viejo` → `nuevo`.
  - Tipos cambiados: `campo`: `tipo_viejo` → `tipo_nuevo` — impacto.
  - Lógica modificada: `qué` — motivo.
- Las **decisiones pendientes**, con la pregunta abierta y a quién le toca.
- La **evidencia de la validación**: la ventana que pasó, el conteo y la
  comparación con el origen.
