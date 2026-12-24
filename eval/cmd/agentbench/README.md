# Office tasks for agents

46 requests in the words of an office worker over five small documents this
repository makes (docx and xlsx 13 each, vsdx 12, pptx 8), each with a machine
check. They are for watching how an agent uses the program and its help:
which help it reads, where it guesses, and whether what it calls done is done.

```sh
go build -o bin/agentbench ./eval/cmd/agentbench
bin/agentbench -program bin/documentdriver list               # tab separated: id, input, held out, prompt
bin/agentbench -program bin/documentdriver fixtures <dir>     # <dir>/<task>/in.<ext> and prompt.txt
bin/agentbench -program bin/documentdriver grade <task> <dir> # {"task", "pass", "faults"} for <dir>/out.<ext>
bin/agentbench -program bin/documentdriver selftest
```

`-set coverage`, before the command, is a second set: 54 requests (docx 23,
xlsx 16, pptx 9, vsdx 6) for the operations that the first one and live use
left out, a few related ones in each, over the documents of
`coverage_fixtures.json`. Their plans use 91 of the 119 operations; pptx rows
and columns and damaged documents are not among them. To learn which wrong
forms agents write, count the refused calls of the transcripts by error code,
path and the text at it. No agent has been given this set yet.

## Trials

```sh
tools/build-wasm.sh bin/documentdriver.wasm
bin/agentbench -program bin/documentdriver trials -wasm bin/documentdriver.wasm \
    -out <new directory outside the repository> -models haiku,sonnet -tasks 'docx-*'
```

This prints the command of each agent and starts none; `-start` starts them,
one after the other. An agent is Claude Code (`claude -p`) with:

- no built-in tool: no shell, no file tool, no web, no agents of its own;
- one tool, which passes arguments and standard input to the WebAssembly
  build of the program (`program.mjs`, through no shell). The build is given
  the trial's own directory and the fonts, and no other file, variable,
  process or network;
- every other tool refused (`dontAsk`), and no settings, skills or
  instructions of the user or the repository. Hooks and rules an
  organization manages stay in force: `--safe-mode` is not used;
- limits: 24 trials for a command unless `-most` says more (300 at the
  most), 5 minutes and 0.50 US dollars for a trial, 30 seconds for one run of
  the program.

To compare help texts, give `-wasm` a build of each version. `-skills skills`
adds the format's skill to the system prompt, as if it had been read.
A result is one JSON line, the transcript `<out>/<trial>/transcript.jsonl`.

## The check

`tasks.json` holds a plan for each task that makes the wanted document. The
check reads the wanted and the returned document with the program and
compares what they show, so a change nobody asked for fails like a missing
one. What does not count: ids of new objects, revision numbers, dates,
authors, the order of new objects, coordinates within 0.6 pt, the fields
in `free` that the prompt leaves open, and formulas listed in `same`. In
docx the final and the original text, comments and bookmarks are compared, so any way of tracking a
change that reads the same is as good.

It sees only what `read` shows: not theme parts, printer settings or how the
XML is written, and a fault `read` shares with `apply` would be missed.
Read a sample of the failures before counting them, and correct a task only
when it is wrong itself.

Tasks marked `held_out` are not to be looked at while the help is being
improved. No agent trial has been run with this set yet, and the
runner has been tested only with a stand-in for the agent.
