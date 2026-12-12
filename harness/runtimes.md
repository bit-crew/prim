# Runtimes: the same harness, another agent

The content of the harness is neutral: instructions, skills and classes. What
changes per runtime is FIVE FACTS, and nothing else. Those five facts are
data, not code, so adding a runtime is one manifest entry plus one installer
step.

## The five facts

1. Where the instructions go.
2. Where the skills go, and with which format.
3. How the canonical verbs map to that runtime's tool names.
4. Its model catalog, to route a class to a model.
5. The command that launches a child with a model and a set of tools.

## The two runtimes

| | pi | zeroclaw |
|---|---|---|
| Role | CAG | OAS |
| Instructions | `~/.pi/agent/AGENTS.md` | the agent's own prompt |
| Skills (user) | `~/.agents/skills/<id>/` | the agent's bundle |
| Memory | `engram setup pi` | `engram setup zeroclaw` |
| Verbs | read, write, edit, glob to find, grep, bash | the agent's own names |
| Launch a child | `pi --model M --thinking T --tools L -p @file` | the agent's own command |

The verb map is the same for both: `read`->`Read`, `write`->`Write`,
`edit`->`Edit`, `glob`->`Glob`, `grep`->`Grep`, `bash`->`Bash`. Pi names them
in lower case, the other runtime in upper case. That is the whole difference.

## The classes

There are no roles. The parent picks the CLASS of a task, and the class says
how hard the task is and what the child needs to run it. The manifest declares
one `[[classes]]` block per class:

```toml
[[classes]]
id = "code"
model = "minimax/MiniMax-M3.1-Flash"
thinking_level = "medium"
tools = "read,glob,grep,write,edit,bash"
```

The three values travel together: the model, the thinking level and the
canonical verbs the child may use. `delegate.sh` reads the block and launches
the child; `--tools` narrows the verbs when the caller wants less.

| Class | Model | Thinking | Tools |
|---|---|---|---|
| low | `google/gemini-3.8-flash` | medium | read, glob, grep |
| code | `minimax/MiniMax-M3.1-Flash` | medium | read, glob, grep, write, edit, bash |
| high | `qwen-token-plan/deepseek-v4-pro` | high | read, glob, grep, write, edit, bash |

Why that split: the reviewer and the judges need judgment, so they do not go
to the cheapest model (a weak reviewer produces false positives and re-do
loops, which is more expensive than the model). The `code` class is the one
that can go to the workhorse.

A class without a model or without tools cannot run. The installer reports it
at install time, so a broken manifest does not wait until the parent delegates.

## What an adapter does

1. Copies the instructions into the runtime's instructions file, inside the
   managed region, so a re-install replaces them and never grows the file.
2. Copies the skills into the runtime's skills root.
3. Points the memory at that runtime (`engram setup <runtime>`).
4. Maps the canonical verbs to the runtime's own tool names.
5. Leaves the delegation command for the runtime in the table above, so
   `delegate.sh` launches a child of the right runtime.

## What is still to verify

The Pi side is verified against the installed packages. The ZeroClaw side
comes from knowledge and has to be checked against that CLI's documentation
before the adapter is written: the bundle directory, the exact tool names it
accepts, and the flags of its non-interactive mode.

## Log

- L1 (2026-12-10, parent): the design of the runtime mechanism. The content
  stays neutral; the five facts per runtime become data in the manifest, so
  a new runtime is an entry and a step, not a fork of the installer.
- L2 (2026-12-12, parent): the role contracts are gone. What they declared
  (the model, the thinking level, the tools) now lives in the `[[classes]]`
  blocks: one declaration, read by `delegate.sh`. The runtime table names the
  two agents of the manifest (`pi` as CAG, `zeroclaw` as OAS) instead of
  `pi` and `claude`.
