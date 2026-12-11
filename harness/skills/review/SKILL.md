---
name: review
description: >-
  Four-lens semideterministic review of one change. Use when reviewing a change:
  freeze the scope, split the criteria into the ones a check proves and the ones
  a model judges, cite the checks, and return a verdict.
tags: [review, quality, gate]
allowed-tools: [Read, Glob, Grep, Bash]
---

# Review

## Purpose

One change, four lenses: risk, resilience, readability, reliability.

The mechanical half of the review is a check. The judgment half is a proposal.

Only a deterministic finding that the change introduced blocks.

## The order

1. Freeze the scope. `harness/scripts/freeze-diff.sh` writes the tree (the
   diff against the base plus the untracked files) and prints its sha256. The
   review reads ONLY that file. A review of a moving tree is not a review, and
   the hash is what the findings cite.
2. Split the criteria. Which ones a check proves (deterministic), which ones a
   model judges (inferential), and which ones need a measurement (semi).
3. Read the gate's receipt. The reviewer does NOT run the checks, and it does
   NOT walk the criteria one by one: the deterministic findings come from the
   gate (`prim check`), each one with its check id and its failing line. A
   criterion the gate already covers is not the reviewer's job.
4. Judge the rest. The criteria no check covers.
5. Write every finding with: severity (`blocker`/`critical`/`warning`/
   `suggestion`), class (`deterministic`/`inferential`/`insufficient`), causal
   (`introduced`/`behavior-activated`/`worsened`/`pre-existing`/`base-only`/
   `unknown`), location (`path:line`), claim, and proof (`changed-hunk:` /
   `candidate-created-path:` / `differential-test:` / `before-after:`).
6. The verdict: `APPROVED` / `CHANGES_REQUESTED` / `ESCALATED`.

## The rule

A finding blocks only if it is introduced AND deterministic.

An inferential finding is a proposal for a human.

A pre-existing finding is a follow-up, never a blocker.

A finding without a proof reference is `insufficient`, and never blocks.

## The criteria

The table is not a checklist to read line by line. It is the backlog of checks
to write: a row whose tool is in the repo belongs to the gate, and a row whose
tool is missing stays open for a human.

| lens | criterion | class | proven by |
|---|---|---|---|
| risk | secrets, tokens, JWT secrets or DB URLs hardcoded | deterministic | `detect-secrets` (Yelp) or `gitleaks` (or TruffleHog); in Rust: `semgrep --config p/secrets` |
| risk | authorization enforced only in the frontend | inferential | `semgrep` with a pattern for API routes without an authz check (semi-deterministic path) |
| risk | user input reaching an HTML or DOM sink without escaping | deterministic | `semgrep` (taint mode, XSS rules) |
| risk | SQL, NoSQL or command strings built by concatenation | deterministic | `semgrep` (injection rules) |
| risk | session cookies without httpOnly, secure or sameSite | deterministic | `eslint-plugin-security` or `semgrep` |
| risk | dependency or security finding without scan evidence | deterministic | `cargo audit` / `cargo deny` (Rust), `npm audit` / `osv-scanner` (Node), `pip-audit` (Python) |
| resilience | failure with no fallback, retry or graceful degradation | inferential | |
| resilience | thresholds ignored: test success under 95%, build success under 95%, production error rate over 1% investigate, over 2% emergency, over 5% all hands | deterministic | the metrics of the pipeline (CI) |
| resilience | release that can regress without alerting | semi | the inventory of alerting hooks |
| resilience | no concrete recovery path for the fix | inferential | |
| resilience | performance regression without measurement | semi | the measurement of the budget |
| readability | magic numbers that should be named constants | semi | `flake8-bugbear` / `pylint` where the ecosystem has them; no Rust equivalent today, so a model judges it |
| readability | long parameter lists | deterministic | `pylint` (too-many-arguments) or `ruff` (C901 complexity); in Rust: `cargo clippy` (too_many_arguments) |
| readability | duplicated logic across components | deterministic | `jscpd` or `semgrep` |
| readability | dead code: commented blocks, unused imports, unreachable branches, never called functions | deterministic | `ruff` (F401) / `vulture` / `tsc --noUnusedLocals`; in Rust: `cargo clippy` (dead_code) |
| readability | naming that hides intent | inferential | |
| readability | context or intent too vague to review safely | inferential | |
| reliability | behavior change without a test asserting the external contract | deterministic | coverage of the changed lines: `cargo llvm-cov` + `diff-cover` (Rust), `nyc` + `diff-cover` (Node) |
| reliability | tests asserting implementation instead of behavior | inferential | |
| reliability | missing edge cases: boundaries, invalid input, empty state, retries, failure paths | inferential | |
| reliability | CI that passes with an exclusive test selector | deterministic | `forbidOnly` in the Vitest/Jest config; in Rust, the equivalent: a rule that detects `#[ignore]` in production code |
| reliability | coverage misallocated: too much end to end where a deterministic test would do | semi | the counts of the suite |
| reliability | non determinism: the same input must give the same output | deterministic | a rule for unmocked external dependencies (`semgrep` or a lint rule of the repo) |
| reliability | weak selectors in UI tests | inferential | |
| reliability | a new API without example usage or documented contract | semi | the docs |

The `proven by` column names the tool, never a description of it. A row with
an empty cell is a criterion no tool proves: it stays inferential or semi, and
it is judged.

## How a criterion gets deterministic

The rule to remember: every criterion a check can prove must become a check,
not a line of prose. Every correction an agent receives becomes a check, in the
repo, so the same failure cannot return. The prose shrinks; the checks grow.

The tools already exist. The work is not to invent them, it is to connect them.

Already in this repo:

- `cargo clippy` (dead code, long parameter lists, and the rest of the lint
  surface of Rust).
- `shellcheck` (the shell scripts of the repo).
- `cargo fmt` and `cargo test` (the gate of the repo).

Already in the repo as pre-commit hooks of the `project-setup` skill, ready to
wire into the gate:

- `detect-secrets`, `semgrep`, `gitleaks`.

A tool the repo must add, before its criterion can be a gate step:

- `cargo audit` / `cargo deny` (dependency findings).
- `cargo llvm-cov` + `diff-cover` (coverage of the changed lines).

A criterion whose tool is not in the repo yet is not deterministic today. It
becomes deterministic when the tool joins `prim check`, with its check id and
its failing line. Until then it is semi, and a model judges it.

A criterion a tool can prove becomes a step of the gate (`prim check`) with its
id and its failing line, not a line of prose in this file.

## What this protocol does not do

It does not prove the code is good.

It proves the change is inside the criteria the repo checks, and it names what
is left.

A review that reports nothing is not a pass: it is a pass of the criteria, with
the unknown ones still open.
