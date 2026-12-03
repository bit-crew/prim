---
name: charts
description: "Crea graficos de datos en HTML nativo, sin librerias, con los colores del theme. Usar cuando hay que mostrar numeros, comparar valores o medir avance."
tags: [charts, html]
allowed-tools: [Read, Write, Edit, Bash, Glob, Grep]
---

# Gráficos

Un gráfico es HTML nativo: barras con `div`, sin Chart.js, sin scripts, sin
canvas. Los colores salen del theme y la página cambia con el modo del sistema.

## Procedimiento

1. Escribí los datos en un CSV de dos columnas: `etiqueta,valor` por línea.
   La primera línea puede ser el encabezado.
2. `visual chart datos.csv --title "Titulo" -o grafico.html`
3. Commiteá el CSV y el HTML. El CSV es la fuente; el HTML se regenera.

## Reglas

- Sin librerías, sin scripts, sin canvas.
- Los colores salen del theme: no los escribas en el HTML.
- Los valores con unidad van en la etiqueta (`40 ms`, `12 pct`).

## Herramientas

- `visual` — dibuja (`visual chart`) y revisa (`visual check`). Lo instala el
  harness.

## Ejemplo

```csv
buenos aires,40
cordoba,25
rosario,12
```

Sale una página con una barra por fila, en el theme, que se ve igual en claro
y en oscuro.
