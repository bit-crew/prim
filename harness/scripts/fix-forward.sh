#!/bin/sh
# fix-forward.sh - the fix-forward loop: delegate, gate, feed the failures
# back, repeat.
#
# Usage:
#   fix-forward.sh --class <class> --tools <verbs> -p <prompt.md>
#                  [--max-retries N]
#
# The loop has two pressures. The forward pressure is the child that writes
# the code (harness/scripts/delegate.sh). The back pressure is the
# deterministic gate (`prim check --strict --json`). The receipt of a failed
# gate is the input of the next attempt: the child never guesses why it
# failed, the gate says it.
#
# The gate runs in the worktree of the child, never in the tree of the parent.
# A gate run over an untouched tree proves nothing, and the parent reviews
# the diff of the worktree of the child.
#
# Every attempt runs in its own worktree, created by delegate.sh from HEAD.
# The next attempt therefore starts from the code of the repository, plus the
# receipt of the gate and the state the previous attempt produced. The
# worktrees are left in place: they belong to the children, and the last one
# stays dirty for inspection.
#
# The receipt is written to /tmp/gate-receipt.json, the path the protocol
# names. The prompts of the loop live in a temporary directory, printed at the
# end.
#
# Exit codes:
#   0  the gate passed
#   1  the retries ran out and the gate still fails
#   2  usage error
#   3  precondition not met

set -eu

EXIT_OK=0
EXIT_GATE=1
EXIT_USAGE=2
EXIT_PRECONDITION=3

# How many lines of the state of the previous attempt go into the prompt of
# the next one. The full state is always written to a file and its path is
# given to the child, so nothing is lost when the diff is long.
STATE_LINES=400

PROG="$(basename "$0")"

err() {
    printf '%s: %s\n' "$PROG" "$1" >&2
}

usage() {
    cat <<'EOF'
Usage: fix-forward.sh --class <class> --tools <verbs> -p <prompt.md> [--max-retries N]

  --class CLASS     class of difficulty declared in harness/manifest.toml
                    (low, code, high)
  --tools VERBS     canonical verbs, comma separated: read, write, edit,
                    glob, find, grep, bash
  -p PROMPT         prompt of the first attempt (must exist and be readable)
  --max-retries N   attempts after the first one (default: 3)
  -h, --help        this text

The gate is `prim check --strict --json`, run in the worktree of the child.
The receipt of a failed gate is written to /tmp/gate-receipt.json and handed
to the next attempt.

Exit 0 means the gate passed. Exit 1 means the retries ran out: the last
worktree is left dirty for inspection.
EOF
}

# The value the delegate script prints for a key: "output: <path>".
delegate_value() {
    sed -n "s/^$2: //p" "$1" | head -n 1
}

# One field of the receipt of the gate: "verdict": "fail",
receipt_field() {
    sed -n "s/^\"$2\": \"\(.*\)\"\(,\)\?$/\1/p" "$1" | head -n 1
}

# The state the previous attempt produced: the diff against HEAD plus the
# files it created. The next attempt starts from HEAD, so without this the
# child would rebuild the task from scratch with a receipt that talks about
# code it cannot see.
worktree_state() {
    state_wt="$1"
    if ! git -C "$state_wt" diff HEAD 2>/dev/null; then
        err "could not read the diff of ${state_wt}"
    fi
    git -C "$state_wt" ls-files --others --exclude-standard 2>/dev/null |
        while IFS= read -r state_file; do
            [ -n "$state_file" ] || continue
            printf -- '--- new file: %s\n' "$state_file"
            cat -- "${state_wt}/${state_file}"
        done || true
}

class=""
tools_arg=""
prompt=""
max_retries=3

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
        --prompt=*)
            prompt="${1#--prompt=}"
            ;;
        -p*)
            prompt="${1#-p}"
            ;;
        --max-retries)
            if [ "$#" -lt 2 ]; then
                err "--max-retries needs a number"
                usage
                exit "$EXIT_USAGE"
            fi
            max_retries="$2"
            shift
            ;;
        --max-retries=*)
            max_retries="${1#--max-retries=}"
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

if [ -z "$tools_arg" ]; then
    err "missing --tools"
    usage
    exit "$EXIT_USAGE"
fi

if [ -z "$prompt" ]; then
    err "missing prompt file"
    usage
    exit "$EXIT_USAGE"
fi

case "$max_retries" in
    ''|*[!0-9]*)
        err "--max-retries must be a number: ${max_retries}"
        usage
        exit "$EXIT_USAGE"
        ;;
esac

script_dir="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH='' cd -- "${script_dir}/../.." && pwd)"
delegate_script="${repo_root}/harness/scripts/delegate.sh"

if [ ! -f "$delegate_script" ]; then
    err "delegate script not found: ${delegate_script}"
    exit "$EXIT_PRECONDITION"
fi

