---
name: fix-forward
description: >-
  Automates the correction of deterministic failures (compilation, linting,
  tests) with a local loop: delegate, gate, feed the receipt back, repeat.
  Use during execution, when a task writes or modifies code in the repository
  that the deterministic gate verifies, instead of calling delegate.sh by hand.
tags: [gate, loop, delegation, quality]
allowed-tools: [Read, Glob, Grep, Bash, Write, Edit]
---

# Fix Forward

## Purpose

The deterministic gate is not a report, it is a valve. When it fails, the
failure is known exactly, and a known failure does not need a human to
diagnose it: it needs one more attempt with the failure in hand.

This skill automates that loop. The forward pressure is the child that writes
the code. The back pressure is the gate (`prim check --strict --json`). The
receipt of a failed gate is the input of the next attempt, so the child never
guesses why it failed.

## When to use it

Use `harness/scripts/fix-forward.sh` INSTEAD of `harness/scripts/delegate.sh`
whenever the task writes or modifies code of the repository that the
deterministic gate verifies.

```sh
harness/scripts/fix-forward.sh --class code --tools read,write,edit,grep,bash \
    -p prompt.md [--max-retries 3]
```

Use `delegate.sh` directly only when there is no gate to satisfy: a
question, a document, a piece of prose that no check reads.

The loop ends in one of two states:

| Exit | Meaning | What the orchestrator does |
|---|---|---|
| 0 | the gate passed | review the diff of the worktree |
| 1 | the retries ran out | escalate the receipt to the human |

## The loop

1. `delegate.sh` runs the child in its own worktree, with the prompt of the
   parent as it is.
2. The gate runs in that worktree, never in the tree of the parent. A gate
   over an untouched tree proves nothing.
3. If the gate passes, the loop ends with exit 0.
4. If it fails, the receipt of the failure is written to
   `/tmp/gate-receipt.json` and becomes the input of the next attempt,
   together with the original task and the state the previous attempt
   produced.
5. The loop repeats until the gate passes or the retries run out.

Each attempt runs in its own worktree, created by `delegate.sh` from `HEAD`.
The worktrees are left in place: the last one stays dirty, for inspection.

## The rules

- The orchestrator does not read the receipt to guess a cause and patch the
  code itself. The gate names the failure; the next attempt fixes it.
- The orchestrator never extends the budget of retries. An exhausted budget
  is the end of the cycle, not a reason for another round.
- The orchestrator does not weaken the gate to make the loop pass: no
  skipped check, no `--strict` dropped, no check disabled.
- When the loop ends with exit 1, the orchestrator escalates: it hands the
  receipt to the human, with the path of the worktree that is still dirty.
  The escalation carries the JSON of the receipt, the failing check ids and
  the diff of the last attempt. It does not carry a diagnosis invented by
  the orchestrator: nobody has read the failure yet.

## Escalation

An exhausted loop means the deterministic gate and the child disagree in a
way that one more attempt does not settle. The failure is real and the
human is the one who reads it.

The orchestrator reports:

1. the receipt of the last attempt (`/tmp/gate-receipt.json`, and the
   verdict with the failing check ids),
2. the path of the worktree that is still dirty,
3. the path of the prompt of the last attempt.

Then it stops. It does not retry by hand and it does not edit the code to
satisfy the gate on its own.
