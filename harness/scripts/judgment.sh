#!/bin/sh
# judgment.sh - run two blind judges over one frozen change.
#
# Usage:
#   judgment.sh [--base <ref>] [--request <file>] [--out <dir>] [--dry-run]
#
# The scope is frozen once, with harness/scripts/freeze-diff.sh. Both judges
# read that same frozen file, each one on its own, and neither sees the report
# of the other. The agreement between the two is the corroboration.
#
# Each judge runs in its own worktree, through harness/scripts/delegate.sh, so
# neither touches the tree of the parent. The worktrees are left in place: they
# belong to the children and the parent reviews them.
#
# The script launches the judges and waits for both. It does not merge the
# findings and it does not fix anything: that is the parent's job.
#
# With --dry-run the plan is printed and nothing runs: no worktree is created
# and no model is called.
#
# The two judges are two classes of the manifest, not two roles: the manifest
# says which model each class takes, and delegate.sh resolves it. The two
# classes must land on two different models, otherwise the second judge is
# not a second opinion.
#
# Exit codes:
#   0  both judges produced a report
#   1  a judge failed or produced no report
#   2  usage error (bad option, bad base, unreadable request)
#   3  precondition not met (a class does not resolve, or both resolve to the
#      same model)

set -eu

EXIT_OK=0
EXIT_JUDGE=1
EXIT_USAGE=2
EXIT_PRECONDITION=3

PROG="$(basename "$0")"

# The class of each judge.
JUDGE_A_CLASS="high"
JUDGE_B_CLASS="code"

# The tools of a judge: it reads the frozen tree and writes the report.
JUDGE_TOOLS="read,glob,grep,bash"

err() {
    printf '%s: %s\n' "$PROG" "$1" >&2
}

usage() {
    cat <<'EOF'
Usage: judgment.sh [--base <ref>] [--request <file>] [--out <dir>] [--dry-run]

  --base <ref>     git ref the change is compared against (default: HEAD)
  --request <file> request the judges read next to the frozen tree
  --out <dir>      directory for the frozen tree, the prompt and the reports
                   (default: a temporary directory outside the repository)
  --dry-run        print what would run and run nothing
EOF
}

# The value the delegate script prints for a key: "output: <path>".
delegate_value() {
    sed -n "s/^$2: //p" "$1" | head -n 1
}

base="HEAD"
request_file=""
out=""
out_is_set=0
dry_run=0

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
        --request)
            if [ "$#" -lt 2 ]; then
                err "--request needs a path"
                usage
                exit "$EXIT_USAGE"
            fi
            request_file="$2"
            shift
            ;;
        --request=*)
            request_file="${1#--request=}"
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
        --dry-run)
            dry_run=1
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

if [ -n "$request_file" ] && [ ! -r "$request_file" ]; then
    err "request not readable: ${request_file}"
    exit "$EXIT_USAGE"
fi

script_dir="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH='' cd -- "${script_dir}/../.." && pwd)"
freeze_script="${repo_root}/harness/scripts/freeze-diff.sh"
delegate_script="${repo_root}/harness/scripts/delegate.sh"

if [ ! -f "$freeze_script" ]; then
    err "freeze script not found: ${freeze_script}"
    exit "$EXIT_PRECONDITION"
fi

if [ ! -f "$delegate_script" ]; then
    err "delegate script not found: ${delegate_script}"
    exit "$EXIT_PRECONDITION"
fi

# The output directory holds the frozen tree, the prompt and the reports.
if [ "$out_is_set" -eq 1 ]; then
    if [ -z "$out" ]; then
        err "--out cannot be empty"
        exit "$EXIT_USAGE"
    fi
    if ! mkdir -p "$out"; then
        err "could not create the output directory: ${out}"
        exit "$EXIT_USAGE"
    fi
    out_dir="$(CDPATH='' cd -- "$out" && pwd)"
else
    out_dir="$(mktemp -d "${TMPDIR:-/tmp}/prim-judgment-XXXXXX")"
fi

frozen_file="${out_dir}/frozen.diff"
prompt_file="${out_dir}/judge-prompt.md"

# 1. Freeze the scope. The judges read this file and only this file.
frozen_out=""
if frozen_out="$("$freeze_script" --base "$base" --out "$frozen_file")"; then
    frozen_status=0
else
    frozen_status=$?
fi
if [ "$frozen_status" -ne 0 ]; then
    err "could not freeze the change (base: ${base})"
    exit "$frozen_status"
fi

frozen_hash="$(printf '%s\n' "$frozen_out" | tail -n 1)"
if [ -z "$frozen_hash" ]; then
    err "the freeze script printed no hash"
    exit "$EXIT_PRECONDITION"
fi

