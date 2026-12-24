# Runtimes: the harness installs one, the OAS connects

The content of the harness is neutral: instructions, skills and classes. What
changes per runtime is FIVE FACTS, and nothing else. Those five facts are
data, not code, so adding a runtime is one manifest entry plus one installer
step.

There are no longer two runtimes. The harness installs the **coding agent's**
runtime (Pi). The OAS enters **by MCP**: its runtime is a MCP client (Muse,
Grok, or any other) that the organization runs and chooses — the harness does
not install it, and prim does not operate it.

## The five facts

1. Where the instructions go.
2. Where the skills go, and with which format.
3. How the canonical verbs map to that runtime's tool names.
4. Its model catalog, to route a class to a model.
5. The command that launches a child with a model and a set of tools.

## The runtimes

| | pi (the CAG) | the OAS (a MCP runtime) |
|---|---|---|
| Who installs it | the harness | nobody: the organization |
| Instructions | `~/.pi/agent/AGENTS.md` | the minimal instruction of the connection |
| Skills (user) | `~/.agents/skills/<id>/` | over MCP (*Skills over MCP*), from the Core |
| Memory | `engram setup pi` | `memory.query`, served by the Core |
| Verbs | read, write, edit, glob to find, grep, bash | the MCP tools of the Core |
| Launch a child | `pi --model M --thinking T --tools L -p @file` | its own command |

The verb map of Pi is `read`->`Read`, `write`->`Write`, `edit`->`Edit`,
`glob`->`Glob`, `grep`->`Grep`, `bash`->`Bash`: Pi names them in lower case.

The OAS has no verb map in the harness: it does not get the canonical verbs,
it gets the **operations of the Core** over MCP, and the mapping is the
protocol's job.

### Why the OAS is not installed

The canon of prim —the skills, the rules, the procedures— lives in the Core
and is served by MCP. A runtime that speaks MCP receives it by the connection
(the URL and the token that `prim-mcp --conexion` prints), so the harness has
nothing to install for the OAS: no bundle directory, no tool-name map, no
adapter to maintain for a runtime that is not the harness's.

That leaves the harness with one runtime to install —the coding agent's— and
the organization free to choose the OAS's runtime, which it runs and operates
on its side.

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

For the runtime the harness installs (Pi):

1. Copies the instructions into the runtime's instructions file, inside the
   managed region, so a re-install replaces them and never grows the file.
2. Copies the skills into the runtime's skills root.
3. Points the memory at that runtime (`engram setup <runtime>`).
4. Maps the canonical verbs to the runtime's own tool names.
5. Leaves the delegation command for the runtime in the table above, so
   `delegate.sh` launches a child of the right runtime.

For the OAS there is no adapter to write: the connection is the adapter (the
endpoint, the token and the minimal instruction of the OAS).

## What is still to verify

The Pi side is verified against the installed packages. The OAS side is not a
harness matter anymore: any MCP client works. What the organization still has
to decide is which runtime it runs and how it connects (the endpoint and the
token).

## Log

- L1 (2026-12-10, parent): the design of the runtime mechanism. The content
  stays neutral; the five facts per runtime become data in the manifest, so
  a new runtime is an entry and a step, not a fork of the installer.
- L2 (2026-12-12, parent): the role contracts are gone. What they declared
  (the model, the thinking level, the tools) now lives in the `[[classes]]`
  blocks: one declaration, read by `delegate.sh`. The runtime table names the
  two agents of the manifest (`pi` as CAG, `zeroclaw` as OAS) instead of
  `pi` and `claude`.
- L3 (2026-12-24, parent): the table has one runtime. ZeroClaw is out (the
  owner left it: maintenance too much) and the OAS enters by MCP: its runtime
  is a MCP client that the organization chooses and runs, and the harness
  installs nothing for it. The canon comes over the connection, so the
  adapter of the OAS is the connection (the endpoint, the token and the
  minimal instruction), not an installation. The harness keeps the adapter of
  the coding agent.
