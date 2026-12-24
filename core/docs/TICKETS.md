# Prim: Tickets, Spaces and the People Who Do the Work

Status: **decided** (2026-12-17, owner). Source: the working session that
rebuilt the harness on the P Stack and mapped the ticket flow end to end.
Companions: [CONCEPT.md](./CONCEPT.md) (the axioms),
[FABRIC.md](./FABRIC.md) (the data fabric),
[GOVERNANCE.md](./GOVERNANCE.md) (permissions and access).

The canon of the tickets lives in `core/content/skills/ticket/`: the Core
serves it as the skill `ticket`, by MCP and with `prim-mcp --install-skills`
for the runtimes that do not speak the skills extension. This document is the
model; the canon is how it is used.

The operational standard of the OAS lives in `core/content/skills/oas/`: the
Core serves it as the skill `oas`. The OAS works only through the Core, so it
installs nothing: it connects and reads its standard there.

## 0. The architecture, as it stands

**The Core** (`core/`) is the part of prim that depends on neither the agent
nor the runtime: the domain (tickets, roster, knowledge), the rules, the
validations, the permissions and the canon. It is a Rust library (`prim-core`)
and it works without an LLM.

One logic, three doors:

| Interface | For whom | What it exposes |
|---|---|---|
| **CLI** | People, scripts and agents with a terminal | `prim` (the administration) and `docs` (the domain operations) |
| **MCP** | The agents | The operations of the product, the canon (the skills and the resources) and the shared memory |
| **HTTP** | The integrations | The same operations, with the same authorization |

**The harness** keeps what changes with the runtime: the adapter (the OAS
connection package), the local tools (`visual`, `docs`, `embed`,
`check_style`), the house skills, the playbooks and the delegation. It holds no
rules: the ones that belong to prim live in the Core.

**An organization is installed** with `prim install core`: it creates with the
APIs what can be created in the organization's own accounts (the Turso
database, the R2 bucket, the Worker, the Discord channels and the Tailscale
auth key), it leaves written the manual step of what cannot, and it prints the
connection package of the MCP. `prim config` shows and validates the
organization's configuration (the company layer: roles, teams, projects, its
own skills and its theme).

**The canon** lives in `core/content/`: the skills (`ticket`, `research`,
`ingest`, `grilling`, `memory`, `oas`) and the theme (`theme.yaml`). The Core
publishes it; the harness keeps no copy.

**The memory** is two things: the notebook of the organization
(`memoria.jsonl`), a file in the organization's own repository that the Core
reads and serves by `memory.query` (section 13), and **Engram**, the local
memory of the coding agent, on its own machine.

## 1. The decision, in one paragraph

**Everything is events.** The ticket is an entity plus a chain of events in the
core's model, not a table of its own. The contract of a ticket (the markdown,
its versions, its fingerprint) is a versioned document, referenced by the
event. The connection between the front (Discord), the product services and the
agents is **MCP**: one service, one write boundary, one set of rules. There is
no second copy of the ticket anywhere.

**There is no external ticket platform.** The tracker is prim's own model: the
events in Turso, seen from the Discord space. A company that already pays for
Trello, Jira or Linear does not get a second copy of the ticket there: the
questions those tools answer are answered by the model, and the front is a
view. The decision closes the question that `task.md` §10 left open.

## 2. The axioms this rests on

From `CONCEPT.md` and `stack-selection.md`:

- The front is **Discord**, decided: Zero-Ops, interactive buttons posting to
  an external webhook, project structure out of the box. The chat is a **thin,
  swappable adapter**; it carries conversations, not business data.
- The data lives in **R2 + Turso + Git**, in the user's own accounts. The only
  self-hosted piece is the database.
- **Everything is events**: one append-only table (`events`) with a controlled
  vocabulary (`catalog`) and dimensions (`entities`).
- **Queries fold the log into current state**. There are no views, on purpose.
- The services are **general and cross-cutting**: a project is the *context*
  from which a service is invoked, not the service itself.

## 3. The model

### 3.1 Dimensions (`entities`)

| kind | What it is | Key attributes |
|---|---|---|
| `worker` | An employee, identified by their **Discord account id** | `discord_id`, `role`, `team` |
| `project` | A project | `name`, the Discord space that hosts it, its members, its PO |
| `team` | A team of workers | the members, the lead |
| `ticket` | A work item (new kind) | the project it belongs to, the role it is for, its assignee, its state |