# 2. One prompt for both judges: the frozen tree, its hash and the request.
# Both judges read the SAME prompt, so the criteria are the same: the
# difference between them is the model, not the question.
{
    printf '# Judgment\n\n'
    printf 'You are the judge of one frozen change.\n\n'
    printf '## The frozen change\n\n'
    printf 'Frozen tree: %s\n' "$frozen_file"
    printf 'Frozen sha256: %s\n' "$frozen_hash"
    printf '\n'
    printf 'Read that file only, and cite the sha256 above in the report.\n\n'
    printf '## The request\n\n'
    if [ -n "$request_file" ]; then
        cat -- "$request_file"
    else
        printf 'No request was given. Judge the frozen change as it is.\n'
    fi
} >"$prompt_file"

# The model of a class, as delegate.sh resolves it.
#
# The delegate script is the one that reads the manifest, so the route is
# resolved there and not parsed a second time here.
class_model() {
    rendered="$("$delegate_script" --class "$1" --tools "$JUDGE_TOOLS" -p "$prompt_file" --dry-run)" || return 1
    printf '%s\n' "$rendered" | sed -n '1s/^pi --model \([^ ]*\).*/\1/p'
}

model_a="$(class_model "$JUDGE_A_CLASS")" || model_a=""
model_b="$(class_model "$JUDGE_B_CLASS")" || model_b=""

if [ -z "$model_a" ] || [ -z "$model_b" ]; then
    err "a judge class does not resolve to a model: ${JUDGE_A_CLASS}, ${JUDGE_B_CLASS}"
    exit "$EXIT_PRECONDITION"
fi

# The two judges are the same judgment, run by two different minds. If both
# classes take the same model, the second judge is the first one again.
if [ "$model_a" = "$model_b" ]; then
    err "both judges resolve to the same model (${model_a}); the judgment would not be independent"
    exit "$EXIT_PRECONDITION"
fi

if [ "$dry_run" -eq 1 ]; then
    printf 'judgment: base %s\n' "$base"
    printf 'judgment: frozen tree %s\n' "$frozen_file"
    printf 'judgment: sha256 %s\n' "$frozen_hash"
    printf 'judgment: prompt %s\n' "$prompt_file"
    for judge in "judge-a:${JUDGE_A_CLASS}" "judge-b:${JUDGE_B_CLASS}"; do
        name="${judge%%:*}"
        class="${judge#*:}"
        printf 'judgment: %s (class %s)\n' "$name" "$class"
        cmd=""
        if cmd="$("$delegate_script" --class "$class" --tools "$JUDGE_TOOLS" -p "$prompt_file" --dry-run 2>&1)"; then
            printf '%s\n' "$cmd"
        else
            err "could not render the command of ${name}: ${cmd}"
            exit "$EXIT_PRECONDITION"
        fi
    done
    printf 'judgment: dry run, nothing was launched and no worktree was created\n'
    exit "$EXIT_OK"
fi

# 3. Both judges, in parallel, over the same frozen file.
  "$delegate_script" --class "$JUDGE_A_CLASS" --tools "$JUDGE_TOOLS" -p "$prompt_file" \
    >"${out_dir}/judge-a.delegate.out" 2>"${out_dir}/judge-a.delegate.err" &
pid_a=$!
  "$delegate_script" --class "$JUDGE_B_CLASS" --tools "$JUDGE_TOOLS" -p "$prompt_file" \
    >"${out_dir}/judge-b.delegate.out" 2>"${out_dir}/judge-b.delegate.err" &
pid_b=$!

# 4. Wait for both. A partial judgment is not a judgment.
status_a=0
status_b=0
wait "$pid_a" || status_a=$?
wait "$pid_b" || status_b=$?

report_a="$(delegate_value "${out_dir}/judge-a.delegate.out" output)"
report_b="$(delegate_value "${out_dir}/judge-b.delegate.out" output)"
worktree_a="$(delegate_value "${out_dir}/judge-a.delegate.out" worktree)"
worktree_b="$(delegate_value "${out_dir}/judge-b.delegate.out" worktree)"

failed=0
if [ "$status_a" -ne 0 ]; then
    err "judge-a failed with exit code ${status_a}"
    failed=1
fi
if [ "$status_b" -ne 0 ]; then
    err "judge-b failed with exit code ${status_b}"
    failed=1
fi
if [ -z "$report_a" ] || [ ! -s "$report_a" ]; then
    err "judge-a produced no report"
    failed=1
fi
if [ -z "$report_b" ] || [ ! -s "$report_b" ]; then
    err "judge-b produced no report"
    failed=1
fi

printf 'frozen tree: %s\n' "$frozen_file"
printf 'sha256: %s\n' "$frozen_hash"
printf 'judge-a report: %s\n' "$report_a"
printf 'judge-a worktree: %s\n' "$worktree_a"
printf 'judge-b report: %s\n' "$report_b"
printf 'judge-b worktree: %s\n' "$worktree_b"

if [ "$failed" -ne 0 ]; then
    exit "$EXIT_JUDGE"
fi

exit "$EXIT_OK"
