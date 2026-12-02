#!/bin/sh
# Compila check_style para los targets musl y deja los binarios en bin/.
#
# Requiere los targets de rust installed:
#   rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl

set -eu
cd "$(dirname "$0")"

TARGETS="x86_64-unknown-linux-musl aarch64-unknown-linux-musl"

if ! command -v rustup >/dev/null 2>&1; then
    echo "falta rustup: los targets musl se agregan con rustup target add" >&2
    exit 1
fi

for target in $TARGETS; do
    if ! rustup target list --installed | grep -qx "$target"; then
        echo "falta el target $target: rustup target add $target" >&2
        exit 1
    fi
done

for target in $TARGETS; do
    cargo build --release --target "$target"
done

mkdir -p bin
cp target/x86_64-unknown-linux-musl/release/check_style bin/check_style-linux-amd64
cp target/aarch64-unknown-linux-musl/release/check_style bin/check_style-linux-arm64

echo "binarios en $(pwd)/bin"
