#!/bin/sh
# delegate.sh - run a role contract as a child Pi process.
#
# Usage:
#   delegate.sh <role> <prompt-file> [--dry-run] [--worktree <path>]
#
# The role contract (harness/roles/<role>.md) holds the model, the thinking
# level and the tools. The tools are canonical verbs, mapped here to the tools
# of Pi: read, write, edit, glob to find, grep, bash.
#
# The body of the contract IS the role: what it reads, what it does not do
# and what it returns. The child only receives a prompt file, so the body is
# composed in front of the prompt of the parent: the role first, the request
# after, separated by a blank line.
#
# The child runs in its own worktree, so its changes never touch the tree of
# the parent. The parent reviews the diff and integrates.
#
# With --dry-run the exact command is printed and nothing runs: no worktree is
# created and no model is called. The composed prompt is printed too, and the
# temporary file that holds it is removed when the script exits.
#
# Exit codes:
#   0  ok
#   2  usage error
#   3  precondition not met

set -eu

EXIT_OK=0
EXIT_USAGE=2
EXIT_PRECONDITION=3

PROG="$(basename "$0")"

err() {
    printf '%s: %s\n' "$PROG" "$1" >&2
}

usage() {
    cat <<'EOF'
Usage: delegate.sh <role> <prompt-file> [--dry-run] [--worktree <path>]

  <role>            role contract in harness/roles/<role>.md
  <prompt-file>     prompt handed to the child (must exist and be readable)
  --dry-run         print the exact command and run nothing
  --worktree PATH   worktree path (default: a temporary directory)
EOF
}

# The value of a key of the frontmatter.
fm_get() {
    awk -v key="$2" '
        NR == 1 && $0 ~ /^---[ \t]*$/ { fm = 1; next }
        fm && $0 ~ /^---[ \t]*$/ { exit }
        fm {
            line = $0
            sub(/^[ \t]+/, "", line)
            if (index(line, key ":") == 1) {
                value = substr(line, length(key) + 2)
                gsub(/^[ \t]+|[ \t]+$/, "", value)
                gsub(/^"|"$/, "", value)
                print value
                exit
            }
        }
    ' "$1"
}

# The body of the contract: the file without its frontmatter.
#
# The frontmatter is the first `---` line and everything up to the second one:
# it carries the routing of the role (name, model, thinking, tools), not the
# role itself. The body IS the role, so it is what the child reads.
contract_body() {
    awk '
        NR == 1 && $0 ~ /^---[ \t]*$/ { fm = 1; next }
        fm && $0 ~ /^---[ \t]*$/ { fm = 0; next }
        fm { next }
        { print }
    ' "$1"
}

# The tools of the contract, as the comma-separated list of Pi tools.
#
# The contract carries Pi tool names (read, write, edit, find, grep, bash):
# the canonical verbs of the manifest map to them, and `harness/roles/tools.toml`
# holds that mapping. An unknown name is an error.
pi_tools() {
    awk '
        function trim(value) {
            gsub(/^[ \t]+|[ \t]+$/, "", value)
            return value
        }
        NR == 1 && $0 ~ /^---[ \t]*$/ { fm = 1; next }
        fm && $0 ~ /^---[ \t]*$/ { exit }
        fm {
            line = $0
            sub(/^[ \t]+/, "", line)
            if (!started && index(line, "tools:") == 1) {
                started = 1
                rest = trim(substr(line, length("tools:") + 1))
                gsub(/^\[|\]$/, "", rest)
                n = split(rest, parts, ",")
                for (i = 1; i <= n; i++) {
                    verb = trim(parts[i])
                    gsub(/^"|"$/, "", verb)
                    if (verb != "") verbs[++count] = verb
                }
                next
            }
            if (started) {
                if (line ~ /^-[ \t]*/) {
                    verb = trim(line)
                    sub(/^-[ \t]*/, "", verb)
                    gsub(/^"|"$/, "", verb)
                    verbs[++count] = verb
                    next
                }
                exit
            }
        }
        END {
            list = ""
            for (i = 1; i <= count; i++) {
                if (verbs[i] == "read") tool = "read"
                else if (verbs[i] == "write") tool = "write"
                else if (verbs[i] == "edit") tool = "edit"
                else if (verbs[i] == "find") tool = "find"
                else if (verbs[i] == "grep") tool = "grep"
                else if (verbs[i] == "bash") tool = "bash"
                else {
                    printf "unsupported Pi tool: %s\n", verbs[i]
                    exit 1
                }
                list = (list == "") ? tool : list "," tool
            }
            print list
        }
    ' "$1"
}

