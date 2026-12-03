---
name: diagrams
description: "Crea diagramas de arquitectura y flujos en SVG con D2 y el theme del proyecto. Usar cuando hay que dibujar un diagrama, un flujo, una arquitectura o un estado."
tags: [diagrams, d2, svg]
allowed-tools: [Read, Write, Edit, Bash, Glob, Grep]
---

# Diagramas

Un diagrama es un archivo D2 (`.d2`) que se dibuja a SVG. El SVG lleva los
colores del theme y se ve bien en modo claro y en modo oscuro.

## Procedimiento

1. Escribí el diagrama en `<nombre>.d2`.
2. Corré `scripts/diagram.sh <nombre>.d2`: dibuja y revisa.
3. Commiteá los dos archivos. El `.d2` es la fuente; el SVG se regenera.

## Reglas

- Los colores salen del theme: no los escribas en el `.d2`.
- Una etiqueta: hasta tres palabras.
- El `.d2` va al repo. El SVG se regenera, no se edita a mano.
- Sin sombras, sin degradados, sin radios: lo dice el theme.

## Herramientas

- `visual` — dibuja (`visual render`) y revisa (`visual check`). Lo instala
  el harness.
- `d2` — el motor de diagramas. Lo instala el harness. Si no está, `visual
  render` lo avisa; la instalación manual es el binario de la release oficial
  de D2 en `~/.local/bin`.

## Ejemplo

```d2
servidor -> gateway: trafico
gateway -> base: consulta
```

Con tres nodos y dos flechas, y las etiquetas de hasta tres palabras.
