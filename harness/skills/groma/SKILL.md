---
name: groma
description: "How to map and curate a project's living C4 architecture using groma.md. Use during exploration and design, to keep the architecture map alive."
tags: [architecture, c4, groma, okf, documentation]
allowed-tools: [Read, Write, Bash]
---

# Living Architecture with Groma

## Purpose

Architecture must reflect reality. Static diagrams go out of date the day they are drawn.
This repository uses `groma.md` to maintain a live C4 architecture map bound to the code.

## The Tool

`groma` parses the codebase deterministically to extract structure (functions, classes, dependencies) and stores the layout in Open Knowledge Framework (OKF) Markdown files inside the `.groma/` directory. 
The human views this map in real-time through the web viewer.

## The Rule

- **Do NOT invent Mermaid diagrams** to explain the architecture of the existing codebase. 
- **Use the code as the source of truth.** When tasked with documenting architecture or analyzing the blast radius of a change, use `groma`.
- The architecture is curated by editing the Markdown files in `.groma/` (e.g., adding intent, renaming components to business terms).
- Architecture changes are reviewed in the same Pull Request as the code.

## Workflow

1. **Scan:** Run `groma scan` to update the baseline from the code.
2. **Curate:** Read the generated files in `.groma/`. Add business meaning, clarify responsibilities, and commit the Markdown.
3. **Tasks:** When creating a plan or task in `odd/tasks/*.md`, note which Groma components it will affect.
