# Formato de las skills del harness

Las skills del harness siguen el **estándar de Agent Skills**
(`agentskills.io`), que es lo que implementa Pi y lo que otros agentes
entienden. Este documento es la forma concreta en el harness: qué se exige, qué
se rechaza y quién manda.

## Dos clases de contenido

| | Instrucciones | Skills |
|---|---|---|
| Cuándo se cargan | siempre, con el prompt | bajo demanda, cuando la tarea las pide |
| Dónde viven | `harness/common/instructions/` y `harness/agents/<id>/instructions/` | `harness/skills/<id>/` |
| Ejemplos | estilo, evaluación, método | logging, testing, research |

El contenido que debe estar **siempre** es instrucción, no skill: cada agente
lo carga de forma distinta y la política no puede depender de eso.

## Frontmatter

Se adopta el estándar tal cual, más las dos claves que ZeroClaw usa de forma
nativa (`always`, `tags`). Pi ignora las claves que no conoce.

```yaml
---
name: pdf-tools                  # obligatorio. kebab-case, = carpeta, <=64
description: >                   # obligatorio. qué hace + cuándo aplica. <=1024
  Extrae texto y tablas de PDF. Usar al leer, convertir o inspeccionar PDFs.
license: MIT                     # opcional
compatibility: python3.12        # opcional
metadata:                        # opcional. pares clave-valor
  scope: documentos
tags: [pdf, docs]                # opcional
allowed-tools: [Read, Write]     # opcional (experimental en Pi)
always: false                    # opcional. ZeroClaw: la politica va siempre en linea
disable-model-invocation: false  # opcional. Pi: la skill solo por comando
---
```

Claves que **no** se usan: `id` (duplicaba `name`), `scope` y `activation` (su
contenido va en `description`, que es lo que el modelo lee para decidir).

## Cuerpo

```markdown
# Título

Un párrafo: qué es y para qué.

## Procedimiento      # los pasos, numerados. Requerido si es un workflow.
## Reglas             # límites y excepciones. Opcional.
## Referencias        # rutas relativas a references/ y assets/. Opcional.
```

Una skill, una responsabilidad. Lo determinista va a `scripts/`, no a prosa.
Los archivos se nombran con rutas relativas a la carpeta de la skill.

## Carpeta

```
<id>/
├── SKILL.md        # obligatorio
├── scripts/        # ejecutables deterministas
├── references/     # docs que la skill lee cuando hacen falta
└── assets/         # plantillas o archivos para copiar
```

Nada más: no hay `README.md` dentro de la skill (redundante con `SKILL.md`),
ni notas, ni borradores, ni symlinks.

## Qué toma el instalador

| | |
|---|---|
| Toma | `SKILL.md`, `scripts/`, `references/`, `assets/` |
| Ignora | cualquier otra cosa, avisando en la salida |
| Rechaza | falta `SKILL.md`, falta `description`, `name` ≠ carpeta, `name` con mayúsculas o espacios, `description` > 1024, frontmatter inválido, symlinks, `SKILL.md` > 50 KB |

Dos skills con el mismo `name` son un error, no "gana el primero".

## Dónde nacen las skills nuevas

Una skill nueva **no** se escribe en `harness/skills/`. Se escribe en
`harness/inbox/<id>/` y de ahí se decide si entra o no. El instalador nunca
instala lo del inbox.

Motivo: las skills del harness son estándar de la casa y se cambian a mano;
las skills que crea un agente nacen en el inbox, se revisan y se promoven. Las
skills de un proyecto van en `.agents/skills/` del proyecto, no en el harness.

## Código: el source queda en el repo, el binario se instala

Una skill no instala código fuente. El source vive en el repo
(`harness/tools/<herramienta>/`) y lo que llega a la máquina es el binario en el
PATH, para que el check se pueda correr desde cualquier ruta. Los `scripts/` de
una skill son fuente: se leen y se ejecutan desde la carpeta de la skill.

## Verificación

`check_skill` revisa el formato de las skills: frontmatter, `name` = carpeta,
carpetas permitidas, symlinks y tamaños. Sale con el mismo contrato que
`check_style` (código 1 y una línea `error: ` por problema).

Corre en el hook de git, antes del commit, para que una skill errada no llegue
al repo. El hook vive en `.githooks/` y se activa con:

```sh
git config core.hooksPath .githooks
```
