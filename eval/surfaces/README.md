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

## All fixes against the start, with Opus

25 tasks, the pilot's 14 and the 11 held out; Opus at low effort, all six arms
in one shuffled order. `before` is 33255fba, `after` b0c44e3e, packaged alike
and with the same version. 216 trials for $29.42; `opus-low.jsonl` has each.

One repeat of all 25 tasks (150 trials):

| arm | passed | cost | input | output | turns | time |
| --- | --- | --- | --- | --- | --- | --- |
| cli-before | 24 of 25 | $0.128 | 51.6k | 1.28k | 5.5 | 13.9 s |
| cli-after | 24 of 25 | $0.117 | 44.8k | 1.18k | 5.0 | 12.7 s |
| py-before | 23 of 25 | $0.147 | 56.2k | 1.50k | 5.0 | 15.1 s |
| py-after | 24 of 25 | $0.144 | 51.2k | 1.33k | 4.5 | 13.8 s |
| js-before | 24 of 25 | $0.156 | 57.7k | 1.51k | 4.8 | 15.1 s |
| js-after | 24 of 25 | $0.149 | 51.4k | 1.32k | 4.4 | 13.5 s |

Cost ratios with 95% intervals, for that repeat and for the held-out tasks
alone (two repeats, 132 trials, the first of them also in the table above):

| | 25 tasks | 11 held-out tasks |
| --- | --- | --- |
| command line, after / before | 0.92 [0.85, 0.99] | 0.96 [0.88, 1.04] |
| Python, after / before | 0.98 [0.89, 1.07] | 1.00 [0.93, 1.06] |
| JavaScript, after / before | 0.95 [0.87, 1.06] | 1.00 [0.91, 1.10] |
| Python / command line, after | 1.23 [1.10, 1.37] | 1.20 [1.09, 1.35] |
| JavaScript / command line, after | 1.27 [1.15, 1.39] | 1.30 [1.14, 1.45] |

- The SDKs cost more than the command line, before and after, in both sets.
- That the fixes made anything cheaper is not shown: the one interval below 1
  barely is, one of many looked at, and the held-out tasks do not repeat it.
- Trials with a wrong command line fell from 19 to 10 of 25, and from 17 to 7
  of 22 on the held-out tasks. What is left is mostly guessed help topics.
- Pass rates say nothing about the arms. All 12 trials of `vsdx-landscape`
  fail, for a fault of the task: its text has the shapes stay where they are
  from the top left corner, its check wanted them off the page. The check has
  been corrected since: with it all 12 pass, and no other of the 216 verdicts
  changes. The table and `opus-low.jsonl` are as graded then. The other failure (py-before, `xlsx-discount-column`) gave the new
  column the number format of its neighbour.
- Not measured: other models and efforts, longer tasks, code that is kept and
  run again, the skills, and whether Office opens the results.
