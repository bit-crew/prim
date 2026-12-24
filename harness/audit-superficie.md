# Surface audit of the prim harness

> **This is a historical snapshot (2026-12-15), not the current state.** It is
> kept as the record of that audit, with its author and its date. What the
> harness is now —the Core independent of the agents, the OAS entering by MCP
> and the harness keeping only the coding agent— is in
> `odd/tasks/harness-core.md` and in `harness/README.md`.

Date: 2026-12-15. Branch: `feat/harness`. Work unit: W22
(`odd/tasks/harness-arquitectura.md`).

Criterion (`research/research.md`, sections 1 and 9): keep what costs less per
correct, maintainable and verifiable result. A cut is not free: every entry
below says what is lost and what breaks.

## 1. The surface today

### 1.1 Instructions loaded in every prompt

| File | Scope | Words |
|---|---|---|
| `common/instructions/principles.md` | common | 399 |
| `common/instructions/odd.md` | common | 1376 |
| `common/instructions/style.md` | common | 90 |
| `common/instructions/communication.md` | common | 611 |
| `common/instructions/commits.md` | common | 25 |
| `agents/cag/instructions/estandar.md` | cag | 99 |
| `agents/oas/instructions/oas.md` | oas | 443 |

CAG (`pi`) pays 2600 words per prompt. OAS (`zeroclaw`) pays 2944.

### 1.2 Skills: 22 declared, 1568 lines of `SKILL.md`

| Skill | Scope | Lines |
|---|---|---|
| `architect-decisions` | cag | 16 |
| `estandar-codigo` | cag | 30 |
| `groma` | cag | 31 |
| `ci-cd` | oas | 35 |
| `charts` | common | 40 |
| `diagrams` | common | 41 |
| `consultas` | common | 43 |
| `ingest` | oas | 46 |
| `code-navigation` | cag | 49 |
| `knowledge-base` | oas | 49 |
| `runtime-verification` | cag | 51 |
| `judgment` | cag | 56 |
| `skill-design` | common | 56 |
| `logging` | cag | 62 |
| `investigacion` | oas | 65 |
| `cierre` | common | 68 |
| `fix-forward` | cag | 90 |
| `testing` | cag | 109 |
| `review` | cag | 129 |
| `migration` | cag | 133 |
| `crear-tool` | cag | 170 |
| `project-setup` | cag | 199 |

### 1.3 Tools and scripts

| Piece | Declared in the manifest | Published in the release |
|---|---|---|
| `visual` | yes (common) | yes |
| `docs` | yes (oas) | yes |
| `embed` | yes (oas) | yes |
| `check_skill` | no | no |
| `check_style` | no | no |
| `delegate.sh`, `fix-forward.sh`, `freeze-diff.sh`, `judgment.sh` | n/a (scripts) | n/a |

## 2. Findings

**F1. The verifier path in the always-loaded block does not exist.**
`common/instructions/communication.md:82` and `:86` tell the agent to run
`bin/check_style-linux-amd64`. The repo has no `bin/` directory: the binary is
`target/release/check_style`, built by cargo. The same section says that when
the binary is missing the agent answers without verifying, so the check silently
turns itself off.

**F2. The two verifiers never reach the agents.**
`manifest.toml:191-204` declares three tools (`visual`, `docs`, `embed`).
`check_style` and `check_skill` live in `harness/tools/` but appear in neither
the manifest nor `.github/workflows/build-harness.yml`. The harness installs
the rules as prose only.

**F3. Two skills cited by the always-loaded block are not installed by the
harness.** `odd.md:20` cites `grilling`, `odd.md:21` and `:60` cite `ponytail`,
and `principles.md:12` points at `ponytail`. Neither is in the manifest: they
are external skills, installed by the CLI, not by the harness.

**F4. Phase 7 cites a skill the CAG does not get.** `odd.md:24` and `:95` cite
`ci-cd`, which the manifest scopes `oas`. The CAG reads the phase and has
nothing to load.

**F5. The style prose is the twin of a deterministic check that is not
installed.** `communication.md` states the 20-word sentence limit, the
connector budget, the filler and preamble lists and the "no emojis" rule.
`check_style` enforces exactly those (`tools/check_style/src/main.rs:41`,
`tools/check_style/lists.json`). The rules are duplicated in words and in
code, and only the words reach the agent.

**F6. `principles.md` repeats what two skills already say.** The minimalism
section restates the `ponytail` skill that the same file points at
(`principles.md:12`), and "Consultas e investigaciones" restates the
`consultas` and `investigacion` skills.

**F7. `odd.md` loads procedure the repo already documents.** "Large work: the
task document" (`:98`), "Delegation: a child process" (`:110`) and "When to
delegate" (`:130`) describe the task-document format and the child command.
The format is visible in `odd/tasks/*.md`; the command and the tool mapping
live in `harness/runtimes.md` and `harness/scripts/delegate.sh`.

**F8. A citation to a skill that no longer exists.** `style.md:14` points to
`archify`, which was replaced by `groma` (`manifest.toml:226-229`).

**F9. An orphaned mock of the RAG.** `skills/knowledge-base/` carries a
Python CLI (`scripts/query_engine.py`) with hardcoded dummy embeddings, a
broken relative link (`SKILL.md:14`) and a path to a database nothing writes.
The real RAG is `docs` + `embed` + the `ingest` skill. Nothing references it
except a text example in `skills/README.md:14`.

