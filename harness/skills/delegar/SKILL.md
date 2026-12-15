---
name: delegar
description: How to delegate a task to a child process, with the command, the classes and the worktree. Load it when the work justifies a child process.
---

# Delegar

The mechanism of a delegation is a child process, not a tool.

## When to load it

Only three triggers:

- (a) understanding the work needs more than one round of reading, or more
  than three searches;
- (b) there are two or more independent units of behaviour, each heavier than
  a reading;
- (c) the change names a high risk.

In any other case the parent does the work inline.

## The child process

The mechanism is a child process, not a tool. When a task justifies it, the
parent starts another `pi` with a written prompt and the tools of the role:

    pi --model <model> --thinking <level> --tools <tools> -p @<prompt.md>

The model and the tools come from the task class (`harness/manifest.toml`,
`[[classes]]`): `low`, `code` and `high` map to a model and a thinking level,
and the canonical verbs are mapped to the tools of Pi (read, write, edit, glob
to find, grep, bash). The prompt file is passed by reference (`@file`): the
child reads the document itself.

The parent passes the prompt file by reference (the document name, the task,
the `S#` to cover), never by paraphrase, and asks the child to answer which
`S#` it covered. Each child runs in its own worktree (`git worktree`), so its
changes never touch the tree of the parent: the parent reviews the diff and
integrates. `harness/scripts/delegate.sh` does this; with `--dry-run` it
prints the exact command and runs nothing.
