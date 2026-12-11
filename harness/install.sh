#!/bin/sh
# install.sh - bootstrap for the Harness component (agent: runtime + config).
#
# Downloads the prebuilt `harness-install` binary from the "latest" release of
# bit-crew/prim, verifies its sha256, and runs the installer.
#
# The installer installs the agent runtime (Pi, gentle-ai), the tools the
# skills need (D2 and the binaries of the agents' roles), the skills into
# ~/.agents/skills, the instructions into AGENTS.md, the theme with its fonts,
# Engram local and the skill-registry refresh.
#
# The tools are not downloaded here: the installer reads the manifest and
# fetches the ones each agent needs, verified.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bit-crew/prim/main/harness/install.sh | sh
#
# Install only the skills (no agent runtime):
#   curl -fsSL .../harness/install.sh | sh -s -- --skills-only
#
# Install only Engram (memory), with Pi as the runtime (no gentle-ai, no
# gentle-pi, no skills, no theme):
#   curl -fsSL .../harness/install.sh | sh -s -- --memory-only
#
# Install for a given agent (the default is every agent in the manifest):
#   curl -fsSL .../harness/install.sh | sh -s -- --agents pi
#
# Update external skills:
#   curl -fsSL .../harness/install.sh | sh -s -- update

set -eu

REPO="bit-crew/prim"
RELEASE_TAG="latest"
BASE_URL="https://github.com/${REPO}/releases/download/${RELEASE_TAG}"

log() { printf '\033[1;32m[harness]\033[0m %s\n' "$1"; }
err() { printf '\033[1;31m[harness]\033[0m %s\n' "$1" >&2; }

asset_suffix() {
    _os="$(uname -s)"
    _arch="$(uname -m)"
    case "$_os" in
        Linux) ;;
        *) err "SO no soportado todavia: $_os (por ahora solo Linux)."; return 1 ;;
    esac
    case "$_arch" in
        x86_64|amd64)  echo "x86_64-linux" ;;
        aarch64|arm64) echo "aarch64-linux" ;;
        *) err "Arquitectura no soportada: $_arch (soportadas: x86_64, aarch64)."; return 1 ;;
    esac
}

command -v curl >/dev/null 2>&1 || { err "'curl' no esta instalado."; exit 1; }

suffix="$(asset_suffix)" || exit 1

# download <asset> <dest>: baja el asset y verifica su checksum.
download() {
    asset="$1"
    dest="$2"
    url="${BASE_URL}/${asset}"
    sum_url="${url}.sha256"

    log "Descargando ${asset}..."
    curl -4 -fsSL -o "$dest" "$url" || { err "no se pudo descargar ${asset}."; return 1; }

    if curl -4 -fsSL -o "${dest}.sum" "$sum_url" 2>/dev/null; then
        expected="$(awk '{print $1}' "${dest}.sum")"
        if command -v sha256sum >/dev/null 2>&1; then
            actual="$(sha256sum "$dest" | awk '{print $1}')"
        elif command -v shasum >/dev/null 2>&1; then
            actual="$(shasum -a 256 "$dest" | awk '{print $1}')"
        else
            actual=""
        fi
        if [ -n "$actual" ] && [ "$actual" != "$expected" ]; then
            err "checksum de ${asset} no coincide. Abortando."
            return 1
        fi
        [ -n "$actual" ] && log "Checksum verificado."
    else
        err "no se pudo descargar el .sha256 de ${asset} (continuo sin verificar)."
    fi
    rm -f "${dest}.sum"
    return 0
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

download "harness-install-${suffix}" "${tmp}/harness-install" || exit 1
chmod +x "${tmp}/harness-install"

log "Ejecutando harness-install ${*}..."
"${tmp}/harness-install" "$@"
log "Listo."
