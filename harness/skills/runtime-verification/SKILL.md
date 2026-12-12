---
name: runtime-verification
description: "Proves code works by running it (or simulating data/AI flows cheaply) and saving receipts. Use during execution, before declaring a task done."
---

# Runtime Verification

Every change must be verified against running code, not just static analysis or unit tests. A passing linter or unit test suite only proves the code compiles and meets isolated expectations. Runtime verification proves it works in reality.

## The Rule
Before marking a task as done, you MUST execute the service, command, or data pipeline and observe its real output. The proof is the output (the receipt), not a summary.

## How to Verify by Domain

### Backend / CLI / APIs (Rust, Go)
1. Build and run the binary locally (`cargo run`, `go run`).
2. Execute the actual command or send a real request (e.g. `curl`).
3. Capture the exact exit code, standard output, and standard error.

### Infrastructure / Host Configuration
1. Do not mutate the host blindly.
2. Use validation commands against the rendered configuration: e.g. `testparm -s` for Samba, `nft --check` for firewall rules, `nginx -t`.
3. If changing deployment scripts, verify idempotency using a local scratch directory or `--dry-run` modes.

### Data Engineering & Big Data (Spark, Polars, Pipelines)
Running data pipelines against production-scale datasets locally is cost and memory prohibitive.
1. **Never** run pipelines against large datasets for verification.
2. **Schema and Plan Validation:** For Spark/Polars, execute the query plan generation (`df.explain()`) to prove the transformations are valid without triggering a full materialization or shuffle.
3. **Micro-Batches (Mock Data):** Generate a synthetic dataset of 5 to 10 rows (covering edge cases, nulls, and expected types). Run the pipeline against this local micro-batch and assert the exact output schema and data.
4. **Data Contract:** Prove that the output matches the expected downstream contract (types, columns).

### AI Engineering (LLM Integration, Embeddings)
Calling heavy models repeatedly during verification burns quota and money.
1. Use a mocked response or a tiny, local model (e.g. `llama.cpp` with a sub-1B parameter model, or a dummy embedding vector) to verify the *flow* and *logic* of the application.
2. If real API calls are strictly necessary, bound them to a single deterministic prompt and verify the parsing of the JSON/Markdown response, NOT the exact prose quality.

## The Output (The Receipt)
Do not paste 500 lines of output into the conversation context.
Write the full execution log to a temporary file (e.g. `/tmp/runtime-verification-<task>.log`). 
In the conversation, state ONLY:
1. The command run.
2. The exit code.
3. The first 10 and last 10 lines of the output.
4. The path to the full log.

## Visual Artifacts
When the output of the work is visual (a diagram, a chart, a rendered page, a screenshot), looking at it is part of the verification.
1. Generate the artifact with the `visual` tool.
2. Read the resulting image file with `read`, so the model actually LOOKS at it.
3. Fix what the image shows and regenerate. Do not describe an artifact you have not seen.
4. The receipt names the image file that was inspected.
