# prim check: the deterministic gate (prim)

Add one command that runs the repo's deterministic checks, pins the host-safety
invariants as machine-checked rules, and emits a receipt a gate can consume.
No model judgment in the gate: same input, same verdict, every time.

## Specs

- S1 (user, 2026-12-05, verbatim): "Lo y no hAy otra herremienta general u otra
  que podamos construir que sea Mas del Estilo determinista que propone poteto la
  ia leader enginer de spacex (cursor)"
- S2 (user, 2026-12-05, verbatim): "Espera si ves viable reemplazar los de
  gentle-ai por estos? O no son compatibles?"
- S3 (user, 2026-12-05, verbatim): "ambos"
- S4 (repo AGENTS.md, verbatim): "Checks antes de dar por terminado: `cargo fmt
  --all --check`, `cargo clippy --workspace -- -D warnings`, `cargo test`,
  `shellcheck` sobre los scripts que entries el CI."
- S5 (repo AGENTS.md, verbatim): "El secreto SMB nunca viaja en argv, env, logs
  ni receipts: se guarda en `~/.local/state/prim/files/smb-password` con modo
  `600`."
- S6 (repo AGENTS.md, verbatim): "`~/work` nunca se borra ni se renombra:
  `files/install.sh` solo cambia permisos de directorios (nunca de archivos) y
  jamas borra contenido."

## Tasks

| ID | Spec | Route | Commit |
|----|------|-------|--------|
| T1 | S1,S4 | Writer: `src/check.rs` + `src/main.rs` — `prim check [--out <path>] [--json]`: locates the workspace root from cwd, runs `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, and `shellcheck` over the exact script list CI uses; prints one line per check and a verdict | sin commit (sin autorización de commit) |
| T2 | S5,S6 | Writer: policy rules in `src/check.rs` — static rules over the repo's shell scripts: `~/work` is never destroyed or renamed; the SMB secret never reaches argv, env or a receipt; each rule carries an id and a reason | sin commit (sin autorización de commit) |
| T3 | S1 | Writer: `.github/workflows/validate.yml` — add the missing `cargo test` step, run `prim check`, publish the receipt as the CI attestation artifact | sin commit (sin autorización de commit) |
| T4 | S2 | Writer: docs — `AGENTS.md` checks list gains `prim check`; the command prints its own usage | sin commit (sin autorización de commit) |
| T5 | S1-S6 | Parent: verify — `prim check`, `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings`, `cargo test`, `shellcheck` over the CI list | verificado (L6) |

Design calls (recorded here):

- The gate never asks a model. Every verdict comes from a command's exit code
  or from a static rule over the repo's own files, so the same tree always
  yields the same receipt.
- A missing tool is `skip`, not `fail`: `shellcheck` absent on a laptop must
  not fake a failure. CI installs it, so CI still gates.
- The receipt is line-oriented JSON (repo convention, `lifecycle::json_field`
  reads it without a parser): one field per line, quoted strings.
- The gate is read-only: no sudo, no host mutation, no network. It runs the
  repo's own checks and nothing else.
- `prim check` refuses to run outside a workspace root instead of guessing a
  repo.

## Log

- L1 (2026-12-05, user): request — the deterministic layer, in the style of the
  SpaceX AI lead engineer ("poteto"): checks instead of model judgment, so the
  same input always gives the same answer.
- L2 (2026-12-05, parent): evaluation — the native 4R review cannot take tool
  output as a lens result (provider-owned, ephemeral lens context), but it can
  take a CI attestation at the delivery gate
  (`review validate --gate pre-pr --pre-pr-ci-attestation`), and its
  `evidence_class`/`proof_refs` already carry `deterministic` and
  `differential-test:`. So the deterministic layer sits UNDER the review, not
  inside it.
- L3 (2026-12-05, parent): evidence — the repo's CI runs shellcheck, `cargo fmt`
  and `cargo clippy`, but NOT `cargo test`, although the repo's AGENTS.md
  requires it. `cargo test --workspace` passes today (exit 0), so the gap is
  only in CI, not in the code.
- L4 (2026-12-05, parent): finding, NOT fixed here — `files/install.sh`
  `rotate_smb_password` prints the generated SMB password to stdout
  (`log "  $pw"`) so the user can copy it to the phone, while the repo's
  AGENTS.md says the secret never travels in logs. The rule and the code
  disagree; changing the UX needs the user's call, so it is reported, not
  silently patched. `smbpasswd -a -s` reads the password from stdin, so argv
  is clean.
- L5 (2026-12-05, parent): scope — the working tree already carries unrelated
  changes (`M .gitignore`, `?? .pi/`, `?? flake.lock`, `?? harness/research.md`)
  on branch `feat/harness`. The writer touches only the surfaces named in
  T1-T4 and commits nothing.
