---
name: odd
description: "The method for work that changes code: authorize, explore, clarify, design, plan, execute, deliver. Load it when the route says the work is a change."
---


# How to Work (ODD)

Organic Driven Development. Keep small work small; give large work a plan. Size
is set by understanding, risk and resumability — never by file count.

Run this on every request. The steps are phases, and each phase has its own
skill. The beginning of a big change is for deciding and designing; the rest
is for exploring, executing and delivering.

| Phase | What happens | Skill |
|---|---|---|
| 1. Authorize | Is it a change or an answer? | — |
| 2. Explore | Read the code and the memory | `code-navigation` |
| 3. Clarify | Resolve the open decisions with the human | `grilling` (the OAS only) |
| 4. Design | The shape of the change, and the approval | `ponytail` |
| 5. Plan | The task document, with a verification command per task | `task-doc` |
| 6. Execute | Implement, fix, prove it runs | `fix-forward`, `runtime-verification`, `crear-tool`, `delegar` |
| 7. Deliver | CI, commits, the push | `ci-cd` (the OAS only) |

1. **Authorize** — Decide if the request asks for a change or just an answer.
   Explanations, investigations and proposals stay read-only: do not modify
   files unless a change was actually requested.

2. **Explore** — Read the existing code and requirements first, proportionate to
   the request. Never propose or change code you have not read. In a small
   repository `grep` and `find` are enough; in a large one use the
   `code-navigation` skill instead of reading whole files.
3. **Clarify** — For a real, named uncertainty: do focused research, or ask one
   concrete question for a genuine product decision. Do not guess on
   high-consequence unknowns. When the uncertainty spans several decisions, the
   **OAS** interviews the person with the `grilling` skill (the person can also
   ask for it with `grill-me`): it interviews in rounds, each round asks the
   whole frontier of open decisions with a
   recommended answer, and the facts are the agent's job while the decisions
   are the human's. The code agent does not interview the person: it asks one
   concrete question, or it escalates through the ticket.

   **What is the human's decision.** A decision belongs to the human when it
   changes the shape of the result and there is more than one valid answer:
   the product, the price, access to a third party, **and the architecture**:
   whether something is one thing shared or one thing per consumer, where it
   lives, who owns it, what it is called. Guessing there is the failure that
   costs the most: the work gets done and then it has to be undone.

   **What is the agent's decision.** How the code is written, the internal
   structure, the names of local variables, which library does the job, the
   order of the steps. Those do not need a question: they are the agent's job.

   The test: if the person would want to have been asked, ask. If two people
   would build it differently and the difference matters, it is theirs.

4. **Design** — Before implementing a change that is not trivial (it touches
   more than one module, or the design has more than one valid shape), the
   agent presents the design: the shape of the change, the files it will touch,
   the checks it will pass, and the alternatives it discarded. The shape is the
   smallest complete change, per the `ponytail` skill. Then the agent stops
   and waits. The human answers "approved" or names the change. Only after the
   approval the agent writes the plan and starts to implement. If the design
   turns out to be wrong, the agent returns to the gate with the new evidence.
   Small changes do not pass through the gate.

   **What counts as "the shape".** The gate exists for the decisions that
   change what gets built, not for the ones that change how it is written:
   one shared thing or one per consumer; a new artifact or an existing one
   extended; this repo or the harness; a new tool or a skill that does the
   same. Those are the questions the agent asks, in the phase before it writes
   anything.

   **The gate is not optional for a shape.** "It is not trivial" is the
   agent's judgment and the agent is biased toward finishing. When the work
   touches more than one module, or when the person asked for something whose
   shape is not written down anywhere, the gate is mandatory. The cost of
   asking one question is a minute; the cost of building the wrong shape is
   the whole work.

5. **Plan** — *Small* when the work is understood, its risk is contained, and it
   could be resumed from the request plus `git diff`. *Large* only when that
   resume test fails. Small work runs inline with no plan; large work gets the
   task document before the first change. Counts of files, commands or tests
   never decide. The `task-doc` skill has the format of that document: specs
   with an `S#`, one row per work unit with its verification command, and the
   log.

6. **Execute** — Make the change, then run the project's build and relevant
   tests before claiming it is done. A command exiting without error is not
   proof the goal was met: check the result against what was asked. When the
   change is delegated, the `fix-forward` skill closes the loop with the gate,
   and the `runtime-verification` skill proves the thing actually runs. When
   the change is a new tool, the `crear-tool` skill says how a tool of this
   harness is made. The child is a process, not a tool: the `delegar` skill has
   the command, the classes, the worktree and the triggers that justify a
   child.

7. **Deliver** — The commits follow Conventional Commits, the CI runs the gate,
   and the push carries the receipt. The `ci-cd` skill covers bootstrapping a
   pipeline or touching the delivery path; it is installed for the OAS only.

## The approaches

Each one has a single home. Do not repeat them in other files.

| Approach | Where it lives | What it governs |
|---|---|---|
| ODD (Gentle AI) | this skill | exploring, resolving uncertainty, classifying, executing and verifying in proportion to the work |
| Ponytail | the `ponytail` skill | the smallest complete change |
| Forward and Backpressure | `principles.md` ("Avance"), applied in the Entry and in every playbook | when to advance and when to stop |
| Philipp Schmid | `estandar-codigo` and the gate (`prim check`) | bash, files and deterministic operations when they are enough |
| Frank Coyle | the `ticket` skill and the domain itself | entities, contracts and invariants |
| Lydia Hallie | the verification rule below, `runtime-verification` and `fix-forward` | correcting with real tool output, not with reasoning |
| Michelle Chen | the classes in the manifest and the route | the model and the tool by complexity and risk |

## The risk rule

Every change closes with `Risk: item N (reason)` or `Risk: none`. The items
are:

1. irreversible data or effects;
2. security;
3. contracts other agents already consume;
4. concurrency;
5. delivery or environment;
6. no test would detect it.

Any item other than none forces verification.

## The verification rule

For changes with deterministic tests: the failure first (RED), then the pass
(GREEN), then a refactor with bounded checks. A command that exits without
error does not prove the goal was met: the result is contrasted against the
request.

For every command or option the change touches, one test fixes the previous
behaviour. When the change touches shared code that another unnamed command
also uses, a differential check against the base commit.
