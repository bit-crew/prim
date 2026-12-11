# Role contracts

A role is one named way of working: what it reads, what it writes, what it
does not do and what it returns. Each role is one file, and that file is the
whole contract.

## Where the prompt lives

`harness/roles/<role>.md`. The body is the prompt of the role. It is written
in English, in short sentences, formal register, no emojis.

## How the model is chosen

The model lives in the frontmatter of the contract, under `model`, with the
thinking level under `thinking`. The contract IS the routing: one file holds
the role, the prompt, the model and the tools. Changing the model is a
frontmatter change: the prompt stays untouched.

| Role | Model | Thinking |
|---|---|---|
| architect | `qwen-token-plan/deepseek-v4-pro` | high |
| developer | `minimax/MiniMax-M3.1-Flash` | medium |
| devops | `qwen-token-plan/deepseek-v4-pro` | medium |
| reviewer | `google/gemini-3.8-flash` | medium |

## How the tools are mapped

The `tools` key of the frontmatter carries **Pi tool names**, because the
contract is copied to `~/.pi/agent/agents/`, where Pi resolves those names
against its own registry. A name Pi does not have (`glob`) grants nothing.

The canonical verbs of `harness/manifest.toml` map to them through
`harness/roles/tools.toml`:

| Canonical verb | Pi tool |
|---|---|
| read | read |
| write | write |
| edit | edit |
| glob | find |
| grep | grep |
| bash | bash |

The manifest stays the source of truth: a test in the installer checks that
every role of the manifest has a contract whose tools are exactly the mapped
canonical verbs. A canonical verb with no Pi equivalent is an error, never a
silent drop.

`harness/scripts/delegate.sh` reads the contract and starts the child process.

## The shape of a contract

Frontmatter: `name`, `description`, `model`, `thinking`, `tools`.

Body, in this order: what the role is, what it reads, what it writes, what it
does not do, what it returns. The report is short, with evidence as
`path:line`, and no extra prose.

## Where the contracts land

The installer copies `harness/roles/*.md` to `~/.pi/agent/agents/`, where Pi
autodetects them as agents.
