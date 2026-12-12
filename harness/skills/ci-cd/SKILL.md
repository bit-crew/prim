---
name: ci-cd
description: "How to detect the environment and bootstrap CI pipelines with the universal gate. Use during delivery, when a project is bootstrapped or the delivery path changes."
---

# CI/CD and Project Bootstrapping

## Detecting the Environment
Before creating CI/CD pipelines, detect the host platform and the language:
1. **Host**: Run `git remote -v` to detect the remote origin (e.g. github.com, gitlab.com, bitbucket.org).
2. **Language**: Look for `Cargo.toml` (Rust), `go.mod` (Go), `pyproject.toml` or `requirements.txt` (Python), `package.json` (Node/TypeScript).

## The Pipeline Files
Write the pipeline configuration to the platform's standard location:
- **GitHub**: `.github/workflows/validate.yml`
- **GitLab**: `.gitlab-ci.yml`
- **Bitbucket**: `bitbucket-pipelines.yml`

## The Universal Gate
The CI pipeline MUST execute the deterministic gate of the repository before considering the run successful.
For this ecosystem, the universal gate command is:
`prim check --strict`

The pipeline must:
1. Checkout the code.
2. Install the target language toolchain.
3. Install `shellcheck` (required by the gate).
4. Run `prim check --strict --json --out check-receipt.json` (with `always() && !cancelled()` or equivalent to ensure execution).
5. Upload the JSON receipt as a CI artifact.

## Local Git Hooks
When bootstrapping a repository, ALWAYS create local enforcement hooks:
- `.githooks/pre-commit`: For fast formatting checks (e.g. `cargo fmt`, `shellcheck`, `ruff format`).
- `.githooks/pre-push`: MUST run `prim check --strict` and block on failure.
- Tell git to use them: `git config core.hooksPath .githooks`.
