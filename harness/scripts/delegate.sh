#!/bin/sh
# delegate.sh - run a child Pi process for a class of difficulty.
#
# Usage:
#   delegate.sh --class <class> [-p <prompt.md>] [--tools <verb,verb...>]
#               [--dry-run] [--worktree <path>]
#
# There are no roles anymore: the parent picks the class of the task and the
# manifest says which model, thinking level and tools that class routes to.
# The class is the difficulty: `low` goes to a cheap model, `high` to a
# strong one.
#
# The tools are canonical verbs, mapped here to the tools of Pi: read, write,
# edit, glob to find, grep, bash. The class declares them; `--tools` narrows
# them when the caller wants less.
#
# The prompt of the child is the prompt of the parent, as it is: nothing is
# composed in front of it.
#
# The child runs in its own worktree, so its changes never touch the tree of
# the parent. The parent reviews the diff and integrates.
#
# With --dry-run the exact command is printed and nothing runs: no worktree is
# created and no model is called.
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
Usage: delegate.sh --class <class> -p <prompt.md> [--tools <verb,verb...>] [--dry-run] [--worktree <path>]

  --class CLASS     class of difficulty declared in harness/manifest.toml
                    (low, code, high)
  --tools VERBS     canonical verbs, comma separated: read, write, edit,
                    glob, find, grep, bash. Default: the ones the class
                    declares.
  -p PROMPT         prompt handed to the child (must exist and be readable)
  --dry-run         print the exact command and run nothing
  --worktree PATH   worktree path (default: a temporary directory)
EOF
}

# The model, the thinking level and the tools of a class, as read from the
# manifest.
#
# The manifest declares one [[classes]] block per class, with id, model,
# thinking_level and tools. The block is read whole and matched by id, so the
# order of the keys inside the block does not matter. The three values come
# back separated by a tab.
class_route() {
    awk -v want="$1" '
        function clean(value) {
            sub(/^[ \t]*/, "", value)
            sub(/[ \t]*$/, "", value)
            sub(/^"/, "", value)
            sub(/"$/, "", value)
            return value
        }
        function value_of(line, key, rest) {
            if (index(line, key) != 1) return ""
            rest = substr(line, length(key) + 1)
            if (rest !~ /^[ \t]*=/) return ""
            rest = substr(rest, index(rest, "=") + 1)
            return clean(rest)
        }
        function flush_block() {
            if (id == want && model != "") {
                printf "%s\t%s\t%s\n", model, thinking, tools
                found = 1
                exit
            }
            id = ""
            model = ""
            thinking = ""
            tools = ""
        }
        /^\[\[classes\]\]/ {
            flush_block()
            inblock = 1
            next
        }
        /^\[/ {
            flush_block()
            inblock = 0
            next
        }
        inblock {
            line = $0
            sub(/^[ \t]*/, "", line)
            if (line ~ /^#/) next
            if (value_of(line, "id") != "") id = value_of(line, "id")
            else if (value_of(line, "model") != "") model = value_of(line, "model")
            else if (value_of(line, "thinking_level") != "") thinking = value_of(line, "thinking_level")
            else if (value_of(line, "thinking") != "") thinking = value_of(line, "thinking")
            else if (value_of(line, "tools") != "") tools = value_of(line, "tools")
        }
        END {
            if (!found) flush_block()
        }
    ' "$2"
}

# The canonical verbs, mapped to the tools of Pi.
#
# The mapping is here: it is six entries and it keeps the tree flat. An
# unknown verb is an error.
map_tools() {
    printf '%s' "$1" | awk '
        function trim(value) {
            sub(/^[ \t]*/, "", value)
            sub(/[ \t]*$/, "", value)
            return value
        }
        {
            for (i = 1; i <= NF; i++) {
                verb = trim($i)
                if (verb == "") continue
                if (verb == "read") tool = "read"
                else if (verb == "write") tool = "write"
                else if (verb == "edit") tool = "edit"
                else if (verb == "glob" || verb == "find") tool = "find"
                else if (verb == "grep") tool = "grep"
                else if (verb == "bash") tool = "bash"
                else {
                    printf "unsupported canonical tool: %s\n", verb
                    bad = 1
                    exit 1
                }
                list = (list == "") ? tool : list "," tool
            }
        }
        END {
            if (bad) exit 1
            if (list != "") print list
        }
    ' FS=,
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

class=""
tools_arg=""
prompt=""
dry_run=0
worktree=""

while [ $# -gt 0 ]; do
    case "$1" in
        --class)
            if [ "$#" -lt 2 ]; then
                err "--class needs a class"
                usage
                exit "$EXIT_USAGE"
            fi
            class="$2"
            shift
            ;;
        --class=*)
            class="${1#--class=}"
            ;;
        --tools)
            if [ "$#" -lt 2 ]; then
                err "--tools needs the canonical verbs"
                usage
                exit "$EXIT_USAGE"
            fi
            tools_arg="$2"
            shift
            ;;
        --tools=*)
            tools_arg="${1#--tools=}"
            ;;
        -p|--prompt)
            if [ "$#" -lt 2 ]; then
                err "-p needs a prompt file"
                usage
                exit "$EXIT_USAGE"
            fi
            prompt="$2"
            shift
            ;;
        -p*|--prompt=*)
            prompt="${1#*=}"
            ;;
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
        *)
            err "unexpected argument: $1"
            usage
            exit "$EXIT_USAGE"
            ;;
    esac
    shift
