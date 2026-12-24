---
name: ingest
description: "Ingiere un documento al RAG: lo extrae con AnyDoc, lo versiona y guarda el resumen. Usar cuando llega un documento por cualquier canal (discord, email, slack, un archivo) y hay que entenderlo, buscarlo despues o servirlo."
tags: [documents, rag, anydoc]
allowed-tools: [Read, Write, Edit, Bash, Glob]
---

# Ingesta de documentos

Un documento entra al RAG y queda disponible para buscarlo y para servirlo tal
cual, sin volver a razonarlo.

## Procedimiento

1. Extraé el texto: `docs extract <archivo>`. Sale el Markdown.
   El archivo puede venir de cualquier canal: no importa de dónde llegó.
2. Leé el Markdown y escribí el resumen: qué dice, en dos o tres frases.
3. Ingeri: `docs ingest <archivo> --summary "..." --source <canal> --source-ref <id del mensaje> --title "..."`.
   `--source` es el canal por el que llegó (discord, email, slack, archivo).
   Si el archivo viene de un repo, sumá `--scope project --project <repo>`.
4. Verificá: `docs search "<palabras>"`.

El `source-ref` es lo que ata las versiones: el mismo mensaje con otro archivo
es una versión nueva del mismo documento.

## Reglas

- El resumen lo escribes vos, una vez. Después sale de la base sin tokens.
- Todo documento entra completo: no resumas lo que guardás.
- Un PDF escaneado no tiene texto: `docs extract` lo avisa. Las páginas las
  leés vos con el modelo y lo guardás como texto.
- El contenido va a la base, no al repo. Al repo solo el código.

## Herramientas

- `docs` — extrae, ingiere, busca y sirve. Lo instala el harness.
- AnyDoc — el motor de extracción (viene adentro de `docs`).

## Ejemplo

```sh
docs extract informe.pdf
docs ingest informe.pdf --summary "Informe de ventas del Q3: 12% menos que Q2." \
  --source email --source-ref mail-884 --title "Ventas Q3"
docs search "ventas Q3"
```