# The command, printed with every argument that needs it quoted.
print_cmd() {
    printf '%s' "$1"
    shift
    for arg in "$@"; do
        if printf '%s' "$arg" | grep -q '^[A-Za-z0-9_@/.=+,-]*$'; then
            printf ' %s' "$arg"
        else
            printf " '%s'" "$(printf '%s' "$arg" | sed "s/'/'\\\\''/g")"
        fi
    done
    printf '\n'
}

role=""
prompt=""
dry_run=0
worktree=""

while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run)
            dry_run=1
            ;;
        --worktree)
            if [ "$#" -lt 2 ]; then
                err "--worktree needs a path"
                usage
                exit "$EXIT_USAGE"
            fi
            worktree="$2"
            shift
            ;;
        --worktree=*)
            worktree="${1#--worktree=}"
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
            if [ -z "$role" ]; then
                role="$1"
            elif [ -z "$prompt" ]; then
                prompt="$1"
            else
                err "too many arguments"
                usage
                exit "$EXIT_USAGE"
            fi
            ;;
    esac
    shift
done

if [ -z "$role" ] || [ -z "$prompt" ]; then
    err "missing role or prompt file"
    usage
    exit "$EXIT_USAGE"
fi

script_dir="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH='' cd -- "${script_dir}/../.." && pwd)"
contract="${repo_root}/harness/roles/${role}.md"

if [ ! -f "$contract" ]; then
    err "role not found: ${role} (expected ${contract})"
    exit "$EXIT_USAGE"
fi

if [ ! -e "$prompt" ] || [ ! -r "$prompt" ]; then
    err "prompt file not readable: ${prompt}"
    exit "$EXIT_USAGE"
fi

if ! command -v pi >/dev/null 2>&1; then
    err "pi is not in PATH"
    exit "$EXIT_PRECONDITION"
fi

model="$(fm_get "$contract" model)"
thinking="$(fm_get "$contract" thinking)"

if [ -z "$model" ]; then
    err "the role contract declares no model: ${contract}"
    exit "$EXIT_PRECONDITION"
fi

if ! tools="$(pi_tools "$contract")"; then
    err "${tools}"
    exit "$EXIT_PRECONDITION"
fi

if [ -z "$tools" ]; then
    err "the role contract declares no tools: ${contract}"
    exit "$EXIT_PRECONDITION"
fi

prompt_dir="$(CDPATH='' cd -- "$(dirname -- "$prompt")" && pwd)"
prompt_abs="${prompt_dir}/$(basename -- "$prompt")"

# The prompt of the child is the body of the contract and then the prompt of
# the parent, separated by a blank line. The body comes first: the contract
# defines the role, and the parent does not overwrite it.
body="$(contract_body "$contract")"

if [ "$dry_run" -eq 1 ]; then
    # The dry run leaves nothing behind: the composed prompt is a temporary
    # file that is removed when the script exits.
    composed_prompt="$(mktemp "${TMPDIR:-/tmp}/prim-delegate-prompt-XXXXXX")"
    trap 'rm -f -- "$composed_prompt"' EXIT INT TERM
else
    if [ -z "$worktree" ]; then
        tmp_root="$(mktemp -d "${TMPDIR:-/tmp}/prim-delegate-XXXXXX")"
        worktree="${tmp_root}/worktree"
    else
        tmp_root="$(dirname -- "$worktree")"
    fi
    composed_prompt="${tmp_root}/prompt-${role}.md"
fi

if ! {
    printf '%s\n\n' "$body"
    cat -- "$prompt_abs"
} >"$composed_prompt"; then
    err "could not write the composed prompt: ${composed_prompt}"
    exit "$EXIT_PRECONDITION"
fi

set -- --model "$model"
if [ -n "$thinking" ]; then
    set -- "$@" --thinking "$thinking"
fi
set -- "$@" --tools "$tools" -p "@${composed_prompt}"

if [ "$dry_run" -eq 1 ]; then
    print_cmd pi "$@"
    printf 'composed prompt: %s\n' "$composed_prompt"
    cat -- "$composed_prompt"
    exit "$EXIT_OK"
fi

if ! git -C "$repo_root" worktree add --detach "$worktree" HEAD >/dev/null; then
    err "could not create the worktree: ${worktree}"
    exit "$EXIT_PRECONDITION"
fi

output="${tmp_root}/pi-${role}.out"

status=0
(cd "$worktree" && pi "$@") >"$output" 2>&1 || status=$?

printf 'output: %s\n' "$output"
printf 'worktree: %s\n' "$worktree"
printf 'prompt: %s\n' "$composed_prompt"

exit "$status"