The Discord account id is the stable identity: the username changes, the id does
not. The **role** (`data engineer`, `developer`, ...) is a closed vocabulary per
company. The **team** is derived from the role, never written: a role that
implies a team means a ticket cannot disagree with the person who holds it.

### 3.2 Vocabulary (`catalog`)

New codes for the ticket lifecycle. They are `productivity` kind, non-financial,
and the state of a ticket is the fold of its last lifecycle event:

| Code | What it records |
|---|---|
| `ticket_opened` | The ticket was created (by the OAS, from a message, a meeting or a request) |
| `ticket_defined` | The contract changed: a new version, with its fingerprint |
| `ticket_approved` | The approval, and who gave it |
| `ticket_ready` | The ticket entered the backlog of its project |
| `ticket_taken` | Somebody took it: the assignee and the moment |
| `ticket_blocked` | A blocker: what was tried, what is missing, who can decide |
| `ticket_unblocked` | The blocker was resolved and the ticket continues |
| `ticket_merged` | The ticket was unified into another one (duplicate) |
| `ticket_commented` | A comment on the ticket (the state does not move) |
| `ticket_closed` | The ticket reached `DONE` (the pull request was integrated) |
| `ticket_needs_info` | The OAS asked for information; the ticket waits |
| `ticket_in_review` | The work entered review (the pull request is open) |
| `ticket_cancelled` | The ticket was cancelled |
| `ticket_verdict` | The quality verdict of a delivery (the five criteria) |
| `ticket_linked` | The relation between two tickets: who blocks whom |

### 3.2b The states and who may move them

The state of a ticket is the fold of its chain. These are the nine states and
the transitions, with who may make them:

| From | To | Who | Condition |
|---|---|---|---|
| `DRAFT` | `NEEDS_INFO` | OAS | Information is missing |
| `NEEDS_INFO` | `DRAFT` | OAS | The information arrived and the ticket was updated: it returns to the state it came from (`DRAFT`) |
| `DRAFT` | `APPROVED` | a person (or the policy) | It is needed and not duplicated |
| `APPROVED` | `READY` | OAS | Complete definition and an assigned executor |
| `READY` | `IN_PROGRESS` | the executor | Takes a concrete version |
| `IN_PROGRESS` | `BLOCKED` | the executor | Total blocker |
| `BLOCKED` | `IN_PROGRESS` | OAS | Resolved and authorized |
| `IN_PROGRESS` | `IN_REVIEW` | the executor | The delivery is presented |
| `IN_REVIEW` | `IN_PROGRESS` | OAS or a person | Changes requested |
| `IN_REVIEW` | `DONE` | automatic | The pull request was integrated |
| any | `CANCELLED` | OAS or a person | It will not be done |

`READY` requires: no pending decisions, verifiable criteria, an assigned
executor and compatible permissions. Each executor only takes `READY` tickets
whose executor is itself. Only the OAS changes the contract; no executor
modifies it or completes it.

### 3.3 Facts (`events`)

Each transition is one event: `entity` = the ticket, `project_id` = its project,
`kind` = the lifecycle code, `feature_json` = the attributes that belong to
that code, `ref_doc` = the contract document (its version), `source` = `cli`,
`ai_tool`, `automation` or `import`.

The attributes that ride in `feature_json` are few and closed: `state`, `role`,
`assignee` (Discord id), `verdict`, `blocks` (the tickets this one blocks),
`merged_into`, `note`, plus two that the implementation needed: `actor_role`
(the role of whoever acted, since the actor is the identity) and `block_id` (the
blocker event that an unblocking refers to).

### 3.4 The contract

The contract is a **document**: versioned, content-addressed, with the sha256
of each version. The event points at the version that was in force. A comment
in the front never touches the contract, so the fingerprint stays valid
everywhere. This is the same guarantee the harness's ticket store already
implements, now expressed in the core's vocabulary.

## 4. The spaces

One Discord server per company. One channel per project. A thread per ticket.
A role per project, so a project space is invisible to the people who are not
in it.

```
Server (company)
├── #general                      company-wide conversations
├── #project-alpha                the space of project alpha
│   ├── thread: T-001             the conversation of ticket T-001
│   └── thread: T-002
└── #project-beta                 the space of project beta
```

