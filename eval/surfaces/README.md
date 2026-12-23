# The command line against the SDKs

Trials in which an agent does an office task with one surface of
documentdriver: the command line, the Python SDK or the JavaScript SDK. The
tasks and their checks are those of `eval/cmd/agentbench`. These scripts are
the record of a pilot, kept so that it can be repeated; they are not a tool.

An agent is `claude -p` with one tool, a shell in a sandbox (`box.sh`:
namespaces, no network, needs root) that sees its document, the system and
one surface. It is told that the surface is installed, and nothing about it.

```sh
go build -o bin/agentbench ./eval/cmd/agentbench
python3 eval/surfaces/trials.py <out> -bench bin/agentbench -program bin/documentdriver \
    -surfaces <dir> -arms cli-before,cli-after -model sonnet -reps 3 [-tasks a,b,held-out]
```

It prints the number of trials; `-start` starts them, which costs money.
`-limit` starts no more trials once so many dollars are spent (those running
then still end), and `-first` takes only the start of the shuffled order.
`<dir>/<arm>` holds a surface, and an arm's name starts with its kind:
`cli*/bin/documentdriver`, `py*/site/` (the installed package) or
`js*/node_modules/`.

`python3 eval/surfaces/report.py <out>` prints the tables: pass rate, cost,
tokens, turns and errors by kind for each arm, with intervals.

## The pilot

14 tasks, none of them held out; Sonnet three times each, Haiku twice.
`before` is the program that refused `xlsx read in.xlsx Notes`, `after` the
one that takes it; the after arm ran later than the others, not beside them.
`pilot.jsonl` has every trial, graded with the checks as they are now. Cost,
input tokens, turns and time are means for a trial.

| model | arm | trials | passed | cost | input | turns | time |
| --- | --- | --- | --- | --- | --- | --- | --- |
| sonnet | cli-before | 42 | 42 | $0.0521 | 46.9k | 5.8 | 12.9 s |
| sonnet | cli-after | 42 | 42 | $0.0496 | 45.6k | 5.7 | 12.2 s |
| sonnet | py-before | 42 | 42 | $0.0679 | 61.4k | 5.6 | 13.8 s |
| sonnet | js-before | 42 | 42 | $0.0758 | 66.1k | 5.8 | 15.6 s |
| haiku | cli-before | 28 | 27 | $0.0045 | 91.6k | 9.4 | 15.7 s |
| haiku | cli-after | 28 | 26 | $0.0039 | 77.2k | 8.6 | 15.3 s |
| haiku | py-before | 28 | 25 | $0.0061 | 129.8k | 10.3 | 19.7 s |
| haiku | js-before | 28 | 27 | $0.0071 | 154.1k | 10.1 | 19.9 s |

- "unexpected argument" was in 32 of 70 command line trials before and in
  none after.
- All but one of the failures are Haiku on `docx-resolve`, writing "Ada" into
  the reply: "Sign the answer as Ada" can be read so. The other copied a shape
  where a slide was asked for.
- The tasks are small single edits. They say little about building an
  application on the SDKs.