- L6 (2026-12-05, parent): evidence — the writer's first launch died on a
  provider rate limit with zero tool calls (nothing written, tree intact); the
  relaunch ran on a different model (the repo's project-level
  `.pi/subagents.json` routes `gentle-ai-worker` to
  `minimax/MiniMax-M3.1-Flash`), which is the routing working for real.
  Independent verification by the parent, not the writer's own report:
  `cargo fmt --all --check` exit 0; `cargo clippy --workspace -- -D warnings`
  exit 0; `cargo test --workspace` green in every member (13/31/24/7/6/19);
  `shellcheck` over the CI list exit 0; `cargo run -- check` → verdict pass
  (7 ok, 0 fallos, 0 omitidos), exit 0; `cargo run -- check --json` emits the
  line-oriented receipt, and a unit test proves the repo's own scanner
  (`lifecycle::json_field`) reads `component` and `verdict` from it. Nothing
  committed: `git status` shows only `M .github/workflows/validate.yml`,
  `M AGENTS.md`, `M src/main.rs`, `?? src/check.rs` plus the pre-existing
  unrelated entries.
- L7 (2026-12-05, parent): honest limits of the gate, as implemented — the
  rules are line-based and shell-aware, not a shell parser: a destructive
  command split across a line continuation, or a secret passed inside a
  heredoc, can evade them; each rule inspects only `files/install.sh`, and the
  `printf`/`echo` builtins are treated as argv-safe because they do not fork
  (a shell whose `printf` is an external binary would expose argv). The
  receipt's per-entry fields are the brief's, with two deliberate overloads:
  for a rule entry `command` holds the inspected file and `exit_code` is
  null. The receipt is written to `--out` when given, and to stdout only
  under `--json`; without `--json` the command prints the human report and no
  receipt.
- L8 (2026-12-05, parent): independent verification (a second, read-only
  agent; not the writer's own report) — all six S# fulfilled, zero blockers,
  three warnings: (1) the CI `rust` job has no shellcheck, so the artifact
  could certify `verdict: pass` with a skipped check; (2) if an earlier step
  failed, the `prim check` step never ran and the artifact did not exist;
  (3) the shell function parser required the `{` on the same line as `name()`,
  so a receipt function written with the brace on the next line escaped the
  rule. Also confirmed by the verifier: the receipt is valid RFC 8259 JSON
  (parseable by `python3 -m json.tool`), the exit codes 0/1/2 reproduce,
  `prim check` outside the repo fails with a clear message, and the new
  dispatch arm changes no existing command. The documented limits (a
  destructive command split across a line continuation, a secret inside a
  heredoc, `echo`/`printf` builtins) were confirmed to evade the rules.
- L9 (2026-12-05, parent): correction batch (one round, the three warnings) —
  `--strict` (a skipped check fails the global verdict while its entry stays
  `skip`, so the artifact shows both; without the flag a skip is not a
  failure, which is what a laptop without shellcheck needs), `if: always() &&
  !cancelled()` on the `prim check` step so the receipt exists even when an
  earlier step failed, and the function parser now accepts the brace on the
  next line. The limits of L7 are pinned in code by a test that fails if that
  behaviour changes. The verifier's suggested `serde_json` test was rejected:
  the root package depends only on `dirs` and gets no new crate, so the "the
  receipt is valid JSON" guarantee is checked in CI with the runner's own
  parser (`python3 -m json.tool`).
- L10 (2026-12-05, parent): parent decision — the `rust` job installs
  shellcheck. With `--strict` a skipped check fails the gate, so without the
  tool in that job every PR would go red on a skip instead of on a real
  defect. The `shellcheck` job stays as it was.
- L11 (2026-12-05, parent): final evidence, run by the parent after the
  correction batch — `cargo fmt --all --check` exit 0; `cargo clippy --workspace
  -- -D warnings` exit 0; `cargo test --workspace` green in every member
  (13/31/24/7/6/19/52/29 = 181 tests, 0 failed); `cargo run -- check` exit 0
  with `verdict: pass (7 ok, 0 fallos, 0 omitidos)`; `cargo run -- check
  --strict` exit 0; `cargo run -- check --strict --json` exit 0 and its receipt
  parses with `python3 -m json.tool` (exit 0) carrying `"strict": true` and
  `"verdict": "pass"`; `cargo run -- check --help` exit 0 with the three
  flags. Nothing committed: the working tree keeps `M
  .github/workflows/validate.yml`, `M AGENTS.md`, `M src/main.rs`, `??
  src/check.rs`, `?? odd/tasks/prim-check.md` plus the pre-existing unrelated
  entries.