- **The channel is the space.** The ticket's home is the project it lives in,
  and the space is where the conversations happen.
- **A thread per ticket.** The ticket message opens it; comments and state
  changes go there. A backlog of twenty silent tickets is noise, so the silent
  ones live in the board, not in the channel.
- **A role per project.** Adding someone to a project means granting the role.
  The truth is Turso; the Discord permission is the effect, projected by the
  service.

### 4.1 The mini-apps

Each project space carries a menu of mini-apps, bound to that project:

| Mini-app | What it does | Where the data lives |
|---|---|---|
| Calendar | The project's calendar | `events` (kind `meeting_scheduled`) |
| Meetings | Schedules a meeting, with the invitees already filtered | `events` |
| Members | Adds and removes people from the project | `entities` + the Discord role |
| Tickets | The kanban of the project, and the actions | `events` (the ticket chain) |

A mini-app is either a connection to another API or something of ours. The
menu is general; the project is the context it is invoked from.

The **kanban is a page** (the worker over Turso), registered as a Discord
Activity so it can open inside the client. It is not built out of embeds and
buttons: a chat message cannot be a board.

## 5. People, roles and teams

- An employee is a Discord account. Their id is their identity in prim.
- Their role is a closed vocabulary of the company (`data engineer`,
  `developer`, `qa`, ...). The role implies the **team**.
- Their teams and their projects are recorded in Turso. The Discord role and
  the channel permissions are the projection of that, not the source.
- A person sees **only** the spaces and tickets of the projects they belong to,
  and within them **only the tickets of their role**.

## 6. Permissions

Enforced in runtime at the write boundary, not by the good manners of the agent.

| Actor | Can |
|---|---|
| Employee | See the projects they are in, and inside them the tickets of their role |
| Employee | Open their own tickets, take the `READY` tickets of their role, comment, report a blocker, close the ones they took |
| Team lead / project PO | Open, close, assign and delete the tickets **of the members of their group**; they see every ticket of their project or team, including the ones nobody has taken yet, so they can distribute them |
| Anyone | Schedule a one-to-one meeting |
| Anyone | Schedule a group meeting **only** inside a project or a team, and only with members of it |
| OAS | Open, define, version, unblock, cancel. Approve only what the policy allows |

The approval follows the **policy**, not the hierarchy: management tickets of
low risk can be approved by the OAS, and code, infrastructure and host tickets
are always approved by a person. The policy names who that person is (the
project's PO, or the team's lead for the team's work).

### 6.1 What a company can add (and what it cannot)

The company's configuration (`core/src/config.rs`; `PRIM_ORG_CONFIG` or
`~/.config/prim/org.json`) can **harden** this: more approvers for a kind of
ticket, more approvals required, its own roles, teams and projects. It cannot
**soften** it. The Core validates the configuration against the guarantees of
this model and rejects what contradicts one, naming it:

| Guarantee | What the company cannot do |
|---|---|
| `aprobacion: la hace una persona` | let an agent approve a ticket |
| `aprobacion: el codigo y la infra los aprueba una persona` | let the OAS approve code or infrastructure alone |
| `aprobacion: al menos una aprobacion` | ask for zero approvals |
| `tema: sin sombras, sin degradados, sin radios` | change the visual rules of the canon |
| `tema: la paleta tiene los cinco roles` | leave a role of the palette without a color |

`prim-mcp --config` shows the effective configuration and the rejections.

The local `docs` binary **trusts the flags it receives**: `--actor` and `--as`
say who is acting, and the binary applies the permissions of that actor. The
identity is not the binary's job: it is the MCP session's. Discord, or
whatever transport carries the MCP call, is what assures who the caller is
before the write boundary is crossed. The binary is a client of that session,
not the place where identity is decided.

## 7. Meetings

- A one-to-one meeting needs no group: the invitee is any employee.
- A group meeting must belong to a project or a team, and the invitees must be
  members of it. A meeting can never be a group of people from nowhere.
- The invitees are filtered by the membership of the group, so the service
  cannot offer someone who is not in it.

## 8. Labels: one, and only one

The ticket carries the state machine, plus **labels by role**. Not by project,
not by team.

- **Project is not a label.** The ticket lives in a project; a label that
  repeats the home is a second source of truth that can contradict it.
