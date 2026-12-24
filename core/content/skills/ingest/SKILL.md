---
name: ingest
description: "Ingiere un documento al RAG: lo extrae con AnyDoc, lo versiona y guarda el resumen. Usar cuando llega un documento por cualquier canal (discord, email, slack, un archivo) y hay que entenderlo, buscarlo despues o servirlo."
tags: [documents, rag, anydoc]
allowed-tools: [Read, Write, Edit, Bash, Glob]
---

# Ingesta de documentos

Un documento entra al RAG y queda disponible para buscarlo y para servirlo tal
cual, sin volver a razonarlo.

Las operaciones son del Core y llegan por MCP: `knowledge.ingest`,
`knowledge.query`, `knowledge.get` y `knowledge.render`. No hay comando que
copiar: el Core es el dueño de la base, de las versiones y del ámbito.

## Procedimiento

1. Leé el archivo y escribí el resumen: qué dice, en dos o tres frases. El
   resumen lo escribes vos, una vez.
2. Ingeri con `knowledge.ingest`:
   - `path`: la ruta del archivo que llega. El Core lo extrae con AnyDoc.
   - `summary`: el resumen que escribiste.
   - `source`: el canal por el que llegó (discord, email, slack, archivo).
   - `source_ref`: el id del mensaje, la url o la ruta. Es lo que ata las
     versiones: el mismo mensaje con otro archivo es una versión nueva del
     mismo documento.
   - `title`: el título.
   - `project`: el proyecto al que pertenece. Por defecto, la organización.
3. Verificá con `knowledge.query`: las palabras que lo describen. La búsqueda
   va por texto y por similitud.

El `source_ref` es lo que ata las versiones: el mismo mensaje con otro archivo
es una versión nueva del mismo documento.

## Dónde aterriza el resultado

- El contenido completo va a la base del Core, con su versión y su
  `content_hash`. El original es la evidencia y se guarda una vez.
- El resumen es lo que sale en cada consulta: sale de la base sin tokens.
- La versión que era vigente queda histórica: `superseded_by` apunta a la
  nueva, y la vigente es la que se busca.
- La búsqueda es por texto y por similitud (embeddings). Si el modelo del
  embedding cambia, los vectores viejos no cuentan: el documento se busca por
  palabras hasta que se rehagan.
- El ámbito lo aplica el Core: el OAS ingiere donde sea; una persona, solo en
  el proyecto donde está.

## Reglas

- El resumen lo escribes vos, una vez. Después sale de la base sin tokens.
- Todo documento entra completo: no resumas lo que guardás.
- Un PDF escaneado no tiene texto: la ingesta lo avisa. Las páginas las leés
  vos con el modelo y las guardás como texto.
- El contenido va a la base, no al repo. Al repo solo el código.

## Herramientas

- `knowledge.ingest` — ingiere el documento y devuelve su id y su versión.
- `knowledge.query` — busca por texto y por similitud, con el límite.
- `knowledge.get` — trae el documento, una versión o un campo.
- `knowledge.render` — trae el HTML con el theme.
- AnyDoc — el motor de extracción (lo usa el Core).

## Ejemplo

```json
{"tool": "knowledge.ingest", "arguments": {
  "path": "/tmp/informe.pdf",
  "summary": "Informe de ventas del Q3: 12% menos que Q2.",
  "source": "email",
  "source_ref": "mail-884",
  "title": "Ventas Q3"
}}
{"tool": "knowledge.query", "arguments": {"query": "ventas Q3"}}
```
