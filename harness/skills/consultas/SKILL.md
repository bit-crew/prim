---
name: consultas
description: "Responde una consulta puntual leyendo la fuente primaria (documentacion, una API, logs, el codigo) y da una respuesta corta con su fuente. Usar cuando hay que verificar un dato, leer la documentacion de algo o entender un error."
tags: [consulta, fuentes]
allowed-tools: [Read, Write, Edit, Bash, Glob, Grep]
---

# Consultas

Una consulta es una pregunta con respuesta. Se lee la fuente primaria y se
responde. Sin informe, sin secciones, sin plantilla.

## Procedimiento

1. **Qué se pregunta exactamente.** Si la pregunta es ambigua, la parte
   ambigua se responde y se dice cual es.
2. **La fuente primaria**: la documentación oficial, el codigo, los logs, la
   API. No un resumen de un resumen.
3. **La respuesta, corta**: el dato, el numero, el comportamiento. Con el
   lugar exacto donde sale (el archivo y la linea, la url, el log).
4. **Lo que no se pudo verificar**, si hubo algo.

## Cuando la consulta es grande

Si la consulta termina siendo una investigación —un proyecto con una hipótesis
nueva, un plan entero, elegir entre sistemas completos—, **no la sigas de punta
a punta**: pedile la investigación al OAS (la skill `research` del canon que
sirve el Core) y seguí con lo que estabas haciendo.

## Reglas

- Una respuesta simple: lo que se pregunto, con su fuente. Nada de informe.
- Si la respuesta sale de varios lugares, la fuente principal primero.
- Si no lo encontraste, decilo: "no esta en la documentacion" es una
  respuesta valida.
- Si la consulta revela algo que **otro agente va a necesitar** (una convención
  del repo, un documento externo), va al repo o al RAG: mira la skill
  `research` del canon.

## Herramientas

- Las que tengas: lectura de archivos, busqueda en el codigo, la
  documentacion, los logs, el RAG a traves del OAS.