- **Team is not a label.** The role implies the team. A label that repeats a
  derived fact is where assignment errors come from.
- **Role is a label**, because it is the one thing that is not derivable while
  the ticket is unassigned: it says *this work is for a data engineer*, and
  therefore to whom the backlog offers it.

Two rules keep it from becoming noise:

1. The role vocabulary is closed per company, and taking a ticket is validated
   against it: if the role of the ticket is not the role of the person, the
   ticket is not taken. No mismatch is possible.
2. The free labels are for what people actually filter by (the kind of work:
   bug, feature, infrastructure, migration). The board opens with two views:
   **my work** and **ready for my role**.

## 9. The lifecycle

```
meeting in the project space
  -> the OAS opens a draft ticket (source: the message)
  -> the OAS investigates, unifies duplicates, and runs the questionnaire
  -> a person approves (code, infrastructure, host) or the policy does
  -> READY: the ticket enters the project's backlog
  -> somebody takes it from the backlog (pull, by role)
  -> a blocker appears: it is documented and the ticket goes to BLOCKED
  -> the OAS opens the ticket that unblocks it, with the relation `blocks`
  -> that one is solved: the block is lifted and the first ticket continues
  -> the pull request is opened: IN_REVIEW
  -> the pull request is integrated: DONE
```

**A blocker is a ticket, not a state.** "I am waiting" becomes real work, and
the value of a ticket becomes measurable: what it unblocked. The ticket that
unblocks is opened by the OAS and goes through the same flow, so it can be
blocked too.

Two states of the flow that are easy to confuse: `IN_REVIEW` is not `DONE` (the
ticket closes when the pull request is integrated), and a **partial** blocker
leaves the ticket `IN_PROGRESS` with the affected part noted, while a **total**
blocker sends it to `BLOCKED`.

## 10. The weight of the work

Not hours. The unit is the ticket that reached `DONE` with its acceptance
criteria verified.

- **Quality**: the verdict of the review (the five criteria of the `cierre`
  skill). A ticket approved with repairs weighs less than one approved.
- **Value**: what the ticket unblocked, not a guessed difficulty. A ticket that
  unblocked three tickets is worth more than one that unblocked none.
- **The weight of each person**: the sum of the tickets they took to `DONE`
  with an approved verdict, weighted by what they unblocked. It does not count
  how many tickets they opened.
- All of it is computed from the event log. No tracker analytics, no hours.

## 11. The MCP surface

The core service exposes the ticket, knowledge and roster operations over MCP.
The write boundary is where the permissions live (section 6) and where the
integrity rules are checked.

| Operation | What it does |
|---|---|
| `ticket.open` | Opens a draft from a message, a meeting or a request |
| `ticket.define` | Publishes a new version of the contract (with its fingerprint) |
| `ticket.approve` | Records the approval, or refuses it (policy) |
| `ticket.ready` | Moves the ticket to the backlog of its project |
| `ticket.list` | The backlog of a project, filtered by role and assignee; and "my work" |
| `ticket.take` | Takes a `READY` ticket, if the role matches and nobody took it first |
| `ticket.block` | Documents a blocker (partial or total) |
| `ticket.unblock` | Lifts a block |
| `ticket.merge` | Unifies a duplicate into the ticket that survives |
| `ticket.close` | Closes the ticket, with the verdict and the evidence |
| `ticket.show` | The contract, the state, the history, the relations and the blocks |
| `ticket.verdict` | Records the quality verdict of a delivery (the five criteria) |
| `ticket.merge` | Unifies a duplicate into the ticket that survives |
| `ticket.link` | Declares that a ticket blocks another one, and lifts the block |
| `person.upsert` | Registers a person: Discord id, role and team |
| `project.upsert` | Registers a project: its space, its PO and its members |
| `project.member` | Adds or removes a person from a project |
| `team.upsert` | Registers a team: its members and its lead |
| `team.member` | Adds or removes a person from a team |
| `knowledge.ingest` | Ingests a document: the file, the summary, the origin, the title and the project |
| `knowledge.query` | Searches the documents by text and by similarity, with the limit |
| `knowledge.get` | Returns the document, one of its versions, or one of its fields |
| `knowledge.render` | Returns the document as HTML, with the theme |

