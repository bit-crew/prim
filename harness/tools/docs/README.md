# docs

Los documentos: se ingieren, se versionan y se sirven.

## Uso

```sh
docs extract informe.pdf                      # el Markdown del documento
docs ingest informe.pdf --summary "..." \
  --source email --source-ref mail-884 --title "Ventas Q3"
docs get <id> --field summary                 # el resumen, tal cual
docs get <id> --field content                 # el contenido completo
docs search "ventas Q3" [--project prim]      # filtros + similitud
docs list [--project prim] [--limit 20]
docs render <id>                              # HTML con el theme
docs jobs --status pendiente                 # los trabajos por tomar
docs job <id> --take                         # el OAS lo toma
docs job <id> --close --summary "..."        # lo cierra con su resumen
docs dsn                                      # dónde está la base
```

## La base

SQLite local por defecto (`~/.local/share/prim/harness/docs.db`); Turso cuando
hay core (`PRIM_DOCS_DSN=libsql://...` + `PRIM_DOCS_TOKEN`). Mismo esquema,
mismo dialecto: cambiar de destino es cambiar el DSN.

## Las versiones

Una fila por versión. `id` es la identidad del documento (sale de
`--source-ref`), `version` cuenta, `vigente` marca la que aplica y
`superseded_by` la cadena. El mismo contenido no crea versión (dedupe por
`content_hash`). El original va content-addressed: la clave es el sha256 del
archivo, así que el mismo archivo subido cien veces se guarda una vez.

## Los trabajos

Un trabajo es un pedido que alguien deja y el OAS toma, resuelve y cierra.
El estado es `pendiente` -> `corriendo` -> `hecho` (o `fallo`, con el motivo).

```sh
docs investigar "¿qué base de datos conviene?" --por cag --canal mcp
docs jobs --status pendiente
docs job <id> --take
docs job <id> --close --summary "qué se concluyó" --documents "doc-1,doc-2"
docs job <id> --fail --reason "no se pudo verificar"
```

`docs investigar` devuelve el id y el turno sigue: el pedido queda registrado y
el OAS lo toma después. `docs job <id>` muestra el estado y, cuando está
cerrado, el resumen y los documentos.

El registro es lo que queda: el despertar de quien pidió es una cortesía y el
trabajo conserva su estado para siempre.

## El embedding

Opcional, y sin proveedor asumido: si hay `PRIM_EMBED_URL`, `PRIM_EMBED_KEY` y
`PRIM_EMBED_MODEL` (el mismo proveedor que el modelo del agente, con una API
compatible con `/embeddings`), el vector se guarda y la búsqueda usa la
similitud. Sin configuración, el documento se guarda igual y la búsqueda es por
palabras.
