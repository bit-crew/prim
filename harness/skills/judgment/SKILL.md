---
name: judgment
description: >-
  Two blind judges over one frozen change. Use when a change needs an
  adversarial judgment: freeze the scope, run two judges in parallel, and
  treat only what both of them confirm as a finding.
tags: [judgment, review, gate]
allowed-tools: [Read, Glob, Grep, Bash]
---

# Judgment

## Purpose

One change, two blind judges. Each judge reads the same frozen tree, on its
own, and neither knows what the other found. The agreement between the two is
the corroboration. One judge alone is a suspect, never a fix.

The two judges run on different models. The independence of the judgment does
not come from the context alone: it also comes from the two not sharing the
same weaknesses.

## The order

1. Freeze the scope with `harness/scripts/freeze-diff.sh`. The judges read
   only that file, and they cite its sha256.
2. Run both judges, in parallel, over the same frozen file, with the same
   criteria and the same request. Neither sees the report of the other.
3. Wait for both. A partial judgment is not a judgment.
4. Merge the findings in the parent. The parent is the only one that merges,
   persists and decides.
5. Only a severe finding that BOTH judges confirm is a candidate for a fix,
   and the parent asks before any correction.
6. Re-judge only over the frozen ledger plus the fix delta, never a full sweep.

## The rule

- One judge says it: record it as a suspect, and do not fix it.
- Both judges say it: a confirmed finding.
- The judges contradict: escalate to a human.
- The parent resolves. The judges never decide.

## The rounds

At most two fix rounds and two scoped re-judgments. A round that does not fix
the confirmed finding ends the cycle with `ESCALATED`. An exhausted budget is
never extended.

The fix actor is the `code` class of the manifest: the parent delegates it
through `harness/scripts/delegate.sh`. There is no new class for it.

## What this protocol does not do

It does not replace the deterministic gate. The deterministic findings come
from the gate; the judges judge what no check covers. A judge never re-runs a
check.
