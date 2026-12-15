---
name: task-doc
description: The format of the task document where large work lives. Load it when the work is large and needs a task document before the first change.
---

# Task document

The format of the task document that large work lives in.

## When to load it

When the work is large: the resume test fails, so it cannot be resumed from
the request plus `git diff`. Small work runs inline with no plan and needs no
document.

## The document

Large work lives in a task document: `odd/tasks/<feature>.md`, with three
sections.

- `## Specs` — the specs, each with an `S#` and the words of the request,
  quoted.
- `## Tasks` — one row per work unit: ID, specs, route, commit, and the
  verification command the unit must pass. The command is what the unit is
  judged by, so it is written before the work starts.
- `## Log` — the history. L1 is the original request, textual.