**F10. Skills with no caller.** `architect-decisions`, `skill-design`, `groma`
and `migration` are declared in the manifest and referenced by nothing else in
the repo. `groma` is the replacement of `archify` (F8), so the citation was
never updated to point at it.

**F11. `check_skill` runs in this repo but is not distributed.** The pre-commit
hook calls it (`.githooks/pre-commit:105`), and the manifest does not declare
it, so no agent gets it.

## 3. Candidate cuts

| # | Cut | Words saved per prompt | What is lost | Risk |
|---|---|---|---|---|
| C1 | Fix the verifier path in `communication.md` (`:82`, `:86`) | 0 | nothing: the path points at a file that does not exist | low |
| C2 | Declare `check_style` in the manifest and publish it in the release | 0 (adds a binary) | nothing; it unlocks C3 | low |
| C3 | Trim `communication.md` to the rules the tool does not check, and point at the tool | about 450 | the prose version of the rules | medium |
| C4 | Drop the `grilling` and `ponytail` citations, or declare them as external | about 30 | the reference to two procedures | low |
| C5 | Make `ci-cd` common, or remove it from the CAG's phase 7 | 0 | nothing: today the CAG cites a skill it lacks | low |
| C6 | Cut the minimalism restatement and the consultas/investigaciones duplication in `principles.md` | about 150 | the prose version of two skills | low |
| C7 | Move the three procedure sections of `odd.md` into a skill | about 400 | nothing at load time; the procedure stays reachable | medium |
| C8 | Remove the empty `harness/instructions/` directory | 0 | nothing | low |

Cuts C1, C2, C4, C5, C6 and C8 are safe and independent. C3 and C7 change what
the agent knows before it acts, so they need the owner's word.

### Cuts that came out of the citation scan

| # | Cut | What is lost | Risk |
|---|---|---|---|
| C9 | Cut `skills/knowledge-base/` (F9) | nothing: it is a mock nothing calls | low |
| C10 | Cut `skills/architect-decisions/` (F10) | a procedure the ODD already covers | low |
| C11 | Cut `skills/skill-design/` (F10) | the format of a skill the harness writes by hand | low |
| C12 | Declare `check_skill` too (F11) | nothing; it adds a binary | low |

## 3.1 Decision (owner, 2026-12-15)

Approved: C1 (the verifier path), C2 (publish `check_style` and declare it),
C5 (mark the scope of `ci-cd`), C7 (move the ODD procedure into a skill), C8
(the empty directory), plus the citation repair of F8.

Not approved: C3 and C6 (trimming `communication.md` and `principles.md`): the
style rules stay in the prompt.

Not decided yet: C4 (the `grilling` and `ponytail` citations: they are
external skills, left as they are by the decision of 2026-12-12), C9 to C12.

### 3.2 Applied (2026-12-15)

| Cut | Commit | What it did |
|---|---|---|
| C1 | `6b6f409` | the verifier instruction points at `check_style`, the binary the harness installs in `~/.local/bin` |
| C2 | `6b6f409` | the release publishes `check_style` and the manifest declares it (scope common) |
| C5 | `72190db` | phase 7 says the `ci-cd` skill is installed for the OAS only |
| C7 | `422142b` | the task document and the delegation procedure live in two skills; the triggers stay inline |
| C8 | `72190db` | the empty `harness/instructions/` directory is gone |
| F8 | `72190db` | `style.md` points at `groma` instead of the `archify` that no longer exists |

The always-loaded block went from 2600 to 2411 words (CAG) and from 2944 to
2755 (OAS). The gate passes (7 of 7) and `check_skill` accepts the two new
skills.

Left for the owner: C9 to C12 (`knowledge-base`, `architect-decisions`,
`skill-design`, and the distribution of `check_skill`).

### 3.3 Independent verification (2026-12-15)

An independent verifier (item 3: the manifest is a contract the installer
consumes) confirmed seven of the eight points and found two defects:

- **A platform without assets was fatal.** `asset_suffix()` returned
  `aarch64-linux` while the release publishes no aarch64 asset (the matrix
  entry is commented out), so an ARM host demanded an asset that does not
  exist and the install aborted. Fixed in `e88f137`: the suffix exists only
  for `x86_64`, and a platform without assets is tolerated, which is what the
  code already documented.
- **The window between the merge and the release build.** A declared tool
  that cannot be downloaded is fatal, by the rule that a release never
  carries half a set. The release only rebuilds on a push to `main`, so the
  install fails for the minutes the build takes. Documented in the delivery
  cut: wait for the build before installing.

The verifier also confirmed that nothing was lost in the move, that the two
new skills are reachable, that no broken citation is left, and that the word
counts in this report match the code.

## 4. Order of execution

C3 depends on C2: trimming the prose while the tool is not distributed would
leave the agent with neither. The release only rebuilds on a push to `main`
(`.github/workflows/build-harness.yml:11`), and the installer treats a
declared tool that cannot be downloaded as fatal, so the manifest declaration
and the release asset must land together. C3 was not approved; C2 landed, so
the dependency is ready if it comes back.

## 5. Not touched

- The Python-oriented skills (`project-setup`, `migration`, `logging`,
  `testing`). The harness serves any project, not only this one.
- The RAG tools (`docs`, `embed`) and the OAS skills: they are the product
  decision, not weight.
- `check_skill`: it validates the skill format that `harness/skills/README.md`
  declares. Cutting it removes the harness's own quality gate for new skills.