The knowledge is a service of the Core, by the same MCP: the documents live in
the table `documents`, with their `content_hash` and their `embedding`, and
their versions are marked by `vigente` and `superseded_by`. The scope of a
document is `company` (across the organization) or `project`, and the Core
applies it: the OAS sees everything, a person sees the company-wide documents
and the ones of the projects where she is, and the code agent sees everything.
The ingestion follows the same rule: the OAS ingests wherever, a person only
in the project where she is.

The roster is written by the OAS, the members of a project by its PO and the
members of a team by its lead: the permission is in the Core, not in the
prompt.

The service answers with the state folded from the log, so the clients (the
agents through the harness, the front through the mini-apps) read the same
thing.

The shared memory is the other service of the Core, by the same MCP: it is in
section 13.

## 12. What the schema needs

- `entities.kind` gains `ticket`.
- `catalog` gains the ticket lifecycle codes (section 3.2).
- The ticket's attributes ride in `events.feature_json`, with the closed
  vocabulary of section 3.3.
- The contract stays a versioned document, referenced by `ref_doc`.
- The roster (people, projects, teams and their members) is written as
  `entities` rows, with the membership in the project's and the team's
  `feature_json`. It is the truth; the Discord role and the channel
  permissions are its projection.
- The shared memory (section 13) is **a file in the organization's
  repository** (`memoria.jsonl`, append-only, one JSON object per line): the
  project, the kind, the title, the content, the tags, the author and the
  date. The coding agent writes it in its own repository (append and commit,
  no new credential); the Core only reads it, filtered by the projects of the
  caller.

One implementation detail, not part of the model: the harness's tool keeps a
**transient guard** (`ticket_claims`) to arbitrate the take atomically — the
`PRIMARY KEY` makes the second insert fail, in a single statement, on both
engines. The row is deleted once the event is written, so no state is
duplicated outside the log.

### 12.1 The store: two engines, one schema

The Core writes to one of two engines, with the same schema and the same
code: a **local SQLite file** (the binary, the CLI, the code agent) and
**Turso over HTTP** (the truth of the organization, and the Worker).

The HTTP client is behind a seam (`domain::store::ClienteHttp`), so each
runtime uses its own: `ureq` in the native binary, the **Fetch API** of the
runtime in the Worker (the Worker has no SQLite and no sockets).

The Worker has **no synchronous I/O**: the Fetch API is asynchronous and the
domain is synchronous, so the operations that touch Turso from the Worker
need the domain to become asynchronous. Until then, the Worker serves the
canon and the protocol, and the Core can also be exposed from a machine of
the tailnet (`tailscale serve`), where the native binary speaks the same MCP
over HTTP. The deployment artifacts are in `core/deploy/`.

## 13. The shared memory

The memory is not a table: it is the **notebook of the organization**
(`memoria.jsonl`), a file in the organization's own repository, versioned by
git. The Core serves it with one operation, over MCP.

| Operation | What it does |
|---|---|
| `memory.query` | Reads the notebook (`memoria.jsonl`) from the organization's repository and searches it by text, filtered by the projects of the caller |

The line of a memory is a JSON without schema: the project, the kind
(`decision`, `convencion`, `historial`, `traspaso`), the title, the content,
the tags, the author and the date. There are no migrations: what is not there,
is not there.

**The write path does not exist yet.** The coding agent appends the line in its
own repository (append and commit, no new credential) and the OAS only reads.
The Core will have its own write path later; until then, the notebook is
whatever is in git.

**The scope comes from the session**, not from the client: an agent of the
organization sees the whole notebook (the organization owns it) and a person
sees the memories of the projects where she is, plus the ones without a
project. The Core applies the filter, always, in its own code.

The search is a text search over the file that was downloaded: every word of
the query has to appear in the title, the content or the tags. There is no
index and no engine of its own: the notebook is read whole.

Engram stays in the harness, for the code agent: its notebook is local, and
what is shared is the notebook in git, served by the Core.

## 14. Open decisions

- Where the approval policy lives (the file, and who edits it).
- Whether the role vocabulary is per company or shared.
- The exact Discord surface for the mini-apps (Activity against the worker,
  pinned message with buttons, or both).

**Closed on 2026-12-17**: the ticket platform. There is none. The tracker is
prim's own model, seen from Discord. The evaluation that led there, and the
requirements it was measured against, are in
`odd/tasks/ticket-platform.md`.
