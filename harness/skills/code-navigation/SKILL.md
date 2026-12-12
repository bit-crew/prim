---
name: code-navigation
description: "How to navigate codebases efficiently using grep/find or AST-based tools. Use during exploration, instead of reading whole files."
tags: [navigation, grep, ast, codes]
allowed-tools: [Read, Grep, Glob, Bash]
---

# Code Navigation

## Purpose

Find code without reading everything. The tool depends on the size of the
repository. Reading whole files to locate a symbol wastes context and tokens.

## The Rule

- Small repository: use `grep` and `find`.
- Large repository: DO NOT use `grep` for symbol discovery. It wastes tokens
  and context. Use the `codes` CLI instead.

## The `codes` CLI

`codes` is a Tree-sitter AST indexer. It builds an index of the repository and
updates it incrementally on every query. Results are structural, not textual,
so a match is a real symbol and not a string in a comment.

## Commands to use

| Command | What it gives |
|---|---|
| `codes overview <file>` | Understand the structure of a file. |
| `codes symbols --name <name>` | Find where a symbol is defined or used across the repo. |
| `codes definition --name <name>` | Get the exact definition of a symbol. |
| `codes references --name <name>` | Find all callers and references of a symbol. |

## Output

The tool returns minimal, precise tokens. Use them as the answer.

Never `cat` a 3000-line file to find a function signature.

## Rules

- Pick the tool by repository size, not by habit.
- In a large repository, `grep` is for text that is not a symbol: error
  messages, config keys, log lines, documentation.
- In a large repository, symbol questions go to `codes`: definitions,
  references, call sites, file structure.
- Read a file only after the tool tells you which part of it matters.
