# check_skill

Verifica el **formato** de las skills del harness: frontmatter válido, claves
del estándar, `name` igual a la carpeta, descripción presente, solo las
carpetas permitidas y sin symlinks.

## Uso

```sh
check_skill harness/skills
check_skill harness/skills/logging
```

- Sin errores: salida 0, sin salida.
- Con errores: salida 1, una línea por error en `stderr` con prefijo `error: `.
- Con avisos: salida 0, una línea por aviso en `stderr` con prefijo `aviso: `.

El estándar completo está en `harness/skills/README.md`.