if [ ! -e "$prompt" ] || [ ! -r "$prompt" ]; then
    err "prompt file not readable: ${prompt}"
    exit "$EXIT_USAGE"
fi

if ! command -v prim >/dev/null 2>&1; then
    err "prim is not in PATH"
    exit "$EXIT_PRECONDITION"
fi

tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/prim-fix-forward-XXXXXX")"
receipt="/tmp/gate-receipt.json"
original_prompt="$prompt"
attempt=0

while :; do
    delegate_out="${tmp_dir}/attempt-${attempt}.delegate.out"
    delegate_err="${tmp_dir}/attempt-${attempt}.delegate.err"
    gate_err="${tmp_dir}/attempt-${attempt}.gate.err"

    delegate_status=0
    "$delegate_script" --class "$class" --tools "$tools_arg" -p "$prompt" \
        >"$delegate_out" 2>"$delegate_err" || delegate_status=$?

    worktree="$(delegate_value "$delegate_out" worktree)"
    child_output="$(delegate_value "$delegate_out" output)"

    if [ -z "$worktree" ] || [ ! -d "$worktree" ]; then
        err "the delegate produced no worktree (exit ${delegate_status})"
        if [ -s "$delegate_err" ]; then
            cat -- "$delegate_err" >&2
        fi
        exit "$EXIT_PRECONDITION"
    fi

    printf 'attempt %s: delegate exit %s\n' "$attempt" "$delegate_status"
    printf 'attempt %s: worktree %s\n' "$attempt" "$worktree"

    if [ "$delegate_status" -ne 0 ]; then
        err "the delegate of the attempt ${attempt} failed (exit ${delegate_status})"
        if [ -s "$delegate_err" ]; then
            cat -- "$delegate_err" >&2
        fi
    fi

    # The gate runs over the code of the child, in its worktree.
    gate_status=0
    (cd "$worktree" && prim check --strict --json) >"$receipt" 2>"$gate_err" || gate_status=$?

    if [ "$gate_status" -eq 2 ]; then
        err "prim check does not understand its own arguments"
        if [ -s "$gate_err" ]; then
            cat -- "$gate_err" >&2
        fi
        exit "$EXIT_PRECONDITION"
    fi

    if ! grep -q '"component": "check"' "$receipt"; then
        err "the gate produced no receipt of the check (is prim up to date?)"
        if [ -s "$gate_err" ]; then
            cat -- "$gate_err" >&2
        fi
        exit "$EXIT_PRECONDITION"
    fi

    verdict="$(receipt_field "$receipt" verdict)"
    detail="$(receipt_field "$receipt" detail)"
    printf 'attempt %s: gate %s\n' "$attempt" "${verdict:-unknown}"
    if [ -n "$detail" ]; then
        printf 'attempt %s: gate detail %s\n' "$attempt" "$detail"
    fi

    if [ "$gate_status" -eq 0 ]; then
        printf 'gate: pass\n'
        printf 'receipt: %s\n' "$receipt"
        printf 'worktree: %s\n' "$worktree"
        if [ -n "$child_output" ]; then
            printf 'output: %s\n' "$child_output"
        fi
        printf 'prompts: %s\n' "$tmp_dir"
        exit "$EXIT_OK"
    fi

    if [ "$attempt" -ge "$max_retries" ]; then
        err "the gate still fails after ${attempt} retries"
        printf 'receipt: %s\n' "$receipt"
        printf 'worktree: %s\n' "$worktree"
        if [ -n "$child_output" ]; then
            printf 'output: %s\n' "$child_output"
        fi
        printf 'prompts: %s\n' "$tmp_dir"
        exit "$EXIT_GATE"
    fi

    # The next attempt starts from the receipt, the original task and the
    # state the previous attempt produced.
    state_file="${tmp_dir}/state-${attempt}.txt"
    worktree_state "$worktree" >"$state_file"

    fix_prompt="${tmp_dir}/fix-${attempt}.md"
    {
        printf 'The previous attempt failed the deterministic gate. Here is the receipt of the failures:\n\n'
        cat -- "$receipt"
        printf '\n\nFix the code so the gate passes.\n'
        printf '\nThe original task:\n\n'
        cat -- "$original_prompt"
        printf '\n\nThe previous attempt produced this state (a diff against HEAD plus the files it created). It is your starting point, and the receipt above describes it.\n\n'
        sed -n "1,${STATE_LINES}p" "$state_file"
        printf '\n'
    } >"$fix_prompt"

    state_total="$(wc -l <"$state_file" | tr -d ' ')"
    if [ "$state_total" -gt "$STATE_LINES" ]; then
        printf 'attempt %s: state truncated at %s lines, the full state is at %s\n' \
            "$attempt" "$STATE_LINES" "$state_file"
    fi

    printf 'attempt %s: next prompt %s\n' "$attempt" "$fix_prompt"
    prompt="$fix_prompt"
    attempt=$((attempt + 1))
done