done

if [ -z "$class" ]; then
    err "missing --class"
    usage
    exit "$EXIT_USAGE"
fi

if [ -z "$prompt" ]; then
    err "missing prompt file"
    usage
    exit "$EXIT_USAGE"
fi

script_dir="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH='' cd -- "${script_dir}/../.." && pwd)"
manifest="${repo_root}/harness/manifest.toml"

if [ ! -f "$manifest" ]; then
    err "manifest not found: ${manifest}"
    exit "$EXIT_PRECONDITION"
fi

if [ ! -e "$prompt" ] || [ ! -r "$prompt" ]; then
    err "prompt file not readable: ${prompt}"
    exit "$EXIT_USAGE"
fi

if ! tools="$(map_tools "$tools_arg")"; then
    err "the canonical tools are not valid"
    exit "$EXIT_USAGE"
fi

route="$(class_route "$class" "$manifest")"

if [ -z "$route" ]; then
    err "class not found in the manifest: ${class} (expected ${manifest})"
    exit "$EXIT_USAGE"
fi

model="${route%%	*}"
route_rest="${route#*	}"
thinking="${route_rest%%	*}"
class_tools="${route_rest#*	}"

if [ -z "$model" ]; then
    err "the class declares no model: ${class}"
    exit "$EXIT_PRECONDITION"
fi

# The class is the declaration: the caller only restricts.
if [ -z "$tools_arg" ]; then
    tools_arg="$class_tools"
    if ! tools="$(map_tools "$tools_arg")"; then
        err "the canonical tools of the class are not valid: ${class}"
        exit "$EXIT_USAGE"
    fi
fi

if [ -z "$tools" ]; then
    err "the canonical tools are empty"
    exit "$EXIT_USAGE"
fi

# The coding standard travels with the prompt.
#
# The child runs in a worktree: it reads the AGENTS.md of the repo, but the
# standard is a skill and a skill is loaded when the task asks for it. So the
# parent says it in the prompt: the child then loads it, and the child that
# does not write code does not pay for it.
standard_note=""
if [ "$tools" != "${tools#*write*}" ] || [ "$tools" != "${tools#*edit*}" ]; then
    standard_note="Before you write or change code, load the skill \`estandar-codigo\`: it is the coding standard of this repo (the stack in references/tech.md, the conventions in references/code-conventions.md).

"
fi

if [ "$dry_run" -eq 0 ]; then
    if ! command -v pi >/dev/null 2>&1; then
        err "pi is not in PATH"
        exit "$EXIT_PRECONDITION"
    fi
fi

prompt_dir="$(CDPATH='' cd -- "$(dirname -- "$prompt")" && pwd)"
prompt_abs="${prompt_dir}/$(basename -- "$prompt")"

# The prompt the child reads: the parent's prompt, with the standard note in
# front when the child can write code.
child_prompt="$prompt_abs"
if [ -n "$standard_note" ]; then
    composed="$(mktemp "${TMPDIR:-/tmp}/prim-delegate-prompt-XXXXXX.md")"
    {
        printf '%s' "$standard_note"
        cat -- "$prompt_abs"
    } >"$composed"
    child_prompt="$composed"
    trap 'rm -f "$composed"' EXIT
fi

if [ "$dry_run" -eq 0 ]; then
    if [ -z "$worktree" ]; then
        tmp_root="$(mktemp -d "${TMPDIR:-/tmp}/prim-delegate-XXXXXX")"
        worktree="${tmp_root}/worktree"
    else
        tmp_root="$(dirname -- "$worktree")"
    fi
fi

set -- --model "$model"
if [ -n "$thinking" ]; then
    set -- "$@" --thinking "$thinking"
fi
set -- "$@" --tools "$tools" -p "@${child_prompt}"

if [ "$dry_run" -eq 1 ]; then
    print_cmd pi "$@"
    printf 'prompt: %s\n' "$child_prompt"
    cat -- "$child_prompt"
    exit "$EXIT_OK"
fi

if ! git -C "$repo_root" worktree add --detach "$worktree" HEAD >/dev/null; then
    err "could not create the worktree: ${worktree}"
    exit "$EXIT_PRECONDITION"
fi

output="${tmp_root}/pi-${class}.out"

status=0
(cd "$worktree" && pi "$@") >"$output" 2>&1 || status=$?

printf 'output: %s\n' "$output"
printf 'worktree: %s\n' "$worktree"
printf 'prompt: %s\n' "$child_prompt"

exit "$status"
