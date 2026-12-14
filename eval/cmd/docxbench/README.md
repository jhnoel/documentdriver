# Paired DOCX edit trials

Run from the repository root with two local builds. Each task starts from
byte-identical, independently authored fixtures for both arms. The harness
alternates the order and gives each run a fresh working directory.

```sh
go run ./eval/cmd/docxbench -baseline bin/docx-before -candidate bin/docx
```

This offline check uses reference plans, including separate and batched
paragraph assignments. It tests the binaries and grader. It does not run
an agent or estimate its token use.

For agent trials add `-runner ./your-adapter -pairs 20`. The executable
receives three arguments, the absolute DOCX CLI path, a fresh document
path to edit in place, and the task prompt. Give each invocation a fresh
agent session with identical model settings, tool access and retry budget.
Use only the supplied CLI to inspect and change the document. The adapter
must isolate the session from the grader and reference solutions. The
temporary directory is a working directory, not a security boundary.
The harness imposes a ten-minute timeout per invocation.

Report a single JSON object on stdout, including on task failure. Count
all model input and output tokens for the full session, including tool
results, retries, verification and final response. Count each plan submitted,
including rejected plans. For example

```json
{"input_tokens":1900,"output_tokens":400,"attempts":2,"rejected_plans":1}
```

The command emits JSON Lines and exits unsuccessfully if any trial fails.
Join records by `task` and `pair`. Compare success rates and discordant pairs
first, then wrong targets, lost formatting, review errors and rejected plans.
For each arm, divide total tokens across **all** trials by its number of
successful completions. Compare paired token deltas for jointly successful
trials separately. Report missing usage as incomplete data.

The five tasks check occurrence selection, direct and inherited formatting,
multiple paragraph styles, a merged table, and a tracked replacement with a
comment. The grader checks text, represented formatting, table inventory
and review anchors for these fixtures. It cannot establish visual identity
or predict an error rate across other document types.
