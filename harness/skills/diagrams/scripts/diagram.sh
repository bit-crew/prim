#!/bin/sh
# Dibuja un diagrama D2 y revisa el SVG que sale.
#
#   diagram.sh <archivo.d2> [args de visual render]
#
# El SVG se escribe al lado del .d2, con el mismo nombre.

set -eu

if [ $# -lt 1 ]; then
    echo "uso: diagram.sh <archivo.d2>" >&2
    exit 2
fi

input="$1"
shift

if [ ! -f "$input" ]; then
    echo "no existe: $input" >&2
    exit 2
fi

output="${input%.d2}.svg"

visual render "$input" -o "$output" "$@"
visual check "$output"
