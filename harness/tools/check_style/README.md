# check_style

Verifica la **forma** de un texto, no su contenido: conectores, relleno,
modismos, longitud de frases, preámbulos, emojis y longitud total.

## Uso

```sh
check_style < texto.md
check_style --largo < texto.md
```

- Sin errores: salida 0, sin salida.
- Con errores: salida 1, una línea por error en `stderr` con prefijo `error: `.
- Con avisos: salida 0, una línea por aviso en `stderr` con prefijo `aviso: `.
- `--largo` omite el aviso de longitud.

## Build

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
./build.sh
```

Deja los binarios en `bin/check_style-linux-amd64` y `bin/check_style-linux-arm64`
(estáticos, sin dependencias en runtime).

## Listas

`lists.json` va embebido en el binario. Para ampliar el estándar o agregar un
idioma se edita ese archivo: cada idioma trae sus palabras funcionales,
conectores, relleno, modismos y preámbulos, más su límite de conectores.
