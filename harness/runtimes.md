# Runtimes: the same harness, another agent

The content of the harness is neutral: instructions, skills, role contracts and
the deterministic gate. What changes per runtime is FIVE FACTS, and nothing
else. Those five facts are data, not code, so adding a runtime is one manifest
entry plus one installer step.

## The five facts

1. Where the instructions go.
2. Where the role contracts go, and with which frontmatter.
3. How the canonical verbs map to that runtime's tool names.
4. Its model catalog, to route a role to a model.
5. The command that launches a child with a model and a set of tools.

## The two runtimes

| | pi | claude |
|---|---|---|
| Instructions | `~/.pi/agent/AGENTS.md` | `~/.claude/CLAUDE.md` |
| Role contracts | `~/.pi/agent/agents/<role>.md` | `~/.claude/agents/<role>.md` |
| Skills (user) | `~/.agents/skills/<id>/` | `~/.claude/skills/<id>/` |
| Skills (project) | `.pi/skills/<id>/` | `.claude/skills/<id>/` |
| Memory | `engram setup pi` | `engram setup claude-code` |
| Verbs | read, write, edit, glob, grep, bash | Read, Write, Edit, Glob, Grep, Bash |
| Launch a child | `pi --model M --tools L -p @file` | `claude -p --model M --allowedTools L` |

The verb map is the same for both: `read`->`Read`, `write`->`Write`,
`edit`->`Edit`, `glob`->`Glob`, `grep`->`Grep`, `bash`->`Bash`. Pi names them
in lower case, Claude Code in upper case. That is the whole difference.

## The models, per runtime

A contract carries ONE model in its frontmatter, so the contract that goes to a
runtime carries THAT runtime's model. The mapping is per role and per runtime,
and it lives in the manifest next to the runtime facts.

| Role | pi | claude (proposal) |
|---|---|---|
| architect | `zai/glm-5.3` | `opus` |
| developer | `minimax/MiniMax-M3.1-Flash` | `sonnet` |
| devops | `qwen-token-plan/deepseek-v4-pro` | `sonnet` |
| reviewer | `google/gemini-3.8-flash` | `sonnet` |
| judge-a | `google/gemini-3.8-flash` | `opus` |
| judge-b | `minimax/MiniMax-M3.1-Flash` | `sonnet` |

Why the proposal: the reviewer and the judges need judgment, so they do not go
to the cheapest model (a weak reviewer produces false positives and re-do loops,
which is more expensive than the model). The developer is the one that can go
to the workhorse.

## What an adapter does

1. Copies the instructions into the runtime's instructions file, inside the
   managed region, so a re-install replaces them and never grows the file.
2. Copies the role contracts into the runtime's contracts directory, rewriting
   the `tools` (the runtime's names) and the `model` (that runtime's model for
   that role).
3. Copies the skills into the runtime's skills root.
4. Points the memory at that runtime (`engram setup <runtime>`).
5. Leaves the delegation command for the runtime in the table above, so
   `delegate.sh` launches a child of the right runtime.

## What is still to verify

The Pi side is verified against the installed packages. The Claude Code side
comes from knowledge and has to be checked against that CLI's documentation
before the adapter is written: the contracts directory (`~/.claude/agents/`),
the exact tool names it accepts, the `model` values it accepts, and the flags
of its non-interactive mode.

## Log

- L1 (2026-12-10, parent): the design of the runtime mechanism. The content
  stays neutral; the five facts per runtime become data in the manifest, so
  a new runtime is an entry and a step, not a fork of the installer.
