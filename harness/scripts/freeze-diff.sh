#!/bin/sh
# freeze-diff.sh - freeze the tree of a change into one file and hash it.
#
# Usage:
#   freeze-diff.sh [--base <ref>] [--out <file>]
#
# The tree is the diff against the base plus the content of the untracked
# files. The review reads that file only: a review of a moving tree is not a
# review, and the sha256 printed here is what the findings cite.
#
# The script writes the output file and nothing else. It never touches the
# repository, the index or the working tree. The default output is a file in
# the temporary directory, outside the repository, so freezing a tree never
# adds a file to the tree that is frozen.
#
# Exit codes:
#   0  ok
#   1  nothing to review (no diff and no untracked file)
#   2  usage error (bad option, not a git repository, bad base)
#   3  no tool to hash the output file
#
# A file name containing a newline is not supported: the list of untracked
# files is read line by line. Such a name is reported and skipped.

set -eu

EXIT_OK=0
EXIT_NOTHING=1
EXIT_USAGE=2
EXIT_TOOL=3

PROG="$(basename "$0")"

err() {
    printf '%s: %s\n' "$PROG" "$1" >&2
}

usage() {
    cat <<'EOF'
Usage: freeze-diff.sh [--base <ref>] [--out <file>]

  --base <ref>   git ref the tree is compared against (default: HEAD)
  --out <file>   file the frozen tree is written to (default: a temporary file)
EOF
}

base="HEAD"
out=""
out_is_set=0

while [ $# -gt 0 ]; do
    case "$1" in
        --base)
            if [ "$#" -lt 2 ]; then
                err "--base needs a ref"
                usage
                exit "$EXIT_USAGE"
            fi
            base="$2"
            shift
            ;;
        --base=*)
            base="${1#--base=}"
            ;;
        --out)
            if [ "$#" -lt 2 ]; then
                err "--out needs a path"
                usage
                exit "$EXIT_USAGE"
            fi
            out="$2"
            out_is_set=1
            shift
            ;;
        --out=*)
            out="${1#--out=}"
            out_is_set=1
            ;;
        -h|--help)
            usage
            exit "$EXIT_OK"
            ;;
        -*)
            err "unknown option: $1"
            usage
            exit "$EXIT_USAGE"
            ;;
        *)
            err "unexpected argument: $1"
            usage
            exit "$EXIT_USAGE"
            ;;
    esac
    shift
done

if [ -z "$base" ]; then
    err "--base cannot be empty"
    usage
    exit "$EXIT_USAGE"
fi

case "$base" in
    -*)
        err "bad base: $base"
        exit "$EXIT_USAGE"
        ;;
esac

if ! git rev-parse --git-dir >/dev/null 2>&1; then
    err "not a git repository"
    exit "$EXIT_USAGE"
fi

if ! git rev-parse --verify --quiet "${base}^{commit}" >/dev/null 2>&1; then
    err "bad base: $base is not a git ref of this repository"
    exit "$EXIT_USAGE"
fi

# The diff: tracked files, working tree against the base.
if git diff --quiet "$base"; then
    has_diff=0
else
    has_diff=1
fi

# The untracked files: everything git does not know about and does not ignore.
untracked="$(git ls-files --others --exclude-standard)"
if [ -n "$untracked" ]; then
    has_untracked=1
else
    has_untracked=0
fi

if [ "$has_diff" -eq 0 ] && [ "$has_untracked" -eq 0 ]; then
    err "nothing to review: no diff against $base and no untracked file"
    exit "$EXIT_NOTHING"
fi

if [ "$out_is_set" -eq 1 ]; then
    if [ -z "$out" ]; then
        err "--out cannot be empty"
        exit "$EXIT_USAGE"
    fi
else
    out="$(mktemp "${TMPDIR:-/tmp}/prim-freeze-XXXXXX.diff")"
fi

{
    printf '# prim freeze-diff\n'
    printf '# base: %s\n' "$base"
    printf '# format: the diff against the base, then the content of the untracked files\n'
    printf '\n=== diff against %s ===\n' "$base"
} >"$out"

if [ "$has_diff" -eq 1 ]; then
    git diff --no-color "$base" >>"$out"
else
    printf '(no tracked changes)\n' >>"$out"
fi

if [ "$has_untracked" -eq 1 ]; then
    printf '\n=== untracked files ===\n' >>"$out"
    printf '%s\n' "$untracked" | while IFS= read -r file; do
        if [ -z "$file" ]; then
            continue
        fi
        if [ ! -e "$file" ] && [ ! -L "$file" ]; then
            printf '\n--- untracked: %s (missing) ---\n' "$file" >>"$out"
            continue
        fi
        printf '\n--- untracked: %s ---\n' "$file" >>"$out"
        if [ -f "$file" ]; then
            cat -- "$file" >>"$out"
        else
            printf '(not a regular file)\n' >>"$out"
        fi
    done
fi

if command -v sha256sum >/dev/null 2>&1; then
    sum_line="$(sha256sum "$out")"
elif command -v shasum >/dev/null 2>&1; then
    sum_line="$(shasum -a 256 "$out")"
else
    err "no sha256 tool: sha256sum and shasum are both absent"
    exit "$EXIT_TOOL"
fi

hash="${sum_line%% *}"
if [ -z "$hash" ]; then
    err "could not hash the output file: $out"
    exit "$EXIT_TOOL"
fi

printf '%s\n' "$out"
printf '%s\n' "$hash"

exit "$EXIT_OK"
